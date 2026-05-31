use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use ulid::Ulid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub id: Ulid,
    pub path: PathBuf,
    pub line_start: u32,
    pub line_end: u32,
    pub blob_sha: String,
    pub kind: RecordKind,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assumption: Option<String>,
    pub confidence: Confidence,
    pub author: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RecordKind {
    Decision,
    Assumption,
    AlternativeRejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Confidence {
    High,
    Medium,
    Low,
    Guessing,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_round_trips_through_json() {
        let record = Record {
            id: Ulid::from_string("01ARZ3NDEKTSV4RRFFQ69G5FAV").unwrap(),
            path: PathBuf::from("src/lib.rs"),
            line_start: 10,
            line_end: 20,
            blob_sha: "abc123def456".into(),
            kind: RecordKind::Decision,
            text: "Returns Decimal not float — see #2188".into(),
            assumption: Some("caller never mixes currencies".into()),
            confidence: Confidence::High,
            author: "alice".into(),
            created_at: DateTime::parse_from_rfc3339("2026-03-14T12:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
        };

        let json = serde_json::to_string_pretty(&record).expect("serialize");
        let decoded: Record = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(record, decoded);
    }

    #[test]
    fn record_without_assumption_omits_field() {
        let record = Record {
            id: Ulid::new(),
            path: PathBuf::from("x.rs"),
            line_start: 1,
            line_end: 1,
            blob_sha: "0".into(),
            kind: RecordKind::Decision,
            text: "t".into(),
            assumption: None,
            confidence: Confidence::Low,
            author: "a".into(),
            created_at: Utc::now(),
        };
        let value: serde_json::Value = serde_json::to_value(&record).unwrap();
        assert!(value.get("assumption").is_none(), "assumption field should be omitted when None");
    }

    #[test]
    fn enums_serialize_as_kebab_case() {
        assert_eq!(
            serde_json::to_string(&RecordKind::AlternativeRejected).unwrap(),
            "\"alternative-rejected\""
        );
        assert_eq!(
            serde_json::to_string(&Confidence::Guessing).unwrap(),
            "\"guessing\""
        );
    }
}
