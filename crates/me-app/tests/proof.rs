use std::path::Path;

use me_app::{PROOF_SAVE_ID, PROOF_WORLD_ID, prove_sqlite};
use tempfile::tempdir;

#[test]
fn proof_opens_sqlite_migrates_and_reads_back_a_save() {
    let dir = tempdir().expect("tempdir");
    let probe = prove_sqlite(dir.path()).expect("proof");

    assert_eq!(probe.schema_version, me_store::SCHEMA_VERSION);
    assert_eq!(probe.schema_version, 3);
    assert_eq!(probe.world_id, PROOF_WORLD_ID);
    assert_eq!(probe.save_id, PROOF_SAVE_ID);
    assert_eq!(probe.save_format_version, me_store::SAVE_FORMAT_VERSION);
    assert!(probe.save_roundtrip_ok);
    assert!(probe.integrity_ok);
    assert_eq!(probe.save_count, 1);
    assert!(Path::new(&probe.db_path).exists());
    assert!(Path::new(&probe.db_path).ends_with(Path::new("worlds").join("proof.db")));
}

#[test]
fn proof_is_idempotent_on_the_same_data_dir() {
    let dir = tempdir().expect("tempdir");
    let first = prove_sqlite(dir.path()).expect("first proof");
    let second = prove_sqlite(dir.path()).expect("second proof");
    assert_eq!(first, second);
}

#[test]
fn separate_data_dirs_are_independent_worlds() {
    let dir_a = tempdir().expect("tempdir a");
    let dir_b = tempdir().expect("tempdir b");
    let a = prove_sqlite(dir_a.path()).expect("proof a");
    let b = prove_sqlite(dir_b.path()).expect("proof b");

    assert_ne!(a.db_path, b.db_path);
    assert_eq!(a.save_count, 1);
    assert_eq!(b.save_count, 1);
}
