//! The world database handle: SQLite file, migrations, metadata and saves.

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};

use crate::migrations::migrate;
use crate::save::SaveEnvelope;
use crate::{SCHEMA_VERSION, StoreError};

/// One world database file. Owns one SQLite connection.
pub struct WorldStore {
    conn: Connection,
}

impl WorldStore {
    /// Open or create a world database and apply pending migrations.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }

        let mut conn = Connection::open(path)?;
        let journal_mode: String =
            conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;
        if !journal_mode.eq_ignore_ascii_case("wal") {
            return Err(StoreError::InvalidSave(format!(
                "could not enable WAL journal mode (got '{journal_mode}')"
            )));
        }
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(Duration::from_millis(5_000))?;

        migrate(&mut conn)?;
        Ok(Self { conn })
    }

    /// The schema version of the open database.
    pub fn schema_version(&self) -> Result<u32, StoreError> {
        crate::migrations::schema_version(&self.conn)
    }

    /// Write or replace a metadata key.
    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO world_meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Read a metadata key.
    pub fn get_meta(&self, key: &str) -> Result<Option<String>, StoreError> {
        let value = self
            .conn
            .query_row(
                "SELECT value FROM world_meta WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value)
    }

    /// Write a save. Fails if the id already exists or the save is invalid.
    pub fn save(&self, id: &str, envelope: &SaveEnvelope) -> Result<(), StoreError> {
        if id.trim().is_empty() {
            return Err(StoreError::InvalidSave("save id is empty".to_owned()));
        }
        envelope.validate()?;
        let payload = serde_json::to_string(&envelope.payload)?;
        let checksum = envelope.checksum()?;
        let changed = self.conn.execute(
            "INSERT INTO saves (
                id, format_version, rules_version, content_version,
                content_hash, created_utc_ms, payload, checksum
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO NOTHING",
            params![
                id,
                envelope.format_version,
                envelope.rules_version,
                envelope.content_version,
                envelope.content_hash,
                i64::try_from(envelope.created_utc_ms).map_err(|_| StoreError::InvalidSave(
                    "created_utc_ms is too large".to_owned()
                ))?,
                payload,
                checksum
            ],
        )?;
        if changed == 0 {
            return Err(StoreError::SaveExists(id.to_owned()));
        }
        Ok(())
    }

    /// Read a save and verify its integrity checksum.
    pub fn load(&self, id: &str) -> Result<SaveEnvelope, StoreError> {
        let row = self
            .conn
            .query_row(
                "SELECT format_version, rules_version, content_version, content_hash,
                        created_utc_ms, payload, checksum
                 FROM saves WHERE id = ?1",
                params![id],
                |row| {
                    Ok((
                        row.get::<_, u32>(0)?,
                        row.get::<_, u32>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, String>(6)?,
                    ))
                },
            )
            .optional()?;

        let Some((
            format_version,
            rules_version,
            content_version,
            content_hash,
            created_utc_ms_raw,
            payload,
            stored_checksum,
        )) = row
        else {
            return Err(StoreError::SaveNotFound(id.to_owned()));
        };
        let created_utc_ms = u64::try_from(created_utc_ms_raw)
            .map_err(|_| StoreError::InvalidSave("created_utc_ms is negative".to_owned()))?;

        let envelope = SaveEnvelope {
            format: crate::SAVE_MAGIC.to_owned(),
            format_version,
            rules_version,
            content_version,
            content_hash,
            created_utc_ms,
            payload: serde_json::from_str(&payload)?,
        };
        envelope.validate()?;
        if envelope.checksum()? != stored_checksum {
            return Err(StoreError::SaveCorrupt(id.to_owned()));
        }
        Ok(envelope)
    }

    /// Number of saves in the database.
    pub fn save_count(&self) -> Result<u64, StoreError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM saves", [], |row| row.get(0))?;
        Ok(count.max(0) as u64)
    }

    /// Full integrity check: SQLite structure, schema version and every save checksum.
    pub fn integrity_check(&self) -> Result<(), StoreError> {
        let result: String = self
            .conn
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        if !result.eq_ignore_ascii_case("ok") {
            return Err(StoreError::InvalidSave(format!(
                "sqlite integrity_check failed: {result}"
            )));
        }

        if self.schema_version()? != SCHEMA_VERSION {
            return Err(StoreError::InvalidSave(format!(
                "schema version mismatch: expected {SCHEMA_VERSION}"
            )));
        }

        let ids: Vec<String> = {
            let mut stmt = self.conn.prepare("SELECT id FROM saves ORDER BY id")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for id in ids {
            self.load(&id)?;
        }
        Ok(())
    }
}
