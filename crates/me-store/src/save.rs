//! Versioned save envelope with an integrity checksum.

use serde::{Deserialize, Serialize};

use crate::StoreError;

/// Magic string that must be the first field of every save.
pub const SAVE_MAGIC: &str = "mafia-empire-save";
/// The only save format version this build can write and read.
pub const SAVE_FORMAT_VERSION: u32 = 1;

/// A versioned save. The payload is the canonical serialized world state.
///
/// Phase 0 stores the payload as JSON. Later phases keep the same envelope
/// (magic, format version, rules version, content version and hash, checksum).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveEnvelope {
    /// Always `SAVE_MAGIC`.
    pub format: String,
    /// Envelope format version, see `SAVE_FORMAT_VERSION`.
    pub format_version: u32,
    /// Rules version that produced the state.
    pub rules_version: u32,
    /// Content version that produced the state.
    pub content_version: String,
    /// Content hash at save time.
    pub content_hash: String,
    /// UTC milliseconds when the save was created.
    pub created_utc_ms: u64,
    /// Canonical world state payload.
    pub payload: serde_json::Value,
}

#[derive(Serialize)]
struct Checksummed<'a> {
    format: &'a str,
    format_version: u32,
    rules_version: u32,
    content_version: &'a str,
    content_hash: &'a str,
    created_utc_ms: u64,
    payload: &'a serde_json::Value,
}

impl SaveEnvelope {
    /// Check magic, format version and required fields.
    pub fn validate(&self) -> Result<(), StoreError> {
        if self.format != SAVE_MAGIC {
            return Err(StoreError::InvalidSave(format!(
                "format must be '{SAVE_MAGIC}', got '{}'",
                self.format
            )));
        }
        if self.format_version == 0 {
            return Err(StoreError::InvalidSave(
                "format_version must be 1 or higher".to_owned(),
            ));
        }
        if self.format_version > SAVE_FORMAT_VERSION {
            return Err(StoreError::SaveTooNew {
                found: self.format_version,
                supported: SAVE_FORMAT_VERSION,
            });
        }
        if self.rules_version == 0 {
            return Err(StoreError::InvalidSave(
                "rules_version must be 1 or higher".to_owned(),
            ));
        }
        if self.content_version.trim().is_empty() {
            return Err(StoreError::InvalidSave(
                "content_version is empty".to_owned(),
            ));
        }
        if self.content_hash.trim().is_empty() {
            return Err(StoreError::InvalidSave("content_hash is empty".to_owned()));
        }
        Ok(())
    }

    /// BLAKE3 hex checksum over the canonical envelope bytes (without checksum).
    pub fn checksum(&self) -> Result<String, StoreError> {
        let body = Checksummed {
            format: &self.format,
            format_version: self.format_version,
            rules_version: self.rules_version,
            content_version: &self.content_version,
            content_hash: &self.content_hash,
            created_utc_ms: self.created_utc_ms,
            payload: &self.payload,
        };
        let bytes = serde_json::to_vec(&body)?;
        Ok(blake3::hash(&bytes).to_hex().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> SaveEnvelope {
        SaveEnvelope {
            format: SAVE_MAGIC.to_owned(),
            format_version: SAVE_FORMAT_VERSION,
            rules_version: 1,
            content_version: "0.0.1".to_owned(),
            content_hash: "a".repeat(64),
            created_utc_ms: 1_797_984_000_000,
            payload: json!({"tick": 0, "cash_cents": 100000}),
        }
    }

    #[test]
    fn valid_envelope_passes() {
        assert!(sample().validate().is_ok());
    }

    #[test]
    fn checksum_changes_when_payload_or_header_changes() {
        let base = sample().checksum().expect("checksum");
        let mut edited = sample();
        edited.payload = json!({"tick": 1, "cash_cents": 100000});
        assert_ne!(base, edited.checksum().expect("checksum"));

        let mut edited_header = sample();
        edited_header.rules_version = 2;
        assert_ne!(base, edited_header.checksum().expect("checksum"));
    }

    #[test]
    fn checksum_is_stable() {
        assert_eq!(
            sample().checksum().expect("checksum"),
            sample().checksum().expect("checksum")
        );
    }

    #[test]
    fn rejects_bad_magic_and_future_format() {
        let mut bad = sample();
        bad.format = "other".to_owned();
        assert!(matches!(bad.validate(), Err(StoreError::InvalidSave(_))));

        let mut future = sample();
        future.format_version = SAVE_FORMAT_VERSION + 1;
        assert!(matches!(
            future.validate(),
            Err(StoreError::SaveTooNew { .. })
        ));
    }
}
