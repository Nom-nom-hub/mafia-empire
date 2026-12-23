//! Data-driven content for MAFIA EMPIRE.
//!
//! Phase 0 defines the manifest format, its validation rules and its hash.
//! Full content kinds (crimes, businesses, properties, ...) arrive in Phase 1
//! and Phase 6.

use me_core::{CanonicalError, ContentHash, hash_canonical};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The only content format version this build understands.
pub const CONTENT_FORMAT_VERSION: u32 = 1;
/// Rules version shipped with this build. Bumped when rules change outcomes.
pub const RULES_VERSION: u32 = 1;
/// Version string used by the Phase 0 proof save. No real content pack exists yet.
pub const BOOTSTRAP_CONTENT_VERSION: &str = "0.0.1";

/// Top-level manifest of a content pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentManifest {
    /// Format version of the content files.
    pub format_version: u32,
    /// Semantic version of this content pack, for example `1.0.0`.
    pub content_version: String,
    /// Rules version the content was written for.
    pub rules_version: u32,
    /// Number of definitions in the pack. Used by the count tests.
    pub counts: ContentCounts,
}

/// Definition counts. Every target in the GDD is checked against these.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentCounts {
    pub cities: u32,
    pub districts: u32,
    pub crimes: u32,
    pub businesses: u32,
    pub properties: u32,
    pub items: u32,
    pub vehicles: u32,
    pub skills: u32,
    pub achievements: u32,
    pub events: u32,
}

#[derive(Debug, Error)]
pub enum ContentError {
    #[error("invalid content JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported content format version {found}; this build supports {supported}")]
    UnsupportedFormat { found: u32, supported: u32 },
    #[error("content_version must be major.minor.patch with numbers only, got '{0}'")]
    BadVersion(String),
    #[error("rules_version must be 1 or higher")]
    BadRulesVersion,
    #[error("count '{name}' must be greater than zero")]
    EmptyCount { name: &'static str },
    #[error("cannot hash content: {0}")]
    Hash(#[from] CanonicalError),
}

impl ContentManifest {
    /// Parse and validate a manifest from JSON text.
    pub fn parse(json: &str) -> Result<Self, ContentError> {
        let manifest: Self = serde_json::from_str(json)?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Check every rule a valid manifest must follow.
    pub fn validate(&self) -> Result<(), ContentError> {
        if self.format_version != CONTENT_FORMAT_VERSION {
            return Err(ContentError::UnsupportedFormat {
                found: self.format_version,
                supported: CONTENT_FORMAT_VERSION,
            });
        }
        if !is_semver_triplet(&self.content_version) {
            return Err(ContentError::BadVersion(self.content_version.clone()));
        }
        if self.rules_version == 0 {
            return Err(ContentError::BadRulesVersion);
        }
        let counts = &self.counts;
        let named = [
            ("cities", counts.cities),
            ("districts", counts.districts),
            ("crimes", counts.crimes),
            ("businesses", counts.businesses),
            ("properties", counts.properties),
            ("items", counts.items),
            ("vehicles", counts.vehicles),
            ("skills", counts.skills),
            ("achievements", counts.achievements),
            ("events", counts.events),
        ];
        for (name, value) in named {
            if value == 0 {
                return Err(ContentError::EmptyCount { name });
            }
        }
        Ok(())
    }

    /// BLAKE3 hash of the canonical manifest bytes. Part of the handshake.
    pub fn hash(&self) -> Result<ContentHash, ContentError> {
        Ok(hash_canonical(self)?)
    }
}

fn is_semver_triplet(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_json() -> String {
        serde_json::json!({
            "format_version": 1,
            "content_version": "1.0.0",
            "rules_version": 1,
            "counts": {
                "cities": 5,
                "districts": 52,
                "crimes": 110,
                "businesses": 32,
                "properties": 54,
                "items": 110,
                "vehicles": 44,
                "skills": 24,
                "achievements": 56,
                "events": 120
            }
        })
        .to_string()
    }

    #[test]
    fn accepts_a_valid_manifest() {
        let manifest = ContentManifest::parse(&valid_json()).expect("valid manifest");
        assert_eq!(manifest.content_version, "1.0.0");
        assert_eq!(manifest.counts.crimes, 110);
        assert_eq!(manifest.hash().expect("hash").to_hex().len(), 64);
    }

    #[test]
    fn rejects_unknown_fields() {
        let mut value: serde_json::Value = serde_json::from_str(&valid_json()).unwrap();
        value["surprise"] = serde_json::json!(true);
        assert!(matches!(
            ContentManifest::parse(&value.to_string()),
            Err(ContentError::Json(_))
        ));
    }

    #[test]
    fn rejects_future_format_version() {
        let mut value: serde_json::Value = serde_json::from_str(&valid_json()).unwrap();
        value["format_version"] = serde_json::json!(2);
        assert!(matches!(
            ContentManifest::parse(&value.to_string()),
            Err(ContentError::UnsupportedFormat {
                found: 2,
                supported: 1
            })
        ));
    }

    #[test]
    fn rejects_bad_versions() {
        for bad in ["1.0", "1.0.0-beta", "v1.0.0", "", "1..0"] {
            let mut value: serde_json::Value = serde_json::from_str(&valid_json()).unwrap();
            value["content_version"] = serde_json::json!(bad);
            assert!(
                matches!(
                    ContentManifest::parse(&value.to_string()),
                    Err(ContentError::BadVersion(_))
                ),
                "expected BadVersion for '{bad}'"
            );
        }
    }

    #[test]
    fn rejects_zero_or_missing_rules_version() {
        let mut value: serde_json::Value = serde_json::from_str(&valid_json()).unwrap();
        value["rules_version"] = serde_json::json!(0);
        assert!(matches!(
            ContentManifest::parse(&value.to_string()),
            Err(ContentError::BadRulesVersion)
        ));
    }

    #[test]
    fn rejects_zero_counts() {
        let mut value: serde_json::Value = serde_json::from_str(&valid_json()).unwrap();
        value["counts"]["events"] = serde_json::json!(0);
        assert!(matches!(
            ContentManifest::parse(&value.to_string()),
            Err(ContentError::EmptyCount { name: "events" })
        ));
    }

    #[test]
    fn hash_is_stable_for_equal_manifests() {
        let a = ContentManifest::parse(&valid_json()).unwrap();
        let b = ContentManifest::parse(&valid_json()).unwrap();
        assert_eq!(a.hash().unwrap(), b.hash().unwrap());
    }
}
