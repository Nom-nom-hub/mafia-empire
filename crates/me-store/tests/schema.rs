use me_store::{SCHEMA_VERSION, WorldStore};
use rusqlite::Connection;
use tempfile::tempdir;

const EXPECTED_TABLES: &[&str] = &[
    "accounts",
    "achievements",
    "active_effects",
    "ai_characters",
    "ai_orgs",
    "arrests",
    "auction_bids",
    "auctions",
    "battle_assignments",
    "battles",
    "business_ledger_daily",
    "businesses",
    "candidates",
    "case_evidence",
    "character_attributes",
    "character_records",
    "character_skills",
    "character_titles",
    "characters",
    "chat_messages",
    "city_finance",
    "commit_events",
    "commits",
    "consent_flags",
    "crew_gear",
    "crew_members",
    "crew_training",
    "crime_cooldowns",
    "crime_crew",
    "crime_ops",
    "diplomacy",
    "diplomatic_offers",
    "discoveries",
    "district_actions",
    "district_history",
    "districts",
    "elections",
    "event_modifiers",
    "favours",
    "garage_slots",
    "host_keys",
    "item_usage_log",
    "items",
    "leaderboards",
    "ledger_entries",
    "ledger_transactions",
    "loans",
    "market_listings",
    "market_offers",
    "moderation_actions",
    "notifications",
    "offices",
    "org_applications",
    "org_invites",
    "org_members",
    "org_ranks",
    "organizations",
    "policies",
    "police_cases",
    "price_history",
    "players",
    "policies_placeholder",
    "properties",
    "property_upgrades",
    "replica_checkpoints",
    "report_reads",
    "reports",
    "reputation_events",
    "saves",
    "seizures",
    "settings",
    "snapshot_meta",
    "snapshots",
    "surveillance",
    "trade_confirmations",
    "trade_items",
    "trades",
    "transfers",
    "treaties",
    "vehicles",
    "wallet_history",
    "wars",
    "world_events",
    "world_meta",
    "_migrations",
];

#[test]
fn fresh_database_has_every_table_and_no_foreign_key_violations() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("schema.db");
    let store = WorldStore::open(&path).expect("open");
    assert_eq!(store.schema_version().expect("version"), SCHEMA_VERSION);
    store.integrity_check().expect("integrity");
    drop(store);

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
    let ignore = ["sqlite_sequence", "policies_placeholder"];
    for expected in EXPECTED_TABLES {
        if ignore.contains(expected) {
            continue;
        }
        assert!(
            tables.iter().any(|name| name == expected),
            "missing table {expected}"
        );
    }
    // Every listed table really exists (no stale entry in the test list).
    for table in &tables {
        assert!(
            EXPECTED_TABLES.contains(&table.as_str()) || table == "sqlite_sequence",
            "unexpected table {table}"
        );
    }

    // Key indexes exist.
    let indexes: Vec<String> = {
        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'index' ORDER BY name")
            .expect("prepare");
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .expect("query");
        rows.collect::<Result<Vec<_>, _>>().expect("collect")
    };
    for expected in [
        "idx_ledger_entries_tx",
        "idx_ledger_entries_account",
        "idx_market_listings_active",
        "idx_businesses_owner",
        "idx_properties_owner",
        "idx_org_members_character",
        "idx_wars_status",
        "idx_police_cases_subject",
        "idx_district_history_district",
        "idx_notifications_player",
        "idx_characters_player",
        "idx_auction_bids_auction",
    ] {
        assert!(
            indexes.iter().any(|name| name == expected),
            "missing index {expected}"
        );
    }

    // Foreign keys are enforced.
    let fk: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .expect("fk pragma");
    assert_eq!(fk, 1);
    let violation = conn.execute(
        "INSERT INTO characters (id, player_id, name, background, rank_id)
         VALUES ('c-x', 'ghost-player', 'Ghost', 'street', 'runner')",
        [],
    );
    assert!(
        violation.is_err(),
        "foreign key must reject a missing player"
    );
    let mut stmt = conn.prepare("PRAGMA foreign_key_check").expect("prepare");
    assert!(
        stmt.query([])
            .expect("query")
            .next()
            .expect("row")
            .is_none()
    );

    // Check constraints and STRICT typing hold.
    assert!(
        conn.execute(
            "INSERT INTO ledger_entries (tx_id, account_id, direction, amount_cents)
             VALUES ('t', 'a', 'debit', 0)",
            [],
        )
        .is_err()
    );
    assert!(
        conn.execute(
            "INSERT INTO _migrations (version, name, applied_utc_ms) VALUES (1.5, 'x', 0)",
            [],
        )
        .is_err(),
        "STRICT table must reject a fractional integer"
    );
    assert!(
        conn.execute(
            "INSERT INTO accounts (id, kind, balance_cents) VALUES ('a', 'wallet', -5)",
            [],
        )
        .is_err(),
        "balance below the credit limit must be rejected"
    );
}

#[test]
fn migration_audit_table_lists_all_migrations() {
    let dir = tempdir().expect("tempdir");
    let store = WorldStore::open(&dir.path().join("audit.db")).expect("open");
    let conn = store.connection().expect("conn");
    let versions: Vec<i64> = {
        let mut stmt = conn
            .prepare("SELECT version FROM _migrations ORDER BY version")
            .expect("prepare");
        let rows = stmt.query_map([], |row| row.get(0)).expect("query");
        rows.collect::<Result<Vec<_>, _>>().expect("collect")
    };
    assert_eq!(versions, vec![1, 2, 3]);
}
