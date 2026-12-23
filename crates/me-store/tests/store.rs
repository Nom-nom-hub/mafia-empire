use std::fs;

use me_store::{
    SAVE_FORMAT_VERSION, SAVE_MAGIC, SCHEMA_VERSION, SaveEnvelope, StoreError, WorldStore,
};
use rusqlite::Connection;
use serde_json::json;
use tempfile::tempdir;

fn envelope() -> SaveEnvelope {
    SaveEnvelope {
        format: SAVE_MAGIC.to_owned(),
        format_version: SAVE_FORMAT_VERSION,
        rules_version: 1,
        content_version: "0.0.1".to_owned(),
        content_hash: "b".repeat(64),
        created_utc_ms: 1_797_984_000_000,
        payload: json!({"tick": 12, "cash_cents": 100_000, "label": "proof"}),
    }
}

#[test]
fn open_creates_schema_v1_and_runs_migrations_once() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("worlds").join("w1.db");

    let store = WorldStore::open(&path).expect("open");
    assert_eq!(store.schema_version().expect("version"), SCHEMA_VERSION);
    assert!(path.exists());

    let conn = Connection::open(&path).expect("raw open");
    let tables: Vec<String> = {
        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .expect("prepare");
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .expect("query");
        rows.collect::<Result<Vec<_>, _>>().expect("collect")
    };
    assert!(tables.contains(&"world_meta".to_owned()));
    assert!(tables.contains(&"saves".to_owned()));
    drop(conn);
    drop(store);

    let reopened = WorldStore::open(&path).expect("reopen");
    assert_eq!(reopened.schema_version().expect("version"), SCHEMA_VERSION);
}

#[test]
fn metadata_round_trips_and_persists() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("w.db");

    {
        let store = WorldStore::open(&path).expect("open");
        store.set_meta("world_id", "world-abc").expect("set");
        store.set_meta("world_id", "world-def").expect("replace");
        assert_eq!(
            store.get_meta("world_id").expect("get"),
            Some("world-def".to_owned())
        );
        assert_eq!(store.get_meta("missing").expect("get"), None);
    }

    let store = WorldStore::open(&path).expect("reopen");
    assert_eq!(
        store.get_meta("world_id").expect("get"),
        Some("world-def".to_owned())
    );
}

#[test]
fn save_round_trip_and_integrity() {
    let dir = tempdir().expect("tempdir");
    let store = WorldStore::open(&dir.path().join("w.db")).expect("open");

    store.save("save-1", &envelope()).expect("save");
    assert_eq!(store.save_count().expect("count"), 1);

    let loaded = store.load("save-1").expect("load");
    assert_eq!(loaded, envelope());
    assert!(store.integrity_check().is_ok());

    // A duplicate id is refused.
    assert!(matches!(
        store.save("save-1", &envelope()),
        Err(StoreError::SaveExists(_))
    ));
    // A missing save is a typed error.
    assert!(matches!(
        store.load("nope"),
        Err(StoreError::SaveNotFound(_))
    ));
}

#[test]
fn tampered_payload_is_detected() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("w.db");
    let store = WorldStore::open(&path).expect("open");
    store.save("save-1", &envelope()).expect("save");

    // Edit the row behind the store's back, as a disk edit or a bug would.
    let conn = Connection::open(&path).expect("raw open");
    conn.execute(
        "UPDATE saves SET payload = ?1 WHERE id = 'save-1'",
        [r#"{"tick":12,"cash_cents":999999999,"label":"proof"}"#],
    )
    .expect("tamper");

    assert!(matches!(
        store.load("save-1"),
        Err(StoreError::SaveCorrupt(_))
    ));
    assert!(store.integrity_check().is_err());
}

#[test]
fn future_save_format_is_refused() {
    let dir = tempdir().expect("tempdir");
    let store = WorldStore::open(&dir.path().join("w.db")).expect("open");

    let mut future = envelope();
    future.format_version = SAVE_FORMAT_VERSION + 1;
    assert!(matches!(
        store.save("future", &future),
        Err(StoreError::SaveTooNew { .. })
    ));
    assert_eq!(store.save_count().expect("count"), 0);
}

#[test]
fn wrong_magic_is_refused() {
    let dir = tempdir().expect("tempdir");
    let store = WorldStore::open(&dir.path().join("w.db")).expect("open");

    let mut bad = envelope();
    bad.format = "not-a-save".to_owned();
    assert!(matches!(
        store.save("bad", &bad),
        Err(StoreError::InvalidSave(_))
    ));
}

#[test]
fn newer_schema_is_refused() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("w.db");
    {
        let conn = Connection::open(&path).expect("raw open");
        conn.pragma_update(None, "user_version", 999).expect("bump");
    }
    let result = WorldStore::open(&path);
    assert!(matches!(
        result,
        Err(StoreError::SchemaTooNew { found: 999, .. })
    ));
    drop(fs::metadata(&path));
}
