use me_store::{
    SAVE_FORMAT_VERSION, SAVE_MAGIC, SaveEnvelope, WorldStore, repo::ledger, repo::players,
};
use rusqlite::Connection;
use serde_json::json;
use tempfile::tempdir;

const V1_SQL: &str = include_str!("../migrations/world/0001_init.sql");

fn build_v1_database(path: &std::path::Path, envelope: &SaveEnvelope) {
    let conn = Connection::open(path).expect("open v1");
    conn.execute_batch(V1_SQL).expect("v1 schema");
    conn.pragma_update(None, "user_version", 1)
        .expect("version");
    conn.execute(
        "INSERT INTO world_meta (key, value) VALUES ('world_id', 'world-v1')",
        [],
    )
    .expect("meta");
    let payload = serde_json::to_string(&envelope.payload).expect("payload");
    conn.execute(
        "INSERT INTO saves (
            id, format_version, rules_version, content_version,
            content_hash, created_utc_ms, payload, checksum
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        rusqlite::params![
            "save-v1",
            envelope.format_version,
            envelope.rules_version,
            envelope.content_version,
            envelope.content_hash,
            i64::try_from(envelope.created_utc_ms).expect("ms"),
            payload,
            envelope.checksum().expect("checksum")
        ],
    )
    .expect("save row");
}

fn envelope() -> SaveEnvelope {
    SaveEnvelope {
        format: SAVE_MAGIC.to_owned(),
        format_version: SAVE_FORMAT_VERSION,
        rules_version: 1,
        content_version: "0.1.0".to_owned(),
        content_hash: "c".repeat(64),
        created_utc_ms: 1_797_984_000_000,
        payload: json!({"cash_cents": 100, "tick": 12}),
    }
}

#[test]
fn v1_database_migrates_to_v3_and_keeps_its_data() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("world.db");
    let original = envelope();
    build_v1_database(&path, &original);

    let store = WorldStore::open(&path).expect("open migrates");
    assert_eq!(store.schema_version().expect("version"), 3);
    assert_eq!(
        store.get_meta("world_id").expect("meta"),
        Some("world-v1".to_owned())
    );
    assert_eq!(store.load("save-v1").expect("load"), original);
    store.integrity_check().expect("integrity after migration");

    let conn = store.connection().expect("conn");
    // New tables are usable right after the migration.
    ledger::open_account(
        conn,
        "wallet:c1",
        "wallet",
        Some("character"),
        Some("c1"),
        0,
    )
    .expect("account");
    players::insert_player(
        conn,
        &players::NewPlayer {
            player_id: "p1".to_owned(),
            public_key: vec![1, 2, 3],
            display_name: "V1 Player".to_owned(),
            role: "host".to_owned(),
            joined_utc_ms: 1,
        },
    )
    .expect("player");
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM _migrations", [], |row| row.get(0))
        .expect("audit count");
    assert_eq!(count, 3);
    drop(store);

    // Opening again is a no-op migration and the new data persists.
    let reopened = WorldStore::open(&path).expect("reopen");
    assert_eq!(reopened.schema_version().expect("version"), 3);
    assert_eq!(reopened.load("save-v1").expect("load"), original);
    assert_eq!(
        players::get_player(reopened.connection().expect("conn"), "p1")
            .expect("player")
            .display_name,
        "V1 Player"
    );
    reopened.integrity_check().expect("integrity");
}

#[test]
fn newer_schema_is_refused_without_touching_the_file() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("future.db");
    {
        let conn = Connection::open(&path).expect("open");
        conn.execute_batch(V1_SQL).expect("schema");
        conn.pragma_update(None, "user_version", 99).expect("bump");
    }
    let result = WorldStore::open(&path);
    assert!(matches!(
        result,
        Err(me_store::StoreError::SchemaTooNew { found: 99, .. })
    ));
    let conn = Connection::open(&path).expect("open raw");
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("version");
    assert_eq!(version, 99);
}
