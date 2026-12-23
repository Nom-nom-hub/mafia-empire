use me_store::repo::ledger::{
    Direction, NewPosting, NewTransaction, account_balance, entries_for_tx,
    entry_count_for_account, get_account, ledger_check, open_account, post,
};
use me_store::{StoreError, WorldStore};
use tempfile::tempdir;

fn tx(id: &str, from: &str, to: &str, amount: i64) -> NewTransaction {
    NewTransaction {
        id: id.to_owned(),
        tick: 10,
        created_utc_ms: 1_797_984_000_000,
        kind: "transfer".to_owned(),
        actor_type: Some("character".to_owned()),
        actor_id: Some("c1".to_owned()),
        ref_type: None,
        ref_id: None,
        idempotency_key: format!("key-{id}"),
        memo: Some("test".to_owned()),
        postings: vec![
            NewPosting {
                account_id: from.to_owned(),
                direction: Direction::Credit,
                amount_cents: amount,
            },
            NewPosting {
                account_id: to.to_owned(),
                direction: Direction::Debit,
                amount_cents: amount,
            },
        ],
    }
}

fn setup() -> (tempfile::TempDir, WorldStore) {
    let dir = tempdir().expect("tempdir");
    let store = WorldStore::open(&dir.path().join("world.db")).expect("open");
    let conn = store.connection().expect("conn");
    open_account(conn, "source:external", "source", None, None, 1_000_000).expect("source");
    open_account(
        conn,
        "wallet:c1",
        "wallet",
        Some("character"),
        Some("c1"),
        0,
    )
    .expect("wallet");
    open_account(conn, "org:treasury", "treasury", Some("org"), Some("o1"), 0).expect("treasury");
    open_account(conn, "sink:tax", "sink", None, None, i64::MAX).expect("sink");
    (dir, store)
}

#[test]
fn postings_are_stored_as_balanced_pairs_and_balances_update() {
    let (_dir, store) = setup();
    let conn = store.connection().expect("conn");

    post(conn, &tx("t1", "source:external", "wallet:c1", 50_000)).expect("fund");
    post(conn, &tx("t2", "wallet:c1", "org:treasury", 12_000)).expect("dues");

    assert_eq!(account_balance(conn, "wallet:c1").expect("balance"), 38_000);
    assert_eq!(
        account_balance(conn, "org:treasury").expect("balance"),
        12_000
    );
    assert_eq!(
        account_balance(conn, "source:external").expect("balance"),
        -50_000
    );

    let entries = entries_for_tx(conn, "t2").expect("entries");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].account_id, "wallet:c1");
    assert_eq!(entries[0].direction, Direction::Credit);
    assert_eq!(entries[1].account_id, "org:treasury");
    assert_eq!(entries[1].direction, Direction::Debit);
    assert_eq!(
        entry_count_for_account(conn, "wallet:c1").expect("count"),
        2
    );

    // Version starts at 1 and every post that touches the account bumps it.
    let wallet = get_account(conn, "wallet:c1").expect("account");
    assert_eq!(wallet.balance_version, 3);

    ledger_check(conn).expect("ledger check");
    store.integrity_check().expect("integrity");
}

#[test]
fn unbalanced_or_invalid_transactions_store_nothing() {
    let (_dir, store) = setup();
    let conn = store.connection().expect("conn");

    let mut unbalanced = tx("bad-1", "source:external", "wallet:c1", 1_000);
    unbalanced.postings[1].amount_cents = 999;
    assert!(matches!(
        post(conn, &unbalanced),
        Err(StoreError::Ledger(_))
    ));

    let mut zero = tx("bad-2", "source:external", "wallet:c1", 1_000);
    zero.postings[0].amount_cents = 0;
    zero.postings[1].amount_cents = 0;
    assert!(matches!(post(conn, &zero), Err(StoreError::Ledger(_))));

    let one_posting = NewTransaction {
        postings: vec![NewPosting {
            account_id: "wallet:c1".to_owned(),
            direction: Direction::Debit,
            amount_cents: 10,
        }],
        ..tx("bad-3", "source:external", "wallet:c1", 10)
    };
    assert!(matches!(
        post(conn, &one_posting),
        Err(StoreError::Ledger(_))
    ));

    let missing = tx("bad-4", "source:external", "wallet:ghost", 1_000);
    assert!(matches!(
        post(conn, &missing),
        Err(StoreError::NotFound { .. })
    ));

    assert_eq!(account_balance(conn, "wallet:c1").expect("balance"), 0);
    assert_eq!(entries_for_tx(conn, "bad-1").expect("entries").len(), 0);
    ledger_check(conn).expect("ledger check after rejected posts");
}

#[test]
fn credit_limit_blocks_overdraft_and_rolls_back_the_whole_post() {
    let (_dir, store) = setup();
    let conn = store.connection().expect("conn");
    post(conn, &tx("t1", "source:external", "wallet:c1", 5_000)).expect("fund");

    // Wallet has no credit: spending 5_001 must fail and leave it at 5_000.
    let over = tx("t2", "wallet:c1", "org:treasury", 5_001);
    assert!(matches!(post(conn, &over), Err(StoreError::Ledger(_))));
    assert_eq!(account_balance(conn, "wallet:c1").expect("balance"), 5_000);
    assert_eq!(account_balance(conn, "org:treasury").expect("balance"), 0);
    assert_eq!(entries_for_tx(conn, "t2").expect("entries").len(), 0);

    // A multi-posting transaction where the last posting fails also rolls back.
    let multi = NewTransaction {
        id: "t3".to_owned(),
        idempotency_key: "key-t3".to_owned(),
        postings: vec![
            NewPosting {
                account_id: "source:external".to_owned(),
                direction: Direction::Credit,
                amount_cents: 10_000,
            },
            NewPosting {
                account_id: "wallet:c1".to_owned(),
                direction: Direction::Debit,
                amount_cents: 10_000,
            },
            NewPosting {
                account_id: "org:treasury".to_owned(),
                direction: Direction::Credit,
                amount_cents: 10_000,
            },
            NewPosting {
                account_id: "sink:tax".to_owned(),
                direction: Direction::Debit,
                amount_cents: 10_000,
            },
        ],
        ..tx("t3", "source:external", "wallet:c1", 10_000)
    };
    let result = post(conn, &multi);
    assert!(matches!(result, Err(StoreError::Ledger(_))));
    assert_eq!(account_balance(conn, "wallet:c1").expect("balance"), 5_000);
    assert_eq!(account_balance(conn, "sink:tax").expect("balance"), 0);
    ledger_check(conn).expect("ledger check");
}

#[test]
fn duplicate_idempotency_keys_are_refused() {
    let (_dir, store) = setup();
    let conn = store.connection().expect("conn");
    let first = tx("t1", "source:external", "wallet:c1", 1_000);
    post(conn, &first).expect("first");
    let mut replay = tx("t1-copy", "source:external", "wallet:c1", 1_000);
    replay.idempotency_key = "key-t1".to_owned();
    assert!(matches!(post(conn, &replay), Err(StoreError::Ledger(_))));
    assert_eq!(account_balance(conn, "wallet:c1").expect("balance"), 1_000);
    ledger_check(conn).expect("ledger check");
}

#[test]
fn ledger_check_detects_tampering_with_cached_balances_and_entries() {
    let (dir, store) = setup();
    let conn = store.connection().expect("conn");
    post(conn, &tx("t1", "source:external", "wallet:c1", 10_000)).expect("fund");
    post(conn, &tx("t2", "wallet:c1", "org:treasury", 4_000)).expect("move");
    ledger_check(conn).expect("healthy");
    let path = dir.path().join("world.db");
    drop(store);

    // Edit a cached balance behind the store's back.
    let raw = rusqlite::Connection::open(&path).expect("raw");
    raw.execute(
        "UPDATE accounts SET balance_cents = 999_999 WHERE id = 'wallet:c1'",
        [],
    )
    .expect("tamper");
    let store = WorldStore::open(&path).expect("reopen");
    let error = ledger_check(store.connection().expect("conn")).expect_err("mismatch");
    assert!(matches!(error, StoreError::LedgerMismatch(_)));
    assert!(store.integrity_check().is_err());
    drop(store);

    // Restore the balance, then delete one side of a transaction.
    let raw = rusqlite::Connection::open(&path).expect("raw");
    raw.execute(
        "UPDATE accounts SET balance_cents = 6000 WHERE id = 'wallet:c1'",
        [],
    )
    .expect("fix balance");
    raw.execute(
        "DELETE FROM ledger_entries WHERE tx_id = 't2' AND direction = 'debit'",
        [],
    )
    .expect("drop debit");
    let store = WorldStore::open(&path).expect("reopen");
    let error = ledger_check(store.connection().expect("conn")).expect_err("mismatch");
    assert!(matches!(error, StoreError::LedgerMismatch(_)));
}

#[test]
fn ledger_entries_survive_reopen() {
    let (dir, store) = setup();
    {
        let conn = store.connection().expect("conn");
        post(conn, &tx("t1", "source:external", "wallet:c1", 75_000)).expect("fund");
        post(conn, &tx("t2", "wallet:c1", "org:treasury", 25_000)).expect("dues");
        post(
            conn,
            &NewTransaction {
                id: "t3".to_owned(),
                idempotency_key: "key-t3".to_owned(),
                kind: "tax".to_owned(),
                postings: vec![
                    NewPosting {
                        account_id: "org:treasury".to_owned(),
                        direction: Direction::Credit,
                        amount_cents: 2_500,
                    },
                    NewPosting {
                        account_id: "sink:tax".to_owned(),
                        direction: Direction::Debit,
                        amount_cents: 2_500,
                    },
                ],
                ..tx("t3", "org:treasury", "sink:tax", 2_500)
            },
        )
        .expect("tax");
    }
    drop(store);

    let path = dir.path().join("world.db");
    let reopened = WorldStore::open(&path).expect("reopen");
    let conn = reopened.connection().expect("conn");
    assert_eq!(account_balance(conn, "wallet:c1").expect("wallet"), 50_000);
    assert_eq!(
        account_balance(conn, "org:treasury").expect("treasury"),
        22_500
    );
    assert_eq!(entries_for_tx(conn, "t3").expect("entries").len(), 2);
    ledger_check(conn).expect("still balanced");
}
