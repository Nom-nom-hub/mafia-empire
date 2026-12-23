//! Canonical bytes and BLAKE3 hashes for state, saves and content.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CanonicalError {
    #[error("canonical serialization failed: {0}")]
    Serialize(#[from] serde_json::Error),
    #[error("invalid hex hash: {0}")]
    InvalidHex(String),
}

/// A 32-byte BLAKE3 hash, shown as 64 lowercase hex characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContentHash([u8; 32]);

impl ContentHash {
    /// Wrap raw hash bytes.
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Parse 64 hex characters.
    pub fn from_hex(hex: &str) -> Result<Self, CanonicalError> {
        if hex.len() != 64 {
            return Err(CanonicalError::InvalidHex(format!(
                "expected 64 characters, got {}",
                hex.len()
            )));
        }
        let (pairs, remainder) = hex.as_bytes().as_chunks::<2>();
        if remainder.len() != hex.len() % 2 {
            return Err(CanonicalError::InvalidHex("length changed".to_owned()));
        }
        let mut bytes = [0u8; 32];
        for (index, pair) in pairs.iter().enumerate() {
            let text = std::str::from_utf8(pair)
                .map_err(|_| CanonicalError::InvalidHex("not valid UTF-8".to_owned()))?;
            let Some(slot) = bytes.get_mut(index) else {
                return Err(CanonicalError::InvalidHex("hash is too long".to_owned()));
            };
            *slot = u8::from_str_radix(text, 16)
                .map_err(|_| CanonicalError::InvalidHex(format!("bad byte '{text}'")))?;
        }
        Ok(Self(bytes))
    }

    /// Lowercase hex string.
    pub fn to_hex(self) -> String {
        let mut out = String::with_capacity(64);
        for byte in self.0 {
            use std::fmt::Write as _;
            // Writing into a String cannot fail.
            let _ = write!(out, "{byte:02x}");
        }
        out
    }

    /// The raw hash bytes.
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl Serialize for ContentHash {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for ContentHash {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::from_hex(&text).map_err(serde::de::Error::custom)
    }
}

/// Hash raw bytes with BLAKE3.
pub fn hash_bytes(bytes: &[u8]) -> ContentHash {
    ContentHash(*blake3::hash(bytes).as_bytes())
}

/// Canonical bytes for a value.
///
/// Types used for hashing and signing must be structs with a fixed field order
/// and ordered collections only. `serde_json::Value` maps are sorted by key, so
/// their encoding is stable too.
pub fn canonical_bytes<T: Serialize>(value: &T) -> Result<Vec<u8>, CanonicalError> {
    Ok(serde_json::to_vec(value)?)
}

/// Hash the canonical bytes of a value.
pub fn hash_canonical<T: Serialize>(value: &T) -> Result<ContentHash, CanonicalError> {
    Ok(hash_bytes(&canonical_bytes(value)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize)]
    struct Sample {
        tick: u64,
        label: &'static str,
    }

    #[test]
    fn same_value_same_hash() {
        let a = Sample {
            tick: 42,
            label: "vesper-bay",
        };
        let b = Sample {
            tick: 42,
            label: "vesper-bay",
        };
        let hash_a = hash_canonical(&a).expect("hash a").to_hex();
        let hash_b = hash_canonical(&b).expect("hash b").to_hex();
        assert_eq!(hash_a, hash_b);
    }

    #[test]
    fn different_value_different_hash() {
        let a = Sample {
            tick: 42,
            label: "vesper-bay",
        };
        let b = Sample {
            tick: 43,
            label: "vesper-bay",
        };
        assert_ne!(
            hash_canonical(&a).expect("hash a"),
            hash_canonical(&b).expect("hash b")
        );
    }

    #[test]
    fn field_order_is_the_declared_order() {
        let value = Sample {
            tick: 7,
            label: "x",
        };
        assert_eq!(
            canonical_bytes(&value).expect("bytes"),
            br#"{"tick":7,"label":"x"}"#.to_vec()
        );
    }

    #[test]
    fn hex_round_trip() {
        let hash = hash_bytes(b"mafia-empire");
        let hex = hash.to_hex();
        assert_eq!(hex.len(), 64);
        assert_eq!(ContentHash::from_hex(&hex).expect("parse hex"), hash);
    }

    #[test]
    fn rejects_bad_hex() {
        assert!(ContentHash::from_hex("abc").is_err());
        assert!(ContentHash::from_hex(&"z".repeat(64)).is_err());
    }

    #[test]
    fn hash_serializes_as_hex_string() {
        let hash = hash_bytes(b"x");
        let json = serde_json::to_string(&hash).expect("serialize");
        assert_eq!(json, format!("\"{}\"", hash.to_hex()));
        let back: ContentHash = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, hash);
    }
}
