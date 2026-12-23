//! The world database handle: SQLite file, migrations, metadata, saves,
//! backups, verified restore and integrity checks.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use crate::migrations::migrate;
use crate::repo::ledger;
use crate::save::SaveEnvelope;
use crate::{SCHEMA_VERSION, StoreError};

/// Number of rotated backups kept per world.
pub const BACKUPS_KEPT: usize = 5;

/// What one backup wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupInfo {
    /// Path of the new backup file.
    pub path: PathBuf,
    /// Size of the backup in bytes.
    pub size_bytes: u64,
    /// Backup files kept after rotation.
    pub kept: usize,
}

/// One world database file. Owns at most one SQLite connection.
pub struct WorldStore {
    conn: Option<Connection>,
    path: PathBuf,
}

fn configure(conn: &Connection) -> Result<(), StoreError> {
    let journal_mode: String =
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;
    if !journal_mode.eq_ignore_ascii_case("wal") {
        return Err(StoreError::InvalidSave(format!(
            "could not enable WAL journal mode (got '{journal_mode}')"
        )));
    }
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.busy_timeout(Duration::from_millis(5_000))?;
    Ok(())
}

fn now_utc_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// Read a save row from any connection and verify its checksum.
fn load_save_from_conn(conn: &Connection, id: &str) -> Result<SaveEnvelope, StoreError> {
    let row = conn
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

/// Verify a database file without opening it through a `WorldStore`.
///
/// Opens the file read-only and checks: SQLite integrity, schema version,
/// foreign keys, ledger consistency and every save checksum.
pub fn verify_database(path: &Path) -> Result<(), StoreError> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| {
        StoreError::BackupInvalid(format!("cannot open {}: {error}", path.display()))
    })?;

    let result: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|error| StoreError::BackupInvalid(error.to_string()))?;
    if !result.eq_ignore_ascii_case("ok") {
        return Err(StoreError::BackupInvalid(format!(
            "sqlite integrity_check failed: {result}"
        )));
    }
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| StoreError::BackupInvalid(error.to_string()))?;
    if version != i64::from(SCHEMA_VERSION) {
        return Err(StoreError::BackupInvalid(format!(
            "schema version {version} does not match supported {SCHEMA_VERSION}"
        )));
    }

    let mut fk = conn
        .prepare("PRAGMA foreign_key_check")
        .map_err(|error| StoreError::BackupInvalid(error.to_string()))?;
    let mut rows = fk
        .query([])
        .map_err(|error| StoreError::BackupInvalid(error.to_string()))?;
    if rows
        .next()
        .map_err(|error| StoreError::BackupInvalid(error.to_string()))?
        .is_some()
    {
        return Err(StoreError::BackupInvalid(
            "foreign_key_check reported a violation".to_owned(),
        ));
    }
    drop(rows);
    drop(fk);

    ledger::ledger_check(&conn).map_err(|error| StoreError::BackupInvalid(error.to_string()))?;

    let ids: Vec<String> = {
        let mut stmt = conn
            .prepare("SELECT id FROM saves ORDER BY id")
            .map_err(|error| StoreError::BackupInvalid(error.to_string()))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|error| StoreError::BackupInvalid(error.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| StoreError::BackupInvalid(error.to_string()))?
    };
    for id in ids {
        load_save_from_conn(&conn, &id)
            .map_err(|error| StoreError::BackupInvalid(error.to_string()))?;
    }
    Ok(())
}

/// Result of reading one save from a verified database file (a backup).
#[derive(Debug, Clone, PartialEq)]
pub struct BackupSnapshot {
    pub envelope: SaveEnvelope,
    pub state_hash: Option<String>,
}

/// Read one save from a backup file without modifying it.
///
/// The file is opened read-only and verified first: SQLite integrity, schema
/// version, foreign keys, ledger consistency and every save checksum.
pub fn read_backup_snapshot(path: &Path, save_id: &str) -> Result<BackupSnapshot, StoreError> {
    verify_database(path)?;
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| {
        StoreError::BackupInvalid(format!("cannot open {}: {error}", path.display()))
    })?;
    let envelope = load_save_from_conn(&conn, save_id)?;
    let state_hash: Option<String> = conn
        .query_row(
            "SELECT value FROM world_meta WHERE key = 'state_hash'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    Ok(BackupSnapshot {
        envelope,
        state_hash,
    })
}

impl WorldStore {
    /// Open or create a world database and apply pending migrations.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }

        let mut conn = Connection::open(path)?;
        configure(&conn)?;
        migrate(&mut conn)?;
        Ok(Self {
            conn: Some(conn),
            path: path.to_path_buf(),
        })
    }

    /// The file path of this world database.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The open connection, or `ConnectionClosed` after a failed close.
    pub fn connection(&self) -> Result<&Connection, StoreError> {
        self.conn.as_ref().ok_or(StoreError::ConnectionClosed)
    }

    /// Close the connection early (for example before replacing the file).
    pub fn close(&mut self) {
        self.conn = None;
    }

    /// The schema version of the open database.
    pub fn schema_version(&self) -> Result<u32, StoreError> {
        crate::migrations::schema_version(self.connection()?)
    }

    /// Write or replace a metadata key.
    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.connection()?.execute(
            "INSERT INTO world_meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Read a metadata key.
    pub fn get_meta(&self, key: &str) -> Result<Option<String>, StoreError> {
        let value = self
            .connection()?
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
        let changed = self.connection()?.execute(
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

    /// Write or replace a save in place. Used for the live "current" save.
    pub fn put_save(&self, id: &str, envelope: &SaveEnvelope) -> Result<(), StoreError> {
        if id.trim().is_empty() {
            return Err(StoreError::InvalidSave("save id is empty".to_owned()));
        }
        envelope.validate()?;
        let payload = serde_json::to_string(&envelope.payload)?;
        let checksum = envelope.checksum()?;
        self.connection()?.execute(
            "INSERT INTO saves (
                id, format_version, rules_version, content_version,
                content_hash, created_utc_ms, payload, checksum
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                format_version = excluded.format_version,
                rules_version = excluded.rules_version,
                content_version = excluded.content_version,
                content_hash = excluded.content_hash,
                created_utc_ms = excluded.created_utc_ms,
                payload = excluded.payload,
                checksum = excluded.checksum",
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
        Ok(())
    }

    /// Read a save and verify its integrity checksum.
    pub fn load(&self, id: &str) -> Result<SaveEnvelope, StoreError> {
        load_save_from_conn(self.connection()?, id)
    }

    /// Number of saves in the database.
    pub fn save_count(&self) -> Result<u64, StoreError> {
        let count: i64 = self
            .connection()?
            .query_row("SELECT COUNT(*) FROM saves", [], |row| row.get(0))?;
        Ok(count.max(0) as u64)
    }

    /// Full integrity check: SQLite structure, schema version, foreign keys,
    /// ledger conservation and every save checksum.
    pub fn integrity_check(&self) -> Result<(), StoreError> {
        let conn = self.connection()?;
        let result: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        if !result.eq_ignore_ascii_case("ok") {
            return Err(StoreError::InvalidSave(format!(
                "sqlite integrity_check failed: {result}"
            )));
        }

        if crate::migrations::schema_version(conn)? != SCHEMA_VERSION {
            return Err(StoreError::InvalidSave(format!(
                "schema version mismatch: expected {SCHEMA_VERSION}"
            )));
        }

        let mut fk = conn.prepare("PRAGMA foreign_key_check")?;
        if fk.query([])?.next()?.is_some() {
            return Err(StoreError::InvalidSave(
                "foreign_key_check reported a violation".to_owned(),
            ));
        }
        ledger::ledger_check(conn)?;

        let ids: Vec<String> = {
            let mut stmt = conn.prepare("SELECT id FROM saves ORDER BY id")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for id in ids {
            self.load(&id)?;
        }
        Ok(())
    }

    /// Online backup of the open database into `backup_dir`.
    ///
    /// The backup is written with the SQLite backup API, verified, then old
    /// backups are rotated so only the newest `BACKUPS_KEPT` stay.
    pub fn backup(&mut self, backup_dir: &Path) -> Result<BackupInfo, StoreError> {
        fs::create_dir_all(backup_dir)?;
        let name = format!(
            "world-backup-{:013}-{}.db",
            now_utc_ms(),
            std::process::id()
        );
        let path = backup_dir.join(name);
        {
            let source = self.conn.as_ref().ok_or(StoreError::ConnectionClosed)?;
            let mut destination = Connection::open(&path)?;
            let backup = Backup::new(source, &mut destination)?;
            backup.run_to_completion(256, Duration::from_millis(0), None)?;
        }
        verify_database(&path)?;
        let kept = rotate_backups(backup_dir, BACKUPS_KEPT)?;
        let size_bytes = fs::metadata(&path)?.len();
        Ok(BackupInfo {
            path,
            size_bytes,
            kept,
        })
    }

    /// Restore the world database from a backup file.
    ///
    /// The backup is verified first. The current database is kept as
    /// `<file>.restore-backup.db`. If anything fails, the current database is
    /// left untouched and the error says why.
    pub fn restore_from_backup(&mut self, backup_path: &Path) -> Result<(), StoreError> {
        if !backup_path.is_file() {
            return Err(StoreError::BackupInvalid(format!(
                "{} does not exist or is not a file",
                backup_path.display()
            )));
        }
        verify_database(backup_path)?;

        let previous_path = previous_copy_path(&self.path);
        self.close();

        if let Err(error) = self.swap_in(backup_path, &previous_path) {
            // Put the current file back if it was replaced.
            if previous_path.exists() {
                let _ = fs::copy(&previous_path, &self.path);
            }
            return match self.reopen() {
                Ok(()) => Err(error),
                Err(reopen_error) => Err(StoreError::RestoreFailed(format!(
                    "{error}; the previous database could not be reopened: {reopen_error}"
                ))),
            };
        }
        self.reopen()
    }

    fn swap_in(&self, backup_path: &Path, previous_path: &Path) -> Result<(), StoreError> {
        // Keep the previous database for the player when one exists.
        if self.path.exists() {
            fs::copy(&self.path, previous_path)?;
        }

        // Stage the backup next to the database, then replace it atomically.
        let staging = self.path.with_extension("restore-tmp");
        fs::copy(backup_path, &staging)?;
        remove_sidecars(&self.path);
        fs::rename(&staging, &self.path)?;
        Ok(())
    }

    fn reopen(&mut self) -> Result<(), StoreError> {
        match Self::open(&self.path) {
            Ok(store) => {
                self.conn = store.conn;
                Ok(())
            }
            Err(error) => Err(StoreError::RestoreFailed(format!(
                "cannot reopen after restore: {error}"
            ))),
        }
    }
}

fn remove_sidecars(path: &Path) {
    for suffix in ["-wal", "-shm"] {
        let mut sidecar = path.as_os_str().to_os_string();
        sidecar.push(suffix);
        let _ = fs::remove_file(PathBuf::from(sidecar));
    }
}

fn previous_copy_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".restore-backup.db");
    PathBuf::from(name)
}

/// Keep the newest `keep` backup files in `backup_dir`; return how many remain.
fn rotate_backups(backup_dir: &Path, keep: usize) -> Result<usize, StoreError> {
    let mut backups: Vec<PathBuf> = fs::read_dir(backup_dir)?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.is_file()
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("world-backup-") && name.ends_with(".db"))
        })
        .collect();
    backups.sort();
    let mut kept = backups.len();
    while kept > keep {
        let oldest = backups.remove(0);
        fs::remove_file(oldest)?;
        kept -= 1;
    }
    Ok(kept)
}
