use std::time::Duration;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::{
    application::ocr::{OcrCompletion, OcrCompletionRequest, OcrContent, OcrModel, Usage},
    config::Config,
    errors::{AppError, AppResult},
};

pub struct OpenAiCompatibleOcrModel {
    client: reqwest::Client,
    base_url: String,
    api_key: String,
}

impl OpenAiCompatibleOcrModel {
    pub fn from_config(config: &Config) -> Option<Self> {
        let api_key = config.ocr_llm_api_key.clone()?;
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.ocr_llm_timeout_secs))
            .user_agent("filers-ocr/1")
            .build()
            .ok()?;
        Some(Self {
            client,
            base_url: config.ocr_llm_base_url.trim_end_matches('/').to_owned(),
            api_key,
        })
    }
}

#[async_trait]
impl OcrModel for OpenAiCompatibleOcrModel {
    async fn complete(&self, request: OcrCompletionRequest) -> AppResult<OcrCompletion> {
        let content = request
            .content
            .into_iter()
            .map(|item| match item {
                OcrContent::Text(text) => UpstreamContent::Text { text },
                OcrContent::Image { bytes, mime } => {
                    use base64::Engine as _;
                    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
                    UpstreamContent::ImageUrl {
                        image_url: UpstreamImageUrl {
                            url: format!("data:{mime};base64,{encoded}"),
                        },
                    }
                }
            })
            .collect();
        let body = UpstreamRequest {
            model: request.model,
            messages: vec![UpstreamMessage {
                role: "user",
                content,
            }],
            max_tokens: request.max_tokens,
            temperature: 0.0,
            stream: false,
        };
        let response = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .await
            .map_err(|error| {
                AppError::Internal(anyhow::anyhow!("OCR upstream request failed: {error}"))
            })?;

        let status = response.status();
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            let snippet: String = text.chars().take(300).collect();
            return Err(AppError::BadRequest(format!(
                "OCR upstream returned {status}: {snippet}"
            )));
        }
        let parsed: UpstreamResponse = response.json().await.map_err(|error| {
            AppError::Internal(anyhow::anyhow!(
                "OCR upstream returned an unexpected body: {error}"
            ))
        })?;
        let choice = parsed.choices.into_iter().next().ok_or_else(|| {
            AppError::Internal(anyhow::anyhow!("OCR upstream returned no choices"))
        })?;
        Ok(OcrCompletion {
            model: parsed.model,
            text: choice.message.content.unwrap_or_default(),
            finish_reason: choice.finish_reason,
            usage: parsed.usage.map(|usage| Usage {
                prompt_tokens: usage.prompt_tokens,
                completion_tokens: usage.completion_tokens,
                total_tokens: usage.total_tokens,
            }),
        })
    }
}

#[derive(Serialize)]
struct UpstreamRequest {
    model: String,
    messages: Vec<UpstreamMessage>,
    max_tokens: u32,
    temperature: f32,
    stream: bool,
}

#[derive(Serialize)]
struct UpstreamMessage {
    role: &'static str,
    content: Vec<UpstreamContent>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum UpstreamContent {
    Text { text: String },
    ImageUrl { image_url: UpstreamImageUrl },
}

#[derive(Serialize)]
struct UpstreamImageUrl {
    url: String,
}

#[derive(Deserialize)]
struct UpstreamResponse {
    model: Option<String>,
    choices: Vec<UpstreamChoice>,
    usage: Option<UpstreamUsage>,
}

#[derive(Deserialize)]
struct UpstreamChoice {
    message: UpstreamResponseMessage,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct UpstreamResponseMessage {
    content: Option<String>,
}

#[derive(Deserialize)]
struct UpstreamUsage {
    prompt_tokens: u32,
    completion_tokens: u32,
    total_tokens: u32,
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::{Json, Router, extract::State, http::HeaderMap, routing::post};

    use super::*;

    type CapturedRequest = Arc<Mutex<Option<(serde_json::Value, String)>>>;

    async fn completion(
        State(captured): State<CapturedRequest>,
        headers: HeaderMap,
        Json(body): Json<serde_json::Value>,
    ) -> Json<serde_json::Value> {
        let authorization = headers
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        *captured.lock().unwrap() = Some((body, authorization));
        Json(serde_json::json!({
            "model": "contract-model",
            "choices": [{ "message": { "content": "recognized" }, "finish_reason": "stop" }],
            "usage": { "prompt_tokens": 2, "completion_tokens": 1, "total_tokens": 3 }
        }))
    }

    #[tokio::test]
    async fn openai_compatible_adapter_maps_request_and_response() {
        let captured: CapturedRequest = Arc::new(Mutex::new(None));
        let app = Router::new()
            .route("/v1/chat/completions", post(completion))
            .with_state(captured.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let mut config =
            crate::bootstrap::test_config(std::env::temp_dir().to_string_lossy().into_owned());
        config.ocr_llm_api_key = Some("contract-secret".into());
        config.ocr_llm_base_url = format!("http://{address}/v1");
        let adapter = OpenAiCompatibleOcrModel::from_config(&config).unwrap();
        let response = adapter
            .complete(OcrCompletionRequest {
                model: "requested-model".into(),
                content: vec![
                    OcrContent::Text("read this".into()),
                    OcrContent::Image {
                        bytes: b"image".to_vec(),
                        mime: "image/png".into(),
                    },
                ],
                max_tokens: 32,
            })
            .await
            .unwrap();
        server.abort();

        let (body, authorization) = captured.lock().unwrap().clone().unwrap();
        assert_eq!(authorization, "Bearer contract-secret");
        assert_eq!(body["model"], "requested-model");
        assert_eq!(body["max_tokens"], 32);
        assert_eq!(body["messages"][0]["content"][0]["text"], "read this");
        assert_eq!(
            body["messages"][0]["content"][1]["image_url"]["url"],
            "data:image/png;base64,aW1hZ2U="
        );
        assert_eq!(response.text, "recognized");
        assert_eq!(response.usage.unwrap().total_tokens, 3);
    }
}
