//! Forward-only schema migrations driven by `PRAGMA user_version`.

use rusqlite::Connection;

use crate::StoreError;

/// The schema version this build understands. Must match the last migration.
pub const SCHEMA_VERSION: u32 = 3;

/// One migration: version number, name and embedded SQL.
struct Migration {
    version: u32,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "0001_init",
        sql: include_str!("../migrations/world/0001_init.sql"),
    },
    Migration {
        version: 2,
        name: "0002_game",
        sql: include_str!("../migrations/world/0002_game.sql"),
    },
    Migration {
        version: 3,
        name: "0003_rival_temperament",
        sql: include_str!("../migrations/world/0003_rival_temperament.sql"),
    },
];

/// Read `PRAGMA user_version`.
pub fn schema_version(conn: &Connection) -> Result<u32, StoreError> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    u32::try_from(version)
        .map_err(|_| StoreError::Sqlite(rusqlite::Error::IntegralValueOutOfRange(0, version)))
}

/// Apply every migration newer than the current schema version.
///
/// Each migration runs in its own transaction together with the
/// `user_version` bump. A database from a newer build is refused. Applied
/// migrations are also recorded in `_migrations` once that audit table exists.
pub fn migrate(conn: &mut Connection) -> Result<u32, StoreError> {
    let current = schema_version(conn)?;
    if current > SCHEMA_VERSION {
        return Err(StoreError::SchemaTooNew {
            found: current,
            supported: SCHEMA_VERSION,
        });
    }

    for migration in MIGRATIONS {
        if migration.version <= current {
            continue;
        }
        debug_assert!(
            !migration.name.is_empty(),
            "migration name must not be empty"
        );
        let tx = conn.transaction()?;
        tx.execute_batch(migration.sql)?;
        tx.pragma_update(None, "user_version", migration.version)?;
        tx.commit()?;
    }

    let version = schema_version(conn)?;
    if version >= 2 {
        // Mirror the applied migrations into the audit table.
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
            .unwrap_or(0);
        for migration in MIGRATIONS {
            if migration.version <= version {
                conn.execute(
                    "INSERT OR IGNORE INTO _migrations (version, name, applied_utc_ms)
                     VALUES (?1, ?2, ?3)",
                    rusqlite::params![migration.version, migration.name, now_ms],
                )?;
            }
        }
    }
    Ok(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_migration_matches_schema_version() {
        let last = MIGRATIONS.last().expect("at least one migration");
        assert_eq!(last.version, SCHEMA_VERSION);
        for (index, migration) in MIGRATIONS.iter().enumerate() {
            assert_eq!(
                migration.version as usize,
                index + 1,
                "migration versions must count up from 1"
            );
            assert!(!migration.name.is_empty());
            assert!(!migration.sql.trim().is_empty());
        }
    }
}
