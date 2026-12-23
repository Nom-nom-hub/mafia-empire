//! Application info and the Phase 0 SQLite proof.

use std::path::Path;

use me_content::{BOOTSTRAP_CONTENT_VERSION, RULES_VERSION};
use me_core::hash_canonical;
use me_store::{SAVE_FORMAT_VERSION, SAVE_MAGIC, SaveEnvelope, StoreError, WorldStore};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Fixed world id used by the Phase 0 proof world.
pub const PROOF_WORLD_ID: &str = "00000000-0000-7000-8000-000000000001";
/// Fixed save id used by the Phase 0 proof world.
pub const PROOF_SAVE_ID: &str = "proof-save-1";
/// Fixed creation time for the proof save (2026-12-23T00:00:00Z) so runs match.
pub const PROOF_CREATED_UTC_MS: u64 = 1_797_984_000_000;

/// Identity of the running build. Shown in the shell and sent at handshake.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub protocol_version: String,
    pub rules_version: u32,
    pub schema_version: u32,
    pub save_format_version: u32,
}

/// Result of the SQLite proof. Every field is read back from the database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SqliteProbe {
    pub db_path: String,
    pub schema_version: u32,
    pub world_id: String,
    pub save_id: String,
    pub save_format_version: u32,
    pub content_version: String,
    pub save_roundtrip_ok: bool,
    pub integrity_ok: bool,
    pub save_count: u64,
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("cannot hash content: {0}")]
    Hash(#[from] me_core::CanonicalError),
    #[error("serialization failed: {0}")]
    Json(#[from] serde_json::Error),
    #[error("world error: {0}")]
    World(#[from] crate::world::WorldError),
    #[error("{0}")]
    WorldUnloadable(String),
}

/// Information about this build.
pub fn app_info() -> AppInfo {
    AppInfo {
        name: "Mafia Empire".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        protocol_version: me_net::PROTOCOL_VERSION.to_owned(),
        rules_version: RULES_VERSION,
        schema_version: me_store::SCHEMA_VERSION,
        save_format_version: SAVE_FORMAT_VERSION,
    }
}

/// Open `<data_dir>/worlds/proof.db`, apply the migration, write a versioned
/// save, read it back and run the integrity check. Safe to call repeatedly.
pub fn prove_sqlite(data_dir: &Path) -> Result<SqliteProbe, AppError> {
    let info = app_info();
    let db_path = data_dir.join("worlds").join("proof.db");
    let store = WorldStore::open(&db_path)?;

    let content_hash = hash_canonical(&"mafia-empire-bootstrap-content")?.to_hex();

    let envelope = SaveEnvelope {
        format: SAVE_MAGIC.to_owned(),
        format_version: SAVE_FORMAT_VERSION,
        rules_version: info.rules_version,
        content_version: BOOTSTRAP_CONTENT_VERSION.to_owned(),
        content_hash,
        created_utc_ms: PROOF_CREATED_UTC_MS,
        payload: serde_json::json!({
            "proof": "shell reads sqlite",
            "tick": 0,
        }),
    };

    // First run writes the world metadata and the save. Later runs verify them.
    match store.get_meta("world_id")? {
        Some(existing) if existing != PROOF_WORLD_ID => {
            return Err(AppError::Store(StoreError::InvalidSave(format!(
                "proof database belongs to world '{existing}'"
            ))));
        }
        Some(_) => {}
        None => {
            store.set_meta("world_id", PROOF_WORLD_ID)?;
            store.set_meta("rules_version", &info.rules_version.to_string())?;
        }
    }

    match store.load(PROOF_SAVE_ID) {
        Ok(existing) => {
            if existing != envelope {
                return Err(AppError::Store(StoreError::SaveCorrupt(
                    PROOF_SAVE_ID.to_owned(),
                )));
            }
        }
        Err(StoreError::SaveNotFound(_)) => store.save(PROOF_SAVE_ID, &envelope)?,
        Err(other) => return Err(AppError::Store(other)),
    }

    let loaded = store.load(PROOF_SAVE_ID)?;
    let world_id = store.get_meta("world_id")?.unwrap_or_default();
    let integrity_ok = store.integrity_check().is_ok();

    Ok(SqliteProbe {
        db_path: db_path.display().to_string(),
        schema_version: store.schema_version()?,
        world_id,
        save_id: PROOF_SAVE_ID.to_owned(),
        save_format_version: loaded.format_version,
        content_version: loaded.content_version.clone(),
        save_roundtrip_ok: loaded == envelope,
        integrity_ok,
        save_count: store.save_count()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_reports_the_contract_versions() {
        let info = app_info();
        assert_eq!(info.name, "Mafia Empire");
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.protocol_version, me_net::PROTOCOL_VERSION);
        assert_eq!(info.rules_version, RULES_VERSION);
        assert_eq!(info.schema_version, me_store::SCHEMA_VERSION);
        assert_eq!(info.save_format_version, SAVE_FORMAT_VERSION);
    }
}
