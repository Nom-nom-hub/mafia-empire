use std::fs;

use me_store::{
    BACKUPS_KEPT, SAVE_FORMAT_VERSION, SAVE_MAGIC, SaveEnvelope, StoreError, WorldStore,
    verify_database,
};
use rusqlite::Connection;
use serde_json::json;
use tempfile::tempdir;

fn envelope(label: &str) -> SaveEnvelope {
    SaveEnvelope {
        format: SAVE_MAGIC.to_owned(),
        format_version: SAVE_FORMAT_VERSION,
        rules_version: 1,
        content_version: "0.1.0".to_owned(),
        content_hash: "e".repeat(64),
        created_utc_ms: 1_797_984_000_000,
        payload: json!({"tick": 12, "label": label}),
    }
}

fn backup_files(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("read backup dir")
        .filter_map(|entry| {
            entry
                .ok()
                .map(|e| e.file_name().to_string_lossy().into_owned())
        })
        .filter(|name| name.ends_with(".db"))
        .collect();
    names.sort();
    names
}

#[test]
fn backup_rotates_and_keeps_the_newest_five() {
    let dir = tempdir().expect("tempdir");
    let backup_dir = dir.path().join("backups");
    let mut store = WorldStore::open(&dir.path().join("world.db")).expect("open");
    store.set_meta("stage", "s1").expect("meta");
    store.save("save-1", &envelope("one")).expect("save");

    let mut last = None;
    for index in 0..(BACKUPS_KEPT + 2) {
        store.set_meta("stage", &format!("s{index}")).expect("meta");
        last = Some(store.backup(&backup_dir).expect("backup"));
        // Backup file names are time-ordered with a millisecond stamp; make
        // sure two backups in the same millisecond still get different names.
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let info = last.expect("last backup");
    assert!(info.path.exists());
    assert!(info.size_bytes > 0);
    assert_eq!(info.kept, BACKUPS_KEPT);
    let names = backup_files(&backup_dir);
    assert_eq!(names.len(), BACKUPS_KEPT);
    assert!(
        matches!(info.path.file_name().unwrap().to_str(), Some(n) if names.contains(&n.to_owned()))
    );

    // Every kept backup verifies and loads the save.
    for name in &names {
        let path = backup_dir.join(name);
        verify_database(&path).expect("backup verifies");
        let backup_store = WorldStore::open(&path).expect("open backup");
        assert_eq!(backup_store.load("save-1").expect("load"), envelope("one"));
    }
}

#[test]
fn restore_rolls_back_state_keeps_previous_file_and_verifies() {
    let dir = tempdir().expect("tempdir");
    let world_path = dir.path().join("world.db");
    let backup_dir = dir.path().join("backups");
    let mut store = WorldStore::open(&world_path).expect("open");
    store.set_meta("stage", "v1").expect("meta");
    store.save("save-1", &envelope("v1")).expect("save");

    let backup = store.backup(&backup_dir).expect("backup");
    verify_database(&backup.path).expect("backup verifies");

    // Move the world forward after the backup.
    store.set_meta("stage", "v2").expect("meta");
    store.save("save-2", &envelope("v2")).expect("save");
    assert_eq!(store.load("save-1").expect("load"), envelope("v1"));

    store.restore_from_backup(&backup.path).expect("restore");

    assert_eq!(
        store.get_meta("stage").expect("meta"),
        Some("v1".to_owned())
    );
    assert_eq!(store.load("save-1").expect("load"), envelope("v1"));
    assert!(matches!(
        store.load("save-2"),
        Err(StoreError::SaveNotFound(_))
    ));
    assert_eq!(store.save_count().expect("count"), 1);
    store.integrity_check().expect("integrity after restore");

    // The previous database was kept for the player.
    let previous_path = dir.path().join("world.db.restore-backup.db");
    assert!(previous_path.exists());
    let previous = WorldStore::open(&previous_path).expect("open previous");
    assert_eq!(
        previous.get_meta("stage").expect("meta"),
        Some("v2".to_owned())
    );
    assert_eq!(previous.load("save-2").expect("load"), envelope("v2"));
    previous.integrity_check().expect("previous integrity");

    // The restore works on the reopened store: more writes persist.
    store.set_meta("stage", "v3").expect("meta");
    drop(store);
    let reopened = WorldStore::open(&world_path).expect("reopen");
    assert_eq!(
        reopened.get_meta("stage").expect("meta"),
        Some("v3".to_owned())
    );
}

#[test]
fn damaged_backup_fails_restore_and_leaves_current_database_untouched() {
    let dir = tempdir().expect("tempdir");
    let world_path = dir.path().join("world.db");
    let mut store = WorldStore::open(&world_path).expect("open");
    store.set_meta("stage", "current").expect("meta");
    store.save("save-1", &envelope("current")).expect("save");

    // 1. A file that is not SQLite at all.
    let garbage = dir.path().join("garbage.db");
    fs::write(&garbage, b"this is not a database").expect("write garbage");
    let error = store.restore_from_backup(&garbage).expect_err("must fail");
    assert!(
        matches!(error, StoreError::BackupInvalid(_)),
        "got {error:?}"
    );
    assert!(error.to_string().contains("backup is invalid"));
    assert_eq!(
        store.get_meta("stage").expect("meta"),
        Some("current".to_owned())
    );
    assert_eq!(store.load("save-1").expect("load"), envelope("current"));
    store.integrity_check().expect("current untouched");

    // 2. A missing backup path.
    let missing = dir.path().join("nope.db");
    let error = store.restore_from_backup(&missing).expect_err("must fail");
    assert!(matches!(error, StoreError::BackupInvalid(_)));
    assert_eq!(
        store.get_meta("stage").expect("meta"),
        Some("current".to_owned())
    );

    // 3. A real SQLite copy whose save row was tampered with.
    let valid_backup = store.backup(&dir.path().join("backups")).expect("backup");
    let tampered = dir.path().join("tampered.db");
    fs::copy(&valid_backup.path, &tampered).expect("copy");
    {
        let conn = Connection::open(&tampered).expect("raw open");
        conn.execute(
            "UPDATE saves SET payload = '{\"label\":\"evil\",\"tick\":12}' WHERE id = 'save-1'",
            [],
        )
        .expect("tamper");
    }
    let error = store.restore_from_backup(&tampered).expect_err("must fail");
    assert!(
        matches!(error, StoreError::BackupInvalid(_)),
        "got {error:?}"
    );
    assert_eq!(
        store.get_meta("stage").expect("meta"),
        Some("current".to_owned())
    );
    assert_eq!(store.load("save-1").expect("load"), envelope("current"));
    store.integrity_check().expect("current still untouched");

    // 4. A copy with a newer schema version is refused too.
    let future = dir.path().join("future.db");
    fs::copy(&valid_backup.path, &future).expect("copy");
    {
        let conn = Connection::open(&future).expect("raw open");
        conn.pragma_update(None, "user_version", 999).expect("bump");
    }
    let error = store.restore_from_backup(&future).expect_err("must fail");
    assert!(matches!(error, StoreError::BackupInvalid(_)));
    assert_eq!(
        store.get_meta("stage").expect("meta"),
        Some("current".to_owned())
    );
}

#[test]
fn verified_restore_passes_full_integrity_and_rejects_ledger_mismatch() {
    let dir = tempdir().expect("tempdir");
    let world_path = dir.path().join("world.db");
    let mut store = WorldStore::open(&world_path).expect("open");
    me_store::repo::ledger::open_account(
        store.connection().expect("conn"),
        "wallet:a",
        "wallet",
        Some("character"),
        Some("a"),
        0,
    )
    .expect("account");
    let backup = store.backup(&dir.path().join("backups")).expect("backup");
    verify_database(&backup.path).expect("verify");

    // Break the backup's cached balance: restore must refuse it.
    let broken = dir.path().join("broken-ledger.db");
    fs::copy(&backup.path, &broken).expect("copy");
    {
        let conn = Connection::open(&broken).expect("raw open");
        conn.execute(
            "UPDATE accounts SET balance_cents = 500 WHERE id = 'wallet:a'",
            [],
        )
        .expect("tamper");
    }
    let error = store.restore_from_backup(&broken).expect_err("must fail");
    assert!(matches!(error, StoreError::BackupInvalid(_)));
    assert!(error.to_string().contains("ledger"));
    // The real backup still restores.
    store.restore_from_backup(&backup.path).expect("restore");
    store.integrity_check().expect("integrity");
}
