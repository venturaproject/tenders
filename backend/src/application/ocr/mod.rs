//! `POST /api/ocr` and `POST /api/pdf/extract` — an LLM behind an
//! OpenAI-compatible `/chat/completions` endpoint (NVIDIA NIM by default:
//! <https://integrate.api.nvidia.com/v1>, model
//! `meta/llama-3.2-11b-vision-instruct`; any other host speaking the same
//! shape works too), used two ways:
//!
//! - [`OcrClient::run`] — an image, base64-inlined, transcribed verbatim.
//!   A genuine OCR path, unlike `pdf::text` (which only reads a PDF's
//!   text-showing operators and yields nothing on a scanned page).
//! - [`OcrClient::extract`] — a document's *text* (already pulled out by
//!   `pdf::text`), read semantically and returned as the caller's requested
//!   fields — a line-item table, a set of contacts, whatever they describe —
//!   regardless of how that particular document happens to be laid out.
//!
//! Either way the upstream API key lives only on this server — a caller
//! authenticates against *this* API's own scopes, never against NVIDIA's.

pub mod pii;

use std::sync::Arc;

use async_trait::async_trait;
use serde::Serialize;

use crate::core::errors::{CoreError, CoreResult};

const DEFAULT_PROMPT: &str = "Transcribe every piece of text visible in this image, verbatim and in \
     reading order. Output only the transcribed text, with no commentary, no \
     markdown fences and no added punctuation.";

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct OcrResult {
    pub model: String,
    /// The transcribed text.
    pub text: String,
    pub finish_reason: Option<String>,
    pub usage: Option<Usage>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ExtractResult {
    /// One object per item the model found, each ideally carrying the
    /// requested `fields` — the model is asked to, not schema-enforced, so
    /// sanity-check a caller-facing use.
    #[schema(value_type = Vec<Object>)]
    pub items: Vec<serde_json::Value>,
    pub model: String,
    pub usage: Option<Usage>,
    /// The document's text had to be cut down to fit the model's input
    /// budget (`OCR_LLM_MAX_INPUT_CHARS`) — items past that point were never
    /// seen.
    pub truncated_input: bool,
    /// How many PII matches [`pii::redact`] masked before this text left the
    /// server. `0` when `redact_pii` wasn't requested.
    pub pii_redactions: usize,
}

/// Sniff the handful of image formats a vision model accepts, by magic bytes
/// — never trust a client-supplied `Content-Type`. `None` for anything else
/// (including a PDF: rasterising pages is out of scope here).
pub fn sniff_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

#[derive(Clone, Debug)]
pub enum OcrContent {
    Text(String),
    Image { bytes: Vec<u8>, mime: String },
}

#[derive(Clone, Debug)]
pub struct OcrCompletionRequest {
    pub model: String,
    pub content: Vec<OcrContent>,
    pub max_tokens: u32,
}

#[derive(Debug)]
pub struct OcrCompletion {
    pub model: Option<String>,
    pub text: String,
    pub finish_reason: Option<String>,
    pub usage: Option<Usage>,
}

#[async_trait]
pub trait OcrModel: Send + Sync {
    async fn complete(&self, request: OcrCompletionRequest) -> CoreResult<OcrCompletion>;
}

#[derive(Clone)]
pub struct OcrClient {
    model: Arc<dyn OcrModel>,
    default_model: String,
    max_tokens_cap: u32,
    max_input_chars: usize,
}

impl OcrClient {
    pub fn new(
        model: Arc<dyn OcrModel>,
        default_model: String,
        max_tokens_cap: u32,
        max_input_chars: usize,
    ) -> Self {
        Self {
            model,
            default_model,
            max_tokens_cap,
            max_input_chars,
        }
    }

    /// `image_bytes` must already be a format the sniffed `mime` matches —
    /// see [`sniff_image_mime`]. `prompt` overrides the default OCR
    /// instruction (e.g. "extract just the invoice total").
    pub async fn run(
        &self,
        image_bytes: &[u8],
        mime: &str,
        prompt: Option<&str>,
        max_tokens: Option<u32>,
    ) -> CoreResult<OcrResult> {
        // Scrub EXIF/XMP/IPTC before anything leaves this server — a phone
        // photo of a document routinely carries GPS coordinates, the device's
        // serial number and a precise timestamp in its metadata, none of
        // which the model needs to read the text. Best-effort: any parsing
        // uncertainty falls back to the original bytes rather than risk
        // corrupting a real image.
        let scrubbed = strip_metadata(image_bytes, mime);
        let prompt = prompt
            .filter(|p| !p.trim().is_empty())
            .unwrap_or(DEFAULT_PROMPT);
        let max_tokens = max_tokens
            .unwrap_or(self.max_tokens_cap)
            .min(self.max_tokens_cap);

        let content = vec![
            OcrContent::Text(prompt.to_owned()),
            OcrContent::Image {
                bytes: scrubbed,
                mime: mime.to_owned(),
            },
        ];
        let (model, text, finish_reason, usage) = self.complete(content, max_tokens).await?;
        Ok(OcrResult {
            model,
            text: text.trim().to_string(),
            finish_reason,
            usage,
        })
    }

    /// Read `document_text` (already pulled out of a PDF by `pdf::text`, or
    /// any other plain text) and return one JSON object per item the model
    /// finds, each carrying `fields`. `instruction` says what to look for
    /// (e.g. "every product / line item mentioned").
    ///
    /// This is prompt-engineered rather than relying on a provider-specific
    /// "JSON mode" — an OpenAI-compatible `response_format` parameter isn't
    /// honoured the same way by every model NIM (or another host) might
    /// serve, so staying host-agnostic means asking in the prompt and parsing
    /// leniently (stripping a markdown fence, tolerating a bare array).
    pub async fn extract(
        &self,
        document_text: &str,
        instruction: &str,
        fields: &[String],
        redact: bool,
    ) -> CoreResult<ExtractResult> {
        let (redacted, pii_redactions) = if redact {
            pii::redact(document_text)
        } else {
            (document_text.to_string(), 0)
        };
        let (input, truncated_input) = if redacted.chars().count() > self.max_input_chars {
            (redacted.chars().take(self.max_input_chars).collect(), true)
        } else {
            (redacted, false)
        };
        let field_list = fields.join(", ");
        let prompt = format!(
            "You extract structured data from documents. Read the document \
             text below and reply with ONLY a JSON object of the exact shape \
             {{\"items\": [ {{...}}, ... ]}} — one object per distinct item \
             you find, each using exactly these fields: {field_list}. Use \
             null for a field you cannot find for a given item. Reply \
             {{\"items\": []}} if you find nothing. No commentary, no \
             markdown code fence — the JSON object and nothing else.\n\n\
             What to extract: {instruction}\n\n\
             Document text:\n\"\"\"\n{input}\n\"\"\"",
        );

        let content = vec![OcrContent::Text(prompt)];
        let (model, text, _finish_reason, usage) =
            self.complete(content, self.max_tokens_cap).await?;
        let items = parse_items(&text)?;

        Ok(ExtractResult {
            items,
            model,
            usage,
            truncated_input,
            pii_redactions,
        })
    }

    /// Call the configured model port and normalize its response.
    async fn complete(
        &self,
        content: Vec<OcrContent>,
        max_tokens: u32,
    ) -> CoreResult<(String, String, Option<String>, Option<Usage>)> {
        let response = self
            .model
            .complete(OcrCompletionRequest {
                model: self.default_model.clone(),
                content,
                max_tokens,
            })
            .await?;
        Ok((
            response.model.unwrap_or_else(|| self.default_model.clone()),
            response.text,
            response.finish_reason,
            response.usage,
        ))
    }
}

/// Parse the model's reply into an item array — stripping a markdown fence if
/// present, accepting either `{"items": [...]}` or a bare top-level array.
fn parse_items(raw: &str) -> CoreResult<Vec<serde_json::Value>> {
    let cleaned = raw
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    let value: serde_json::Value = serde_json::from_str(cleaned).map_err(|e| {
        let snippet: String = cleaned.chars().take(300).collect();
        CoreError::BadRequest(format!(
            "the model did not return valid JSON ({e}): {snippet}"
        ))
    })?;

    match value {
        serde_json::Value::Array(items) => Ok(items),
        serde_json::Value::Object(mut obj) => match obj.remove("items") {
            Some(serde_json::Value::Array(items)) => Ok(items),
            Some(other) => Ok(vec![other]),
            None => Ok(vec![serde_json::Value::Object(obj)]),
        },
        other => Ok(vec![other]),
    }
}

/// Drop the metadata segments/chunks a phone or editor tends to embed —
/// EXIF (GPS, device serial, timestamp), XMP, IPTC/Photoshop, free-text
/// comments — before the pixels are handed to a third party. Anything else
/// (dimensions, color profile, the image data itself) passes through
/// untouched. Any parsing uncertainty returns the original bytes: this is a
/// privacy nice-to-have, not a validator, and must never corrupt a real
/// upload.
fn strip_metadata(bytes: &[u8], mime: &str) -> Vec<u8> {
    let stripped = match mime {
        "image/jpeg" => strip_jpeg_metadata(bytes),
        "image/png" => strip_png_metadata(bytes),
        _ => None,
    };
    stripped.unwrap_or_else(|| bytes.to_vec())
}

fn strip_jpeg_metadata(bytes: &[u8]) -> Option<Vec<u8>> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&bytes[0..2]); // SOI
    let mut i = 2;
    loop {
        // JPEG allows 0xFF fill bytes before a marker.
        while bytes.get(i) == Some(&0xFF) && bytes.get(i + 1) == Some(&0xFF) {
            out.push(0xFF);
            i += 1;
        }
        if bytes.get(i) != Some(&0xFF) {
            return None; // expected a marker here — give up, keep the original
        }
        let marker = *bytes.get(i + 1)?;
        // No-length markers (TEM, RSTn) — none of these are expected before
        // the scan starts; bail out to the safe "copy the rest verbatim" path.
        if marker == 0x01 || (0xD0..=0xD9).contains(&marker) {
            out.extend_from_slice(&bytes[i..]);
            return Some(out);
        }
        let len = u16::from_be_bytes([*bytes.get(i + 2)?, *bytes.get(i + 3)?]) as usize;
        if len < 2 {
            return None;
        }
        let segment_end = i.checked_add(2)?.checked_add(len)?;
        if segment_end > bytes.len() {
            return None;
        }
        let payload = &bytes[i + 4..segment_end];
        let drop = match marker {
            // APP1: EXIF or XMP.
            0xE1 => {
                payload.starts_with(b"Exif\0") || payload.starts_with(b"http://ns.adobe.com/xap/")
            }
            // APP13: Photoshop IPTC. COM: free-text comment.
            0xED | 0xFE => true,
            _ => false,
        };
        if !drop {
            out.extend_from_slice(&bytes[i..segment_end]);
        }
        if marker == 0xDA {
            // SOS: the header is copied above; the entropy-coded scan data
            // that follows is opaque to us and copied verbatim to EOF.
            out.extend_from_slice(&bytes[segment_end..]);
            return Some(out);
        }
        i = segment_end;
    }
}

fn strip_png_metadata(bytes: &[u8]) -> Option<Vec<u8>> {
    const SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if !bytes.starts_with(&SIG) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&SIG);
    let mut i: usize = 8;
    loop {
        if i.checked_add(8)? > bytes.len() {
            return None;
        }
        let len = u32::from_be_bytes(bytes[i..i + 4].try_into().ok()?) as usize;
        let ctype = &bytes[i + 4..i + 8];
        let chunk_end = i.checked_add(12)?.checked_add(len)?;
        if chunk_end > bytes.len() {
            return None;
        }
        let drop = matches!(ctype, b"tEXt" | b"zTXt" | b"iTXt" | b"eXIf" | b"tIME");
        if !drop {
            out.extend_from_slice(&bytes[i..chunk_end]);
        }
        if ctype == b"IEND" {
            return Some(out);
        }
        i = chunk_end;
    }
}

// ---- image metadata handling and application-level OCR tests ----

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    struct FakeModel;

    #[async_trait]
    impl OcrModel for FakeModel {
        async fn complete(&self, request: OcrCompletionRequest) -> CoreResult<OcrCompletion> {
            assert_eq!(request.model, "test-model");
            assert!(request.max_tokens <= 80);
            assert!(matches!(request.content.first(), Some(OcrContent::Text(_))));
            Ok(OcrCompletion {
                model: Some("fake-model".into()),
                text: "  recognized text  ".into(),
                finish_reason: Some("stop".into()),
                usage: Some(Usage {
                    prompt_tokens: 3,
                    completion_tokens: 4,
                    total_tokens: 7,
                }),
            })
        }
    }

    #[tokio::test]
    async fn ocr_use_case_calls_model_port_and_normalizes_text() {
        let client = OcrClient::new(Arc::new(FakeModel), "test-model".into(), 80, 1000);
        let result = client
            .run(b"\x89PNG\r\n\x1a\nimage", "image/png", None, Some(500))
            .await
            .unwrap();
        assert_eq!(result.text, "recognized text");
        assert_eq!(result.model, "fake-model");
        assert_eq!(result.usage.unwrap().total_tokens, 7);
    }

    #[test]
    fn sniffs_known_image_formats() {
        assert_eq!(
            sniff_image_mime(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0]),
            Some("image/png")
        );
        assert_eq!(
            sniff_image_mime(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0]),
            Some("image/jpeg")
        );
        assert_eq!(sniff_image_mime(b"GIF89a...."), Some("image/gif"));
        let mut webp = b"RIFF".to_vec();
        webp.extend_from_slice(&[0, 0, 0, 0]);
        webp.extend_from_slice(b"WEBP");
        assert_eq!(sniff_image_mime(&webp), Some("image/webp"));
    }

    #[test]
    fn rejects_non_images() {
        assert_eq!(sniff_image_mime(b"%PDF-1.7"), None);
        assert_eq!(sniff_image_mime(b"not an image"), None);
        assert_eq!(sniff_image_mime(&[]), None);
    }

    /// SOI, an APP0/JFIF segment (kept), an APP1/Exif segment (dropped), a
    /// minimal SOS + fake scan data, then EOI.
    fn sample_jpeg_with_exif() -> Vec<u8> {
        let mut b = vec![0xFF, 0xD8]; // SOI
        b.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x10]); // APP0, len 16
        b.extend_from_slice(b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00");
        b.extend_from_slice(&[0xFF, 0xE1, 0x00, 0x15]); // APP1, len 21 (2 + 19-byte payload)
        b.extend_from_slice(b"Exif\0\0GPS-DATA-HERE"); // 19 bytes
        b.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x04, 0x01, 0x02]); // SOS, len 4
        b.extend_from_slice(&[0x11, 0x22, 0x33, 0x44]); // fake scan data
        b.extend_from_slice(&[0xFF, 0xD9]); // EOI
        b
    }

    #[test]
    fn jpeg_strip_drops_exif_but_keeps_jfif_and_scan_data() {
        let src = sample_jpeg_with_exif();
        let out = strip_jpeg_metadata(&src).unwrap();
        assert!(out.starts_with(&[0xFF, 0xD8]));
        assert!(out.ends_with(&[0xFF, 0xD9]));
        let hay = String::from_utf8_lossy(&out);
        assert!(hay.contains("JFIF"));
        assert!(!hay.contains("Exif"));
        assert!(out.windows(4).any(|w| w == [0x11, 0x22, 0x33, 0x44]));
        assert!(out.len() < src.len());
    }

    #[test]
    fn jpeg_strip_is_a_noop_without_exif() {
        let mut b = vec![0xFF, 0xD8];
        b.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x02]);
        b.extend_from_slice(&[0xAA, 0xBB]);
        b.extend_from_slice(&[0xFF, 0xD9]);
        assert_eq!(strip_jpeg_metadata(&b).unwrap(), b);
    }

    #[test]
    fn jpeg_strip_bails_out_on_garbage() {
        assert!(strip_jpeg_metadata(b"not a jpeg").is_none());
        assert!(strip_jpeg_metadata(&[0xFF, 0xD8, 0xFF]).is_none());
    }

    fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut c = Vec::new();
        c.extend_from_slice(&(data.len() as u32).to_be_bytes());
        c.extend_from_slice(kind);
        c.extend_from_slice(data);
        c.extend_from_slice(&[0, 0, 0, 0]); // fake CRC — we never validate it
        c
    }

    fn sample_png_with_text_chunk() -> Vec<u8> {
        let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        b.extend_from_slice(&png_chunk(b"IHDR", &[0; 13]));
        b.extend_from_slice(&png_chunk(b"tEXt", b"GPS\0somewhere"));
        b.extend_from_slice(&png_chunk(b"IDAT", &[1, 2, 3, 4]));
        b.extend_from_slice(&png_chunk(b"IEND", &[]));
        b
    }

    #[test]
    fn png_strip_drops_text_chunk_but_keeps_pixels() {
        let src = sample_png_with_text_chunk();
        let out = strip_png_metadata(&src).unwrap();
        assert!(out.starts_with(&[0x89, b'P', b'N', b'G']));
        let hay = String::from_utf8_lossy(&out);
        assert!(!hay.contains("GPS"));
        assert!(out.windows(4).any(|w| w == [1, 2, 3, 4]));
        assert!(out.len() < src.len());
    }

    #[test]
    fn png_strip_bails_out_on_garbage() {
        assert!(strip_png_metadata(b"not a png").is_none());
    }

    #[test]
    fn parse_items_reads_the_requested_shape() {
        let items = parse_items(r#"{"items": [{"name": "Widget", "qty": 3}]}"#).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["name"], "Widget");
    }

    #[test]
    fn parse_items_strips_a_markdown_fence() {
        let raw = "```json\n{\"items\": [{\"a\": 1}, {\"a\": 2}]}\n```";
        let items = parse_items(raw).unwrap();
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn parse_items_accepts_a_bare_array() {
        let items = parse_items(r#"[{"a": 1}, {"a": 2}]"#).unwrap();
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn parse_items_wraps_a_bare_object_as_one_item() {
        let items = parse_items(r#"{"a": 1}"#).unwrap();
        assert_eq!(items, vec![serde_json::json!({"a": 1})]);
    }

    #[test]
    fn parse_items_rejects_non_json() {
        assert!(parse_items("sure, here's the data: not json at all").is_err());
    }

    #[test]
    fn strip_metadata_falls_back_on_unrecognised_input() {
        // A mime we don't scrub, and outright garbage under a scrubbed mime —
        // both must return the original bytes rather than lose data.
        assert_eq!(strip_metadata(b"whatever", "image/gif"), b"whatever");
        assert_eq!(strip_metadata(b"garbage", "image/jpeg"), b"garbage");
    }
}
