//! PLACSP Atom/CODICE parser. This provider-specific protocol mapping belongs
//! in infrastructure, outside application use cases.
//!
//! The feeds are not a REST API: they are Atom documents whose entries contain
//! CODICE XML. Keep this layer independent of persistence and filtering so the
//! parser can be tested against feed snapshots.

use crate::domain::tenders::entities::{AwardingCriterion, TenderDocument};
use quick_xml::{
    Reader,
    escape::unescape,
    events::{BytesStart, Event},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct SourceTender {
    pub source_id: String,
    pub expediente: Option<String>,
    pub title: Option<String>,
    pub contracting_authority: Option<String>,
    pub detail_url: Option<String>,
    pub summary: Option<String>,
    pub updated_at: Option<String>,
    pub publication_dates: Vec<String>,
    pub call_publication_dates: Vec<String>,
    pub estimated_amount_eur: Option<f64>,
    pub amount_without_vat_eur: Option<f64>,
    pub amount_with_vat_eur: Option<f64>,
    pub submission_deadline: Option<String>,
    #[serde(default)]
    pub submission_details: Option<String>,
    #[serde(default)]
    pub planned_duration: Option<String>,
    #[serde(default)]
    pub planned_start_date: Option<String>,
    #[serde(default)]
    pub planned_end_date: Option<String>,
    #[serde(default)]
    pub extension_details: Option<String>,
    #[serde(default)]
    pub payment_details: Option<String>,
    #[serde(default)]
    pub awarding_criteria: Vec<AwardingCriterion>,
    #[serde(default)]
    pub documents: Vec<TenderDocument>,
    pub cpv_codes: Vec<String>,
    pub source: String,
    #[serde(default)]
    pub source_name: String,
}

#[derive(Default)]
struct EntryBuilder {
    tender: SourceTender,
    notice_type: Option<String>,
    current_document: Option<TenderDocument>,
    current_criterion: Option<AwardingCriterion>,
    capture_document_uri: bool,
    duration_unit: Option<String>,
}

impl EntryBuilder {
    fn text(&mut self, path: &[String], value: &str) {
        let Some(tag) = path.last().map(String::as_str) else {
            return;
        };
        let value = value.trim();
        if value.is_empty() {
            return;
        }
        let has = |name: &str| path.iter().any(|part| part == name);
        match tag {
            "id" if path
                .iter()
                .rev()
                .nth(1)
                .is_some_and(|parent| parent == "entry") =>
            {
                self.tender.source_id = value.to_owned()
            }
            "title" => self.tender.title = Some(value.to_owned()),
            "summary" => self.tender.summary = Some(value.to_owned()),
            "updated" => self.tender.updated_at = Some(value.to_owned()),
            "ContractFolderID" => self.tender.expediente = Some(value.to_owned()),
            "Name" if has("ProcurementProject") => self.tender.title = Some(value.to_owned()),
            "Name" if has("LocatedContractingParty") && has("PartyName") => {
                self.tender.contracting_authority = Some(value.to_owned())
            }
            "NoticeTypeCode" if has("ValidNoticeInfo") => self.notice_type = Some(value.to_owned()),
            "IssueDate" if has("AdditionalPublicationDocumentReference") => {
                if !self
                    .tender
                    .publication_dates
                    .iter()
                    .any(|date| date == value)
                {
                    self.tender.publication_dates.push(value.to_owned());
                }
                if self.notice_type.as_deref() == Some("DOC_CN")
                    && !self
                        .tender
                        .call_publication_dates
                        .iter()
                        .any(|date| date == value)
                {
                    self.tender.call_publication_dates.push(value.to_owned());
                }
            }
            "EstimatedOverallContractAmount" => {
                self.tender.estimated_amount_eur = value.parse().ok()
            }
            "TaxExclusiveAmount" => self.tender.amount_without_vat_eur = value.parse().ok(),
            "TotalAmount" => self.tender.amount_with_vat_eur = value.parse().ok(),
            "ItemClassificationCode"
                if has("RequiredCommodityClassification")
                    && !self.tender.cpv_codes.iter().any(|cpv| cpv == value) =>
            {
                self.tender.cpv_codes.push(value.to_owned());
            }
            "EndDate" if has("TenderSubmissionDeadlinePeriod") => {
                self.tender.submission_deadline = Some(value.to_owned())
            }
            "Description" if has("TenderSubmissionDeadlinePeriod") => {
                self.tender.submission_details = Some(value.to_owned())
            }
            "DurationMeasure" if has("PlannedPeriod") => {
                let unit = self.duration_unit.take().unwrap_or_default();
                self.tender.planned_duration = Some(if unit.is_empty() {
                    value.to_owned()
                } else {
                    format!("{value} {unit}")
                })
            }
            "Description" if has("AwardingCriteria") => {
                if let Some(criterion) = self.current_criterion.as_mut() {
                    criterion.description = Some(value.to_owned());
                }
            }
            "AwardingCriteriaTypeCode" => {
                if let Some(criterion) = self.current_criterion.as_mut() {
                    criterion.kind = Some(value.to_owned());
                }
            }
            "WeightNumeric" => {
                if let Some(criterion) = self.current_criterion.as_mut() {
                    criterion.weight = value.parse().ok();
                }
            }
            "ID" | "FileName" if self.current_document.is_some() => {
                if let Some(document) = self.current_document.as_mut()
                    && (document.name.is_none() || tag == "FileName")
                {
                    document.name = Some(value.to_owned());
                }
            }
            "URI" if self.capture_document_uri => {
                if let Some(document) = self.current_document.as_mut() {
                    document.url = Some(value.to_owned());
                }
            }
            "DocumentHash" => {
                if let Some(document) = self.current_document.as_mut() {
                    document.hash = Some(value.to_owned());
                }
            }
            "StartDate" if has("PlannedPeriod") => {
                self.tender.planned_start_date = Some(value.to_owned())
            }
            "EndDate" if has("PlannedPeriod") => {
                self.tender.planned_end_date = Some(value.to_owned())
            }
            "EndTime" if has("TenderSubmissionDeadlinePeriod") => {
                let date = self.tender.submission_deadline.take().unwrap_or_default();
                self.tender.submission_deadline = Some(format!("{date}T{value}"));
            }
            _ => {}
        }
    }

    fn link(&mut self, element: &BytesStart<'_>) -> Result<(), String> {
        let mut relation = None;
        let mut href = None;
        for attribute in element.attributes() {
            let attribute = attribute.map_err(|error| error.to_string())?;
            match attribute.key.local_name().as_ref() {
                "rel" => relation = Some(attribute_value(&attribute)?),
                "href" => href = Some(attribute_value(&attribute)?),
                _ => {}
            }
        }
        if relation
            .as_deref()
            .is_none_or(|rel| rel == "alternate" || rel == "self")
            && let Some(href) = href
        {
            self.tender.detail_url = Some(href);
        }
        Ok(())
    }
}

/// Parse one Atom feed page. `source` identifies the official dataset
/// (`placsp` or `aggregated`) and is persisted for provenance.
pub(crate) fn parse_feed(xml: &str, source: &str) -> Result<Vec<SourceTender>, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut stack: Vec<String> = Vec::new();
    let mut current: Option<EntryBuilder> = None;
    let mut tenders = Vec::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let name = element.local_name().as_ref().to_owned();
                if name == "entry" {
                    current = Some(EntryBuilder::default());
                } else if name == "link" {
                    if let Some(entry) = current.as_mut() {
                        entry.link(&element)?;
                    }
                } else if let Some(entry) = current.as_mut() {
                    if name == "DurationMeasure" {
                        entry.duration_unit = element
                            .attributes()
                            .filter_map(Result::ok)
                            .find(|attribute| attribute.key.local_name().as_ref() == "unitCode")
                            .and_then(|attribute| attribute_value(&attribute).ok());
                    }
                    match name.as_str() {
                        "LegalDocumentReference" => {
                            entry.current_document = Some(TenderDocument {
                                document_type: "PCAP".into(),
                                ..Default::default()
                            })
                        }
                        "TechnicalDocumentReference" => {
                            entry.current_document = Some(TenderDocument {
                                document_type: "PPT".into(),
                                ..Default::default()
                            })
                        }
                        "AdditionalDocumentReference" => {
                            entry.current_document = Some(TenderDocument {
                                document_type: "Anexo".into(),
                                ..Default::default()
                            })
                        }
                        "AwardingCriteria" => {
                            entry.current_criterion = Some(AwardingCriterion::default())
                        }
                        "ExternalReference" if entry.current_document.is_some() => {
                            entry.capture_document_uri = true
                        }
                        _ => {}
                    }
                }
                stack.push(name);
            }
            Ok(Event::Empty(element)) => {
                if element.local_name().as_ref() == "link"
                    && let Some(entry) = current.as_mut()
                {
                    entry.link(&element)?;
                }
            }
            Ok(Event::Text(text)) => {
                if let Some(entry) = current.as_mut() {
                    let decoded = text.xml_content(quick_xml::XmlVersion::Implicit1_0);
                    let value = unescape(&decoded).map_err(|error| error.to_string())?;
                    entry.text(&stack, &value);
                }
            }
            Ok(Event::CData(text)) => {
                if let Some(entry) = current.as_mut() {
                    let value = text.xml_content(quick_xml::XmlVersion::Implicit1_0);
                    entry.text(&stack, &value);
                }
            }
            Ok(Event::End(element)) => {
                let name = element.local_name();
                if let Some(entry) = current.as_mut() {
                    match name.as_ref() {
                        "ExternalReference" => entry.capture_document_uri = false,
                        "LegalDocumentReference"
                        | "TechnicalDocumentReference"
                        | "AdditionalDocumentReference" => {
                            if let Some(document) = entry.current_document.take()
                                && (document.url.is_some() || document.name.is_some())
                            {
                                entry.tender.documents.push(document);
                            }
                        }
                        "AwardingCriteria" => {
                            if let Some(criterion) = entry.current_criterion.take() {
                                entry.tender.awarding_criteria.push(criterion);
                            }
                        }
                        _ => {}
                    }
                }
                if name.as_ref() == "entry"
                    && let Some(mut entry) = current.take()
                {
                    entry.tender.source = source.to_owned();
                    if !entry.tender.source_id.is_empty() {
                        tenders.push(entry.tender);
                    }
                }
                stack.pop();
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(format!("invalid Atom/CODICE XML: {error}")),
        }
    }

    // Namespace is intentionally matched by local name (CODICE versions vary).
    Ok(tenders)
}

pub(crate) fn next_page(xml: &str) -> Result<Option<String>, String> {
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element))
                if element.local_name().as_ref() == "link" =>
            {
                let mut relation = None;
                let mut href = None;
                for attribute in element.attributes() {
                    let attribute = attribute.map_err(|error| error.to_string())?;
                    match attribute.key.local_name().as_ref() {
                        "rel" => relation = Some(attribute_value(&attribute)?),
                        "href" => href = Some(attribute_value(&attribute)?),
                        _ => {}
                    }
                }
                if relation.as_deref() == Some("next") {
                    return Ok(href);
                }
            }
            Ok(Event::Eof) => return Ok(None),
            Ok(_) => {}
            Err(error) => return Err(format!("invalid Atom pagination XML: {error}")),
        }
    }
}

fn attribute_value(
    attribute: &quick_xml::events::attributes::Attribute<'_>,
) -> Result<String, String> {
    unescape(attribute.value.as_ref())
        .map(|value| value.into_owned())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_atom_and_codice_fields_without_confusing_party_and_project_names() {
        let xml = r#"
          <feed xmlns="http://www.w3.org/2005/Atom"
                xmlns:cbc="urn:dgpe:names:draft:codice:schema:xsd:CommonBasicComponents-2"
                xmlns:cac="urn:dgpe:names:draft:codice:schema:xsd:CommonAggregateComponents-2">
            <entry>
              <id>https://example.test/tender/42</id>
              <link href="https://example.test/detail/42"/>
              <title>Renovación web &amp; software</title>
              <updated>2026-11-24T10:00:00Z</updated>
              <cac:ContractFolderStatus>
                <cbc:ContractFolderID>EXP-42</cbc:ContractFolderID>
                <cac:LocatedContractingParty>
                  <cac:Party><cac:PartyName><cbc:Name>Ayuntamiento de Ejemplo</cbc:Name></cac:PartyName></cac:Party>
                </cac:LocatedContractingParty>
                <cac:ProcurementProject><cbc:Name>Desarrollo de portal</cbc:Name>
                  <cac:BudgetAmount>
                    <cbc:EstimatedOverallContractAmount>60000</cbc:EstimatedOverallContractAmount>
                    <cbc:TaxExclusiveAmount>50000</cbc:TaxExclusiveAmount>
                    <cbc:TotalAmount>60500</cbc:TotalAmount>
                  </cac:BudgetAmount>
                  <cac:RequiredCommodityClassification><cbc:ItemClassificationCode>72200000</cbc:ItemClassificationCode></cac:RequiredCommodityClassification>
                </cac:ProcurementProject>
                <cac:TenderingProcess><cac:TenderSubmissionDeadlinePeriod>
                  <cbc:EndDate>2026-12-10</cbc:EndDate><cbc:EndTime>14:00:00</cbc:EndTime>
                </cac:TenderSubmissionDeadlinePeriod></cac:TenderingProcess>
                <cac-place-ext:ValidNoticeInfo xmlns:cac-place-ext="urn:example">
                  <cbc-place-ext:NoticeTypeCode xmlns:cbc-place-ext="urn:example">DOC_CN</cbc-place-ext:NoticeTypeCode>
                  <cac-place-ext:AdditionalPublicationStatus>
                    <cac-place-ext:AdditionalPublicationDocumentReference><cbc:IssueDate>2026-11-24</cbc:IssueDate></cac-place-ext:AdditionalPublicationDocumentReference>
                  </cac-place-ext:AdditionalPublicationStatus>
                </cac-place-ext:ValidNoticeInfo>
              </cac:ContractFolderStatus>
            </entry>
          </feed>
        "#;

        let parsed = parse_feed(xml, "placsp").expect("feed parses");
        assert_eq!(parsed.len(), 1);
        let tender = &parsed[0];
        assert_eq!(tender.expediente.as_deref(), Some("EXP-42"));
        assert_eq!(tender.title.as_deref(), Some("Desarrollo de portal"));
        assert_eq!(
            tender.contracting_authority.as_deref(),
            Some("Ayuntamiento de Ejemplo")
        );
        assert_eq!(tender.amount_without_vat_eur, Some(50_000.0));
        assert_eq!(tender.amount_with_vat_eur, Some(60_500.0));
        assert_eq!(
            tender.submission_deadline.as_deref(),
            Some("2026-12-10T14:00:00")
        );
        assert_eq!(tender.cpv_codes, ["72200000"]);
        assert_eq!(tender.call_publication_dates, ["2026-11-24"]);
        assert_eq!(tender.source, "placsp");
    }

    #[test]
    fn parses_deadline_duration_award_criteria_and_official_documents() {
        let xml = r#"<feed xmlns="http://www.w3.org/2005/Atom">
          <entry><id>tender-1</id><cac:ContractFolderStatus xmlns:cac="urn:cac">
            <cac:ProcurementProject><cac:PlannedPeriod><cbc:DurationMeasure xmlns:cbc="urn:cbc" unitCode="MON">8</cbc:DurationMeasure></cac:PlannedPeriod></cac:ProcurementProject>
            <cac:TenderingTerms><cac:AwardingTerms><cac:AwardingCriteria>
              <cbc:Description xmlns:cbc="urn:cbc">Precio</cbc:Description>
              <cbc:WeightNumeric xmlns:cbc="urn:cbc">80</cbc:WeightNumeric>
            </cac:AwardingCriteria></cac:AwardingTerms></cac:TenderingTerms>
            <cac:LegalDocumentReference><cbc:ID xmlns:cbc="urn:cbc">PCAP.pdf</cbc:ID><cac:Attachment><cac:ExternalReference>
              <cbc:URI xmlns:cbc="urn:cbc">https://example.test/pcap.pdf</cbc:URI>
              <cbc:DocumentHash xmlns:cbc="urn:cbc">abc</cbc:DocumentHash>
            </cac:ExternalReference></cac:Attachment></cac:LegalDocumentReference>
          </cac:ContractFolderStatus></entry></feed>"#;
        let parsed = parse_feed(xml, "placsp").expect("feed parses");
        let tender = &parsed[0];
        assert_eq!(tender.planned_duration.as_deref(), Some("8 MON"));
        assert_eq!(
            tender.awarding_criteria[0].description.as_deref(),
            Some("Precio")
        );
        assert_eq!(tender.awarding_criteria[0].weight, Some(80.0));
        assert_eq!(tender.documents[0].document_type, "PCAP");
        assert_eq!(tender.documents[0].name.as_deref(), Some("PCAP.pdf"));
        assert_eq!(
            tender.documents[0].url.as_deref(),
            Some("https://example.test/pcap.pdf")
        );
        assert_eq!(tender.documents[0].hash.as_deref(), Some("abc"));
    }
}
