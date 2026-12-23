use me_store::repo::assets::{
    DistrictRow, NewBusiness, NewItem, NewListing, NewProperty, NewVehicle, get_district,
    insert_business, insert_item, insert_listing, insert_property, insert_vehicle,
    list_active_listings, list_businesses, list_items, list_properties, list_vehicles,
    mark_listing_sold, set_business_tier, upsert_district,
};
use me_store::repo::ledger::{
    Direction, NewPosting, NewTransaction, account_balance, open_account, post,
};
use me_store::repo::orgs::{
    NewOrganization, NewTreaty, add_member, break_treaty, get_diplomacy, get_organization,
    get_treaty, get_war, insert_organization, insert_treaty, insert_war, list_members, list_ranks,
    set_diplomacy, set_member_rank, set_rank, update_war,
};
use me_store::repo::players::{
    NewCharacter, NewPlayer, RecordRow, get_character, get_player, get_record, insert_character,
    insert_player, list_achievements, list_attributes, list_skills, set_achievement, set_attribute,
    set_player_reputation, set_skill, upsert_record,
};
use me_store::repo::sim::{
    NewChatMessage, NewNotification, NewSnapshot, NewWorldEvent, current_snapshot,
    insert_chat_message, insert_notification, insert_snapshot, insert_world_event,
    list_active_world_events, list_chat_messages, list_notifications, mark_notification_read,
};
use me_store::{SCHEMA_VERSION, StoreError, WorldStore};
use tempfile::tempdir;

fn seed_players_and_characters(store: &WorldStore) {
    let conn = store.connection().expect("conn");
    for (player_id, name) in [("p1", "Vex"), ("p2", "Mara"), ("p3", "Dante")] {
        insert_player(
            conn,
            &NewPlayer {
                player_id: player_id.to_owned(),
                public_key: player_id.as_bytes().to_vec(),
                display_name: name.to_owned(),
                role: if player_id == "p1" { "host" } else { "player" }.to_owned(),
                joined_utc_ms: 1_797_984_000_000,
            },
        )
        .expect("player");
    }
    for (id, player_id, name) in [
        ("c1", "p1", "Vex"),
        ("c2", "p2", "Mara"),
        ("c3", "p3", "Dante"),
    ] {
        insert_character(
            conn,
            &NewCharacter {
                id: id.to_owned(),
                player_id: player_id.to_owned(),
                name: name.to_owned(),
                background: "street".to_owned(),
                rank_id: "associate".to_owned(),
                cash_account: Some(format!("wallet:{id}")),
                city_id: Some("vesper_bay".to_owned()),
                created_tick: 0,
            },
        )
        .expect("character");
    }
}

#[test]
fn players_characters_progression_and_achievements_round_trip() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("world.db");
    {
        let store = WorldStore::open(&path).expect("open");
        seed_players_and_characters(&store);
        let conn = store.connection().expect("conn");

        let player = get_player(conn, "p1").expect("player");
        assert_eq!(player.display_name, "Vex");
        assert_eq!(player.role, "host");
        assert!(!player.banned);
        set_player_reputation(conn, "p2", -30).expect("reputation");
        assert_eq!(get_player(conn, "p2").expect("p2").reputation, -30);

        set_attribute(conn, "c1", "streetwise", 42).expect("attr");
        set_attribute(conn, "c1", "streetwise", 45).expect("attr update");
        set_attribute(conn, "c1", "nerve", 31).expect("attr");
        assert_eq!(
            list_attributes(conn, "c1").expect("attrs"),
            vec![("nerve".to_owned(), 31), ("streetwise".to_owned(), 45)]
        );

        set_skill(conn, "c1", "lockpicking", 2).expect("skill");
        set_skill(conn, "c1", "lockpicking", 3).expect("skill update");
        assert_eq!(
            list_skills(conn, "c1").expect("skills"),
            vec![("lockpicking".to_owned(), 3)]
        );

        let record = RecordRow {
            crimes_done: 12,
            crimes_failed: 3,
            money_earned: 250_000,
            money_lost: 40_000,
            wars_won: 1,
            wars_lost: 0,
            arrests: 1,
            elections_won: 0,
        };
        upsert_record(conn, "c1", &record).expect("record");
        assert_eq!(get_record(conn, "c1").expect("record"), record);

        set_achievement(conn, "c1", "first_crime", 1, Some(120), true).expect("ach");
        set_achievement(conn, "c1", "ten_crimes", 12, Some(900), false).expect("ach");
        let achievements = list_achievements(conn, "c1").expect("achievements");
        assert_eq!(achievements.len(), 2);
        assert_eq!(achievements[0].achievement_id, "first_crime");
        assert!(achievements[0].claimed);
        assert_eq!(achievements[1].progress, 12);
        assert_eq!(achievements[1].unlocked_tick, Some(900));
        assert!(!achievements[1].claimed);
        drop(store);

        // Constraints still guard bad data.
        let conn = rusqlite::Connection::open(&path).expect("raw");
        assert!(set_attribute(&conn, "c1", "chaos", 150).is_err());
        assert!(
            insert_character(
                &conn,
                &NewCharacter {
                    id: "c1".to_owned(),
                    player_id: "p2".to_owned(),
                    name: "Duplicate".to_owned(),
                    background: "street".to_owned(),
                    rank_id: "associate".to_owned(),
                    cash_account: None,
                    city_id: None,
                    created_tick: 0,
                }
            )
            .is_err()
        );
    }

    let store = WorldStore::open(&path).expect("reopen");
    let conn = store.connection().expect("conn");
    let character = get_character(conn, "c1").expect("character");
    assert_eq!(character.player_id, "p1");
    assert_eq!(character.cash_account.as_deref(), Some("wallet:c1"));
    assert_eq!(get_record(conn, "c1").expect("record").crimes_done, 12);
    assert_eq!(list_attributes(conn, "c1").expect("attrs")[1].1, 45);
    assert_eq!(list_achievements(conn, "c1").expect("ach").len(), 2);
    assert!(matches!(
        get_character(conn, "ghost"),
        Err(StoreError::NotFound { .. })
    ));
    store.integrity_check().expect("integrity");
}

#[test]
fn businesses_properties_districts_items_vehicles_and_market_persist() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("world.db");
    {
        let store = WorldStore::open(&path).expect("open");
        seed_players_and_characters(&store);
        let conn = store.connection().expect("conn");

        insert_business(
            conn,
            &NewBusiness {
                id: "b1".to_owned(),
                business_def_id: "corner_bar".to_owned(),
                owner_type: "character".to_owned(),
                owner_id: "c1".to_owned(),
                city_id: "vesper_bay".to_owned(),
                district_id: "lantern_quarter".to_owned(),
                name: "The Rusty Anchor".to_owned(),
                purchase_cents: 300_000,
                created_tick: 200,
            },
        )
        .expect("business");
        insert_business(
            conn,
            &NewBusiness {
                id: "b2".to_owned(),
                business_def_id: "dock_warehouse".to_owned(),
                owner_type: "character".to_owned(),
                owner_id: "c2".to_owned(),
                city_id: "vesper_bay".to_owned(),
                district_id: "harbor_row".to_owned(),
                name: "Pier 9 Storage".to_owned(),
                purchase_cents: 600_000,
                created_tick: 300,
            },
        )
        .expect("business");
        set_business_tier(conn, "b1", 2).expect("tier");
        let mine = list_businesses(conn, "character", "c1").expect("businesses");
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].tier, 2);
        assert_eq!(mine[0].status, "operating");
        assert_eq!(mine[0].purchase_cents, 300_000);

        insert_property(
            conn,
            &NewProperty {
                id: "pr1".to_owned(),
                property_def_id: "safehouse".to_owned(),
                owner_type: "character".to_owned(),
                owner_id: "c1".to_owned(),
                city_id: "vesper_bay".to_owned(),
                district_id: "harbor_row".to_owned(),
                name: "Harbor Safehouse".to_owned(),
                purchase_cents: 250_000,
                created_tick: 250,
            },
        )
        .expect("property");
        let properties = list_properties(conn, "character", "c1").expect("properties");
        assert_eq!(properties.len(), 1);
        assert_eq!(properties[0].status, "owned");

        let district = DistrictRow {
            district_id: "harbor_row".to_owned(),
            city_id: "vesper_bay".to_owned(),
            owner_org_id: None,
            controller_type: "none".to_owned(),
            control_bps: 2_500,
            unrest_bps: 400,
            security_bps: 3_000,
            tax_bps: 0,
            last_updated_tick: 900,
        };
        upsert_district(conn, &district).expect("district");
        let mut updated = district.clone();
        updated.control_bps = 6_000;
        updated.last_updated_tick = 1_500;
        upsert_district(conn, &updated).expect("district update");
        assert_eq!(
            get_district(conn, "harbor_row")
                .expect("district")
                .control_bps,
            6_000
        );
        // Out-of-range control is rejected by the CHECK.
        let mut bad = district.clone();
        bad.district_id = "bad_district".to_owned();
        bad.control_bps = 20_000;
        assert!(upsert_district(conn, &bad).is_err());

        insert_item(
            conn,
            &NewItem {
                instance_id: "item-1".to_owned(),
                item_def_id: "crowbar".to_owned(),
                owner_type: "character".to_owned(),
                owner_id: "c1".to_owned(),
                quantity: 1,
                equipped_slot: Some("tool".to_owned()),
            },
        )
        .expect("item");
        insert_item(
            conn,
            &NewItem {
                instance_id: "item-2".to_owned(),
                item_def_id: "lockpick_set".to_owned(),
                owner_type: "character".to_owned(),
                owner_id: "c1".to_owned(),
                quantity: 3,
                equipped_slot: None,
            },
        )
        .expect("item");
        assert_eq!(list_items(conn, "character", "c1").expect("items").len(), 2);
        assert!(
            list_items(conn, "character", "c2")
                .expect("items")
                .is_empty()
        );

        insert_vehicle(
            conn,
            &NewVehicle {
                instance_id: "veh-1".to_owned(),
                vehicle_def_id: "panel_van".to_owned(),
                owner_type: "character".to_owned(),
                owner_id: "c1".to_owned(),
            },
        )
        .expect("vehicle");
        assert_eq!(
            list_vehicles(conn, "character", "c1").expect("vehicles"),
            vec![("veh-1".to_owned(), "panel_van".to_owned())]
        );

        for (id, price) in [("l1", 4_000), ("l2", 3_500), ("l3", 5_000)] {
            insert_listing(
                conn,
                &NewListing {
                    id: id.to_owned(),
                    seller_type: "character".to_owned(),
                    seller_id: "c2".to_owned(),
                    asset_type: "item".to_owned(),
                    asset_instance_id: None,
                    asset_def_id: "crowbar".to_owned(),
                    quantity: 1,
                    price_cents: price,
                    created_tick: 100,
                    expires_tick: 10_000,
                },
            )
            .expect("listing");
        }
        let active = list_active_listings(conn, "item", "crowbar").expect("listings");
        assert_eq!(
            active,
            vec![
                ("l2".to_owned(), 3_500),
                ("l1".to_owned(), 4_000),
                ("l3".to_owned(), 5_000)
            ]
        );
        mark_listing_sold(conn, "l2", "c1", 500).expect("sell");
        let active = list_active_listings(conn, "item", "crowbar").expect("listings");
        assert_eq!(active.len(), 2);
        assert!(matches!(
            mark_listing_sold(conn, "l2", "c3", 600),
            Err(StoreError::NotFound { .. })
        ));
    }

    let store = WorldStore::open(&path).expect("reopen");
    let conn = store.connection().expect("conn");
    assert_eq!(
        list_businesses(conn, "character", "c1").expect("b").len(),
        1
    );
    assert_eq!(
        list_properties(conn, "character", "c1").expect("p").len(),
        1
    );
    assert_eq!(
        get_district(conn, "harbor_row").expect("d").control_bps,
        6_000
    );
    assert_eq!(
        list_active_listings(conn, "item", "crowbar")
            .expect("l")
            .len(),
        2
    );
    store.integrity_check().expect("integrity");
}

#[test]
fn organizations_ranks_members_wars_treaties_and_diplomacy() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("world.db");
    {
        let store = WorldStore::open(&path).expect("open");
        seed_players_and_characters(&store);
        let conn = store.connection().expect("conn");

        // Treasury postings through the ledger.
        open_account(conn, "org:anchors", "treasury", Some("org"), Some("o1"), 0).expect("acc");
        open_account(conn, "org:vipers", "treasury", Some("org"), Some("o2"), 0).expect("acc");
        open_account(
            conn,
            "wallet:c1",
            "wallet",
            Some("character"),
            Some("c1"),
            0,
        )
        .expect("acc");
        open_account(conn, "source:dues", "source", None, None, 1_000_000).expect("acc");
        post(
            conn,
            &NewTransaction {
                id: "tx-dues".to_owned(),
                tick: 10,
                created_utc_ms: 1,
                kind: "dues".to_owned(),
                actor_type: None,
                actor_id: None,
                ref_type: None,
                ref_id: None,
                idempotency_key: "dues-1".to_owned(),
                memo: None,
                postings: vec![
                    NewPosting {
                        account_id: "source:dues".to_owned(),
                        direction: Direction::Credit,
                        amount_cents: 50_000,
                    },
                    NewPosting {
                        account_id: "org:anchors".to_owned(),
                        direction: Direction::Debit,
                        amount_cents: 50_000,
                    },
                ],
            },
        )
        .expect("dues");

        for (id, name, tag, account) in [
            ("o1", "Harbor Anchors", "ANC", "org:anchors"),
            ("o2", "Vesper Vipers", "VIP", "org:vipers"),
        ] {
            insert_organization(
                conn,
                &NewOrganization {
                    id: id.to_owned(),
                    name: name.to_owned(),
                    tag: tag.to_owned(),
                    kind: "player".to_owned(),
                    treasury_account: account.to_owned(),
                    recruiting: "invite".to_owned(),
                    created_tick: 1,
                },
            )
            .expect("org");
        }
        assert_eq!(
            get_organization(conn, "o1").expect("org").treasury_account,
            "org:anchors"
        );
        assert_eq!(
            account_balance(conn, "org:anchors").expect("treasury"),
            50_000
        );

        set_rank(conn, "o1", 0, "Runner", r#"["invite"]"#, 0, false).expect("rank");
        set_rank(
            conn,
            "o1",
            9,
            "Leader",
            r#"["invite","kick","treasury_withdraw","declare_war"]"#,
            1_000_000,
            true,
        )
        .expect("rank");
        let ranks = list_ranks(conn, "o1").expect("ranks");
        assert_eq!(ranks.len(), 2);
        assert!(ranks[1].is_leader);
        assert_eq!(ranks[1].spend_limit_cents, 1_000_000);

        add_member(conn, "o1", "c1", 9, 10).expect("member");
        add_member(conn, "o1", "c2", 0, 20).expect("member");
        add_member(conn, "o2", "c3", 0, 30).expect("member");
        set_member_rank(conn, "o1", "c2", 1).expect("promote");
        let members = list_members(conn, "o1").expect("members");
        assert_eq!(members.len(), 2);
        assert_eq!(members[0].character_id, "c1");
        assert_eq!(members[0].rank_index, 9);
        assert_eq!(members[1].character_id, "c2");
        assert_eq!(members[1].rank_index, 1);
        assert!(matches!(
            set_member_rank(conn, "o1", "c3", 0),
            Err(StoreError::NotFound { .. })
        ));
        // The membership table only accepts real characters.
        assert!(add_member(conn, "o1", "ghost", 0, 40).is_err());

        set_diplomacy(conn, "d1", "o1", "o2", "rival", 50).expect("diplomacy");
        assert_eq!(
            get_diplomacy(conn, "o1", "o2").expect("diplomacy"),
            Some("rival".to_owned())
        );
        set_diplomacy(conn, "d1", "o1", "o2", "at_war", 60).expect("diplomacy update");
        assert_eq!(
            get_diplomacy(conn, "o1", "o2").expect("diplomacy"),
            Some("at_war".to_owned())
        );
        // org_a must sort before org_b.
        assert!(set_diplomacy(conn, "d2", "o2", "o1", "neutral", 61).is_err());

        insert_war(
            conn,
            "w1",
            "o1",
            "o2",
            "territory",
            100,
            r#"{"type":"score_lead","lead":500}"#,
        )
        .expect("war");
        update_war(conn, "w1", 300, 150, "active", None, None).expect("battle 1");
        update_war(conn, "w1", 700, 200, "ended", Some(900), Some("attacker")).expect("end");
        let war = get_war(conn, "w1").expect("war");
        assert_eq!(war.status, "ended");
        assert_eq!(war.attacker_score, 700);
        assert_eq!(war.defender_score, 200);
        assert_eq!(war.outcome.as_deref(), Some("attacker"));
        // A war against yourself is rejected by the CHECK.
        assert!(insert_war(conn, "w-self", "o1", "o1", "spite", 1, "{}").is_err());

        insert_treaty(
            conn,
            &NewTreaty {
                id: "tr1".to_owned(),
                war_id: Some("w1".to_owned()),
                org_a_id: "o1".to_owned(),
                org_b_id: "o2".to_owned(),
                kind: "ceasefire".to_owned(),
                terms_json: "{}".to_owned(),
                signed_tick: 950,
            },
        )
        .expect("treaty");
        break_treaty(conn, "tr1", "o2", 1_100).expect("break");
        let treaty = get_treaty(conn, "tr1").expect("treaty");
        assert_eq!(treaty.kind, "ceasefire");
        assert_eq!(treaty.broken_tick, Some(1_100));
    }

    let store = WorldStore::open(&path).expect("reopen");
    let conn = store.connection().expect("conn");
    assert_eq!(list_members(conn, "o1").expect("members").len(), 2);
    assert_eq!(get_war(conn, "w1").expect("war").attacker_score, 700);
    assert_eq!(
        get_treaty(conn, "tr1").expect("treaty").broken_tick,
        Some(1_100)
    );
    assert_eq!(
        account_balance(conn, "org:anchors").expect("treasury"),
        50_000
    );
    store.integrity_check().expect("integrity");
}

#[test]
fn notifications_messages_world_events_and_snapshots() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("world.db");
    {
        let store = WorldStore::open(&path).expect("open");
        seed_players_and_characters(&store);
        let conn = store.connection().expect("conn");

        for (id, title, priority) in [("n1", "Dock raid", 5), ("n2", "Rent paid", 1)] {
            insert_notification(
                conn,
                &NewNotification {
                    id: id.to_owned(),
                    player_id: "p1".to_owned(),
                    kind: "police".to_owned(),
                    title: title.to_owned(),
                    body_json: Some("{}".to_owned()),
                    created_tick: 100,
                    priority,
                },
            )
            .expect("notification");
        }
        let all = list_notifications(conn, "p1", false).expect("notifications");
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id, "n1");
        assert!(
            list_notifications(conn, "p2", false)
                .expect("none")
                .is_empty()
        );
        mark_notification_read(conn, "n1", 1_797_984_100_000).expect("read");
        let unread = list_notifications(conn, "p1", true).expect("unread");
        assert_eq!(unread.len(), 1);
        assert_eq!(unread[0].id, "n2");
        assert!(matches!(
            mark_notification_read(conn, "missing", 1),
            Err(StoreError::NotFound { .. })
        ));

        for (id, body, created) in [
            ("m1", "first", 10),
            ("m2", "second", 20),
            ("m3", "third", 30),
        ] {
            insert_chat_message(
                conn,
                &NewChatMessage {
                    id: id.to_owned(),
                    channel: "world".to_owned(),
                    channel_id: "global".to_owned(),
                    sender_player_id: "p1".to_owned(),
                    sender_name: "Vex".to_owned(),
                    body: body.to_owned(),
                    created_utc_ms: created,
                    tick: created,
                },
            )
            .expect("message");
        }
        let recent = list_chat_messages(conn, "world", "global", 2).expect("messages");
        assert_eq!(
            recent.iter().map(|m| m.body.as_str()).collect::<Vec<_>>(),
            vec!["second", "third"]
        );
        assert!(
            list_chat_messages(conn, "org", "o1", 10)
                .expect("none")
                .is_empty()
        );

        let event_id = insert_world_event(
            conn,
            &NewWorldEvent {
                event_def_id: "dockers_strike".to_owned(),
                scope: "city".to_owned(),
                scope_id: Some("vesper_bay".to_owned()),
                started_tick: 500,
                ends_tick: Some(2_000),
                effects_json: r#"{"cash_delta_bps":-500}"#.to_owned(),
                source: "sim".to_owned(),
            },
        )
        .expect("event");
        assert!(event_id > 0);
        assert_eq!(list_active_world_events(conn).expect("events").len(), 1);

        let snapshot = NewSnapshot {
            id: "snap-1".to_owned(),
            epoch: 0,
            seq: 1,
            state_hash: vec![1; 32],
            snapshot_hash: vec![2; 32],
            created_utc_ms: 1_797_984_200_000,
            created_tick: 500,
            kind: "checkpoint".to_owned(),
            payload: b"canonical-state".to_vec(),
            rules_version: 1,
            content_version: "0.1.0".to_owned(),
            content_hash: "d".repeat(64),
            schema_version: i64::from(SCHEMA_VERSION),
        };
        insert_snapshot(conn, &snapshot).expect("snapshot");
        let current = current_snapshot(conn).expect("current").expect("some");
        assert_eq!(current.id, "snap-1");
        assert_eq!(current.payload, b"canonical-state");
        assert!(current.is_current);

        // A second snapshot becomes the only current one.
        let mut second = snapshot.clone();
        second.id = "snap-2".to_owned();
        second.seq = 2;
        second.payload = b"newer-state".to_vec();
        insert_snapshot(conn, &second).expect("snapshot 2");
        let current = current_snapshot(conn).expect("current").expect("some");
        assert_eq!(current.id, "snap-2");
        let current_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM snapshots WHERE is_current = 1",
                [],
                |r| r.get(0),
            )
            .expect("count");
        assert_eq!(current_count, 1);
    }

    let store = WorldStore::open(&path).expect("reopen");
    let conn = store.connection().expect("conn");
    assert_eq!(list_notifications(conn, "p1", false).expect("n").len(), 2);
    assert_eq!(
        list_chat_messages(conn, "world", "global", 10)
            .expect("m")
            .len(),
        3
    );
    assert_eq!(list_active_world_events(conn).expect("e").len(), 1);
    assert_eq!(
        current_snapshot(conn).expect("current").expect("some").id,
        "snap-2"
    );
    store.integrity_check().expect("integrity");
}
