//! Peer-to-peer protocol for MAFIA EMPIRE.
//!
//! Phase 0 provides the wire contract: protocol version, frame size caps and
//! the validated `Hello` handshake message. The libp2p transport (QUIC,
//! Kademlia, GossipSub, relay, DCUtR) is added in Phase 8 and stays behind
//! this crate's API.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Wire protocol version. Major changes break compatibility.
pub const PROTOCOL_VERSION: &str = "1.0.0";
/// Wire protocol major version.
pub const PROTOCOL_MAJOR: u32 = 1;
/// Maximum number of feature flags in a handshake.
pub const MAX_FEATURES: usize = 32;
/// Maximum length of one feature flag.
pub const MAX_FEATURE_LEN: usize = 64;

/// Maximum sizes of one message frame, in bytes (see docs/NETWORKING.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeCaps {
    pub control: usize,
    pub intent: usize,
    pub commit: usize,
    pub snapshot_chunk: usize,
    pub snapshot_total: usize,
    pub chat: usize,
    pub direct_message: usize,
    pub gossip: usize,
    pub rpc_request: usize,
}

/// Default frame limits. Checked before any buffer is allocated.
pub const DEFAULT_SIZE_CAPS: SizeCaps = SizeCaps {
    control: 8 * 1024,
    intent: 16 * 1024,
    commit: 256 * 1024,
    snapshot_chunk: 1024 * 1024,
    snapshot_total: 64 * 1024 * 1024,
    chat: 2 * 1024,
    direct_message: 4 * 1024,
    gossip: 4 * 1024,
    rpc_request: 16 * 1024,
};

/// First message on every direct stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hello {
    /// Semantic protocol version, for example `1.0.0`.
    pub protocol: String,
    /// Rules version of the sender.
    pub rules_version: u32,
    /// BLAKE3 hex hash of the content pack.
    pub content_hash: String,
    /// World the sender wants to reach.
    pub world_id: String,
    /// Optional protocol features, for example `snapshot-v1`.
    pub features: Vec<String>,
    /// 16 random bytes as 32 hex characters.
    pub nonce: String,
    /// libp2p peer ID of the sender.
    pub player_id: String,
    /// Ed25519 signature over the Hello fields, as hex.
    pub sig: String,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum NetError {
    #[error("protocol version '{0}' is not major.minor.patch")]
    MalformedProtocol(String),
    #[error("incompatible protocol major {found}; this build speaks major {supported}")]
    IncompatibleProtocol { found: u32, supported: u32 },
    #[error("incompatible rules version {found}; expected {expected}")]
    IncompatibleRules { found: u32, expected: u32 },
    #[error("field '{0}' is missing or empty")]
    MissingField(&'static str),
    #[error("frame of {size} bytes exceeds the cap of {cap} bytes")]
    FrameTooLarge { size: usize, cap: usize },
    #[error("too many feature flags (max {MAX_FEATURES})")]
    TooManyFeatures,
    #[error("feature flag is too long (max {MAX_FEATURE_LEN} characters)")]
    FeatureTooLong,
    #[error("nonce must be 32 hex characters")]
    BadNonce,
}

impl fmt::Display for SizeCaps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "SizeCaps {{ control: {}, intent: {}, commit: {} }}",
            self.control, self.intent, self.commit
        )
    }
}

/// Parse a `major.minor.patch` version with numeric parts only.
pub fn parse_protocol_major(version: &str) -> Result<u32, NetError> {
    let mut parts = version.split('.');
    let (Some(major), Some(minor), Some(patch), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(NetError::MalformedProtocol(version.to_owned()));
    };
    let numeric = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    if !numeric(major) || !numeric(minor) || !numeric(patch) {
        return Err(NetError::MalformedProtocol(version.to_owned()));
    }
    major
        .parse::<u32>()
        .map_err(|_| NetError::MalformedProtocol(version.to_owned()))
}

/// Reject a frame before reading it into memory.
pub fn check_frame_len(size: usize, cap: usize) -> Result<(), NetError> {
    if size > cap {
        Err(NetError::FrameTooLarge { size, cap })
    } else {
        Ok(())
    }
}

impl Hello {
    /// Validate the handshake before any other message is accepted.
    ///
    /// Signature verification happens in `me-net` once the transport layer
    /// exists (Phase 8). This function checks structure, version and sizes.
    pub fn validate(&self, expected_rules_version: u32) -> Result<(), NetError> {
        let major = parse_protocol_major(&self.protocol)?;
        if major != PROTOCOL_MAJOR {
            return Err(NetError::IncompatibleProtocol {
                found: major,
                supported: PROTOCOL_MAJOR,
            });
        }
        if self.rules_version != expected_rules_version {
            return Err(NetError::IncompatibleRules {
                found: self.rules_version,
                expected: expected_rules_version,
            });
        }
        if self.content_hash.trim().is_empty() {
            return Err(NetError::MissingField("content_hash"));
        }
        if self.world_id.trim().is_empty() {
            return Err(NetError::MissingField("world_id"));
        }
        if self.player_id.trim().is_empty() {
            return Err(NetError::MissingField("player_id"));
        }
        if self.sig.trim().is_empty() {
            return Err(NetError::MissingField("sig"));
        }
        if self.nonce.len() != 32 || !self.nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(NetError::BadNonce);
        }
        if self.features.len() > MAX_FEATURES {
            return Err(NetError::TooManyFeatures);
        }
        if self
            .features
            .iter()
            .any(|feature| feature.len() > MAX_FEATURE_LEN)
        {
            return Err(NetError::FeatureTooLong);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello() -> Hello {
        Hello {
            protocol: "1.0.0".to_owned(),
            rules_version: 1,
            content_hash: "a".repeat(64),
            world_id: "world-1".to_owned(),
            features: vec!["snapshot-v1".to_owned()],
            nonce: "0123456789abcdef0123456789abcdef".to_owned(),
            player_id: "12D3KooWExample".to_owned(),
            sig: "beef".to_owned(),
        }
    }

    #[test]
    fn accepts_a_valid_hello() {
        assert_eq!(hello().validate(1), Ok(()));
    }

    #[test]
    fn rejects_incompatible_protocol_major() {
        let mut message = hello();
        message.protocol = "2.0.0".to_owned();
        assert_eq!(
            message.validate(1),
            Err(NetError::IncompatibleProtocol {
                found: 2,
                supported: 1
            })
        );
    }

    #[test]
    fn rejects_malformed_protocol() {
        for bad in ["1.0", "1.0.0.0", "one.two.three", ""] {
            let mut message = hello();
            message.protocol = bad.to_owned();
            assert!(matches!(
                message.validate(1),
                Err(NetError::MalformedProtocol(_))
            ));
        }
    }

    #[test]
    fn rejects_rules_version_mismatch() {
        assert_eq!(
            hello().validate(2),
            Err(NetError::IncompatibleRules {
                found: 1,
                expected: 2
            })
        );
    }

    #[test]
    fn rejects_missing_or_bad_fields() {
        type Mutation = fn(&mut Hello);
        let cases: [(&str, Mutation); 6] = [
            ("content_hash", |h| h.content_hash.clear()),
            ("world_id", |h| h.world_id.clear()),
            ("player_id", |h| h.player_id.clear()),
            ("sig", |h| h.sig.clear()),
            ("nonce", |h| h.nonce = "xyz".to_owned()),
            ("nonce-empty", |h| h.nonce.clear()),
        ];
        for (name, mutate) in cases {
            let mut message = hello();
            mutate(&mut message);
            assert!(
                message.validate(1).is_err(),
                "expected failure for case {name}"
            );
        }
    }

    #[test]
    fn rejects_feature_abuse() {
        let mut message = hello();
        message.features = vec!["x".to_owned(); MAX_FEATURES + 1];
        assert_eq!(message.validate(1), Err(NetError::TooManyFeatures));

        let mut message = hello();
        message.features = vec!["x".repeat(MAX_FEATURE_LEN + 1)];
        assert_eq!(message.validate(1), Err(NetError::FeatureTooLong));
    }

    #[test]
    fn hello_rejects_unknown_fields_on_decode() {
        let json = r#"{"protocol":"1.0.0","rules_version":1,"content_hash":"x","world_id":"w","features":[],"nonce":"00000000000000000000000000000000","player_id":"p","sig":"s","extra":true}"#;
        assert!(serde_json::from_str::<Hello>(json).is_err());
    }

    #[test]
    fn frame_cap_is_checked() {
        assert_eq!(check_frame_len(8, 8), Ok(()));
        assert_eq!(
            check_frame_len(9, 8),
            Err(NetError::FrameTooLarge { size: 9, cap: 8 })
        );
    }

    #[test]
    fn default_caps_are_ordered() {
        let caps = DEFAULT_SIZE_CAPS;
        assert!(caps.control >= 8 * 1024);
        assert!(caps.commit >= caps.intent);
        assert!(caps.snapshot_chunk <= caps.snapshot_total);
        assert!(caps.chat < caps.commit);
    }
}
