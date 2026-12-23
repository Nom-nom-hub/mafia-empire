//! Two world databases are fully independent. Nothing is shared between them,
//! so later multiplayer tests cannot be faked by one shared file.

use me_store::repo::ledger::{
    Direction, NewPosting, NewTransaction, account_balance, ledger_check, open_account, post,
};
use me_store::repo::players::{NewPlayer, get_player, insert_player};
use me_store::{SAVE_FORMAT_VERSION, SAVE_MAGIC, SaveEnvelope, StoreError, WorldStore};
use rusqlite::Connection;
use serde_json::json;
use tempfile::tempdir;

fn envelope(label: &str) -> SaveEnvelope {
    SaveEnvelope {
        format: SAVE_MAGIC.to_owned(),
        format_version: SAVE_FORMAT_VERSION,
        rules_version: 1,
        content_version: "0.1.0".to_owned(),
        content_hash: "f".repeat(64),
        created_utc_ms: 1_797_984_000_000,
        payload: json!({"label": label}),
    }
}

fn fund(conn: &Connection, tx_id: &str, amount: i64) {
    post(
        conn,
        &NewTransaction {
            id: tx_id.to_owned(),
            tick: 1,
            created_utc_ms: 1,
            kind: "fund".to_owned(),
            actor_type: None,
            actor_id: None,
            ref_type: None,
            ref_id: None,
            idempotency_key: format!("key-{tx_id}"),
            memo: None,
            postings: vec![
                NewPosting {
                    account_id: "source".to_owned(),
                    direction: Direction::Credit,
                    amount_cents: amount,
                },
                NewPosting {
                    account_id: "wallet".to_owned(),
                    direction: Direction::Debit,
                    amount_cents: amount,
                },
            ],
        },
    )
    .expect("fund");
}

#[test]
fn two_world_databases_are_independent() {
    let dir = tempdir().expect("tempdir");
    let path_a = dir.path().join("worlds").join("alpha.db");
    let path_b = dir.path().join("worlds").join("beta.db");

    let store_a = WorldStore::open(&path_a).expect("open a");
    let store_b = WorldStore::open(&path_b).expect("open b");
    assert_ne!(path_a, path_b);

    // Same keys and same ids in both databases, different values.
    store_a.set_meta("world_id", "world-alpha").expect("meta a");
    store_b.set_meta("world_id", "world-beta").expect("meta b");
    store_a.save("save-1", &envelope("alpha")).expect("save a");
    store_b.save("save-1", &envelope("beta")).expect("save b");

    {
        let conn_a = store_a.connection().expect("conn a");
        let conn_b = store_b.connection().expect("conn b");
        insert_player(
            conn_a,
            &NewPlayer {
                player_id: "p1".to_owned(),
                public_key: vec![1],
                display_name: "Alpha Player".to_owned(),
                role: "host".to_owned(),
                joined_utc_ms: 1,
            },
        )
        .expect("player a");
        insert_player(
            conn_b,
            &NewPlayer {
                player_id: "p1".to_owned(),
                public_key: vec![2],
                display_name: "Beta Player".to_owned(),
                role: "player".to_owned(),
                joined_utc_ms: 2,
            },
        )
        .expect("player b");

        open_account(conn_a, "source", "source", None, None, 1_000_000).expect("src a");
        open_account(conn_a, "wallet", "wallet", Some("character"), Some("c1"), 0).expect("wal a");
        open_account(conn_b, "source", "source", None, None, 1_000_000).expect("src b");
        open_account(conn_b, "wallet", "wallet", Some("character"), Some("c2"), 0).expect("wal b");

        fund(conn_a, "tx-a", 80_000);
        fund(conn_b, "tx-b", 20_000);
    }

    // Values never leak across the two files.
    assert_eq!(
        store_a.get_meta("world_id").expect("meta a"),
        Some("world-alpha".to_owned())
    );
    assert_eq!(
        store_b.get_meta("world_id").expect("meta b"),
        Some("world-beta".to_owned())
    );
    assert_eq!(store_a.load("save-1").expect("a"), envelope("alpha"));
    assert_eq!(store_b.load("save-1").expect("b"), envelope("beta"));
    assert_eq!(
        get_player(store_a.connection().expect("a"), "p1")
            .expect("player a")
            .display_name,
        "Alpha Player"
    );
    assert_eq!(
        get_player(store_b.connection().expect("b"), "p1")
            .expect("player b")
            .display_name,
        "Beta Player"
    );
    assert_eq!(
        account_balance(store_a.connection().expect("a"), "wallet").expect("bal a"),
        80_000
    );
    assert_eq!(
        account_balance(store_b.connection().expect("b"), "wallet").expect("bal b"),
        20_000
    );

    // A write in one database is invisible in the other.
    store_a.set_meta("only_a", "yes").expect("meta");
    assert_eq!(store_b.get_meta("only_a").expect("meta"), None);
    ledger_check(store_a.connection().expect("a")).expect("a balanced");
    ledger_check(store_b.connection().expect("b")).expect("b balanced");

    // Tampering with one file does not damage or affect the other.
    let raw_a = Connection::open(&path_a).expect("raw a");
    raw_a
        .execute(
            "UPDATE saves SET payload = '{\"label\":\"broken\"}' WHERE id = 'save-1'",
            [],
        )
        .expect("tamper a");
    assert!(matches!(
        store_a.load("save-1"),
        Err(StoreError::SaveCorrupt(_))
    ));
    assert!(store_a.integrity_check().is_err());
    assert_eq!(store_b.load("save-1").expect("b loads"), envelope("beta"));
    store_b.integrity_check().expect("b integrity");
    assert_eq!(
        account_balance(store_b.connection().expect("b"), "wallet").expect("bal b"),
        20_000
    );
    drop(raw_a);

    // Removing one file does not affect the other.
    drop(store_a);
    std::fs::remove_file(&path_a).expect("remove a");
    assert!(!path_a.exists());
    assert!(path_b.exists());
    assert_eq!(store_b.load("save-1").expect("b loads"), envelope("beta"));
    store_b
        .integrity_check()
        .expect("b integrity after a is gone");

    // A fresh database at the removed path starts empty, not with beta's data.
    let fresh = WorldStore::open(&path_a).expect("fresh a");
    assert_eq!(fresh.save_count().expect("count"), 0);
    assert_eq!(fresh.get_meta("world_id").expect("meta"), None);
}
