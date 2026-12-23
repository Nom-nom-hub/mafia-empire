use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("schema version {found} is newer than this build supports ({supported})")]
    SchemaTooNew { found: u32, supported: u32 },
    #[error("save format version {found} is newer than this build supports ({supported})")]
    SaveTooNew { found: u32, supported: u32 },
    #[error("save '{0}' was not found")]
    SaveNotFound(String),
    #[error("save '{0}' failed the integrity check")]
    SaveCorrupt(String),
    #[error("save '{0}' already exists")]
    SaveExists(String),
    #[error("invalid save: {0}")]
    InvalidSave(String),
    #[error("invalid save JSON: {0}")]
    SaveJson(#[from] serde_json::Error),
}
