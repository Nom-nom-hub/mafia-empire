//! Phase 9 territory claims: success, each refusal, adjacency bonus math,
//! district detail, save round-trip and a fixed-clock claim script hash.

use std::path::Path;

use me_app::ledger_ops::{TransferRequest, post_transfer};
use me_app::{
    ClaimDistrictRequest, CreateWorldRequest, DashboardState, DistrictDetailRequest, WorldSave,
    advance_world, claim_district, create_solo_world, get_district_detail, load_world,
    persist_world,
};
use me_content::catalogue::{ADJACENCY_OPPORTUNITY_BONUS_BPS, ADJACENCY_OPPORTUNITY_BONUS_CAP_BPS};
use me_core::time::{TICK_MS, TICKS_PER_DAY};
use me_core::{AccountId, hash_canonical};

const FIXED_TICK: u64 = 20_000 * TICKS_PER_DAY + 360;

fn request() -> CreateWorldRequest {
    CreateWorldRequest {
        player_name: "Alex".to_owned(),
        character_name: "Vito Moretti".to_owned(),
        background: "street_kid".to_owned(),
        portrait_id: "boss".to_owned(),
        attributes: [
            ("strength", 6),
            ("agility", 6),
            ("endurance", 5),
            ("intellect", 5),
            ("cunning", 5),
            ("charisma", 5),
            ("connections", 4),
            ("nerve", 5),
            ("streetwise", 4),
        ]
        .iter()
        .map(|(id, value)| me_app::AttributeValue {
            attribute: (*id).to_owned(),
            value: *value,
        })
        .collect(),
    }
}

fn new_world(dir: &Path) {
    me_app::set_engine_clock_ms(Some(FIXED_TICK * TICK_MS));
    let state = create_solo_world(dir, &request()).expect("create world");
    assert!(matches!(state, DashboardState::Ready { .. }));
}

fn save_of(dir: &Path) -> WorldSave {
    load_world(dir).expect("load").expect("world").save
}

fn balance(save: &WorldSave, account: &str) -> i64 {
    save.ledger
        .balance(&AccountId::from(account))
        .map(|money| money.cents())
        .unwrap_or(0)
}

fn dashboard_of(dir: &Path) -> me_app::DashboardState {
    me_app::get_dashboard(dir).expect("dashboard")
}

/// Fund the wallet from the mint through the ledger so multi-claim scripts can
/// pay several claim costs. This is a test setup transfer, not a game action.
fn fund_wallet(dir: &Path, cents: i64) {
    let mut loaded = load_world(dir).expect("load").expect("world");
    {
        let conn = loaded.store.connection().expect("conn");
        let tick = loaded.save.tick;
        post_transfer(
            &mut loaded.save.ledger,
            conn,
            &TransferRequest {
                tx_id: "test-fund",
                key: "test-fund",
                from: "source:mint",
                to: "wallet:char-1",
                cents,
                kind: "grant",
                memo: "test funding",
                tick,
                created_utc_ms: tick * TICK_MS,
                actor_id: &loaded.save.character.id,
            },
        )
        .expect("fund transfer");
    }
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist funding");
}

fn advance_ticks(dir: &Path, ticks: u64) {
    let mut loaded = load_world(dir).expect("load").expect("world");
    let target = loaded.save.tick + ticks;
    advance_world(&loaded.store, &mut loaded.save, target * TICK_MS).expect("advance");
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist advance");
    me_app::set_engine_clock_ms(Some(target * TICK_MS));
}

#[test]
fn claim_pays_through_ledger_moves_control_and_records_history() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    me_app::set_engine_clock_ms(Some(FIXED_TICK * TICK_MS));
    let before = save_of(dir.path());
    let tick = before.tick;
    let wallet_before = balance(&before, "wallet:char-1");
    let city_before = balance(&before, "city:vesper_bay");
    assert_eq!(wallet_before, 2_500_000);
    assert_eq!(
        before
            .districts
            .iter()
            .filter(|d| d.controller_type == "org")
            .count(),
        1
    );

    let result = claim_district(
        dir.path(),
        &ClaimDistrictRequest {
            district_id: "undercity".to_owned(),
        },
    )
    .expect("claim succeeds");

    assert_eq!(result.notice.action, "claim");
    assert_eq!(result.notice.district_id, "undercity");
    assert_eq!(result.notice.district_name, "The Undercity");
    assert_eq!(result.notice.cost_cents, 1_800_000);
    assert_eq!(result.notice.cost_display, "$18,000.00");
    assert_eq!(
        result.notice.ledger_tx_id,
        format!("district-claim-{tick}-undercity")
    );
    assert_eq!(result.notice.state_hash.len(), 64);
    assert!(result.notice.message.contains("$18,000.00"));

    let after = save_of(dir.path());
    assert_eq!(balance(&after, "wallet:char-1"), wallet_before - 1_800_000);
    assert_eq!(balance(&after, "city:vesper_bay"), city_before + 1_800_000);
    assert_eq!(after.ledger.total_balance_cents(), 0);
    assert_eq!(after.last_claim_tick, Some(tick));
    assert_eq!(after.payload_version, me_app::WORLD_PAYLOAD_VERSION);
    assert_eq!(after.district_history.len(), 1);
    let entry = &after.district_history[0];
    assert_eq!(entry.district_id, "undercity");
    assert_eq!(entry.at_tick, tick);
    assert_eq!(entry.from_controller_name, "Unclaimed");
    assert_eq!(entry.to_controller_name, "Vito Moretti Family");
    assert_eq!(entry.cost_cents, 1_800_000);
    assert!(
        after
            .activity
            .iter()
            .any(|a| a.title == "District claimed" && a.at_tick == tick),
        "claim recorded in the world tick log"
    );

    let saved = after
        .districts
        .iter()
        .find(|d| d.district_id == "undercity")
        .expect("undercity save");
    assert_eq!(saved.controller_type, "org");
    assert_eq!(saved.controller_name, "Vito Moretti Family");
    assert_eq!(saved.control_bps, 10_000);

    let state = dashboard_of(dir.path());
    let DashboardState::Ready { dashboard, load } = state else {
        panic!("ready dashboard");
    };
    assert_eq!(load.state_hash, result.notice.state_hash);
    assert_eq!(dashboard.territory.controlled_districts, 2);
    assert_eq!(dashboard.territory.share_bps, 1_250);
    assert_eq!(dashboard.territory.share_display, "12.5%");
    let claimed = dashboard
        .territory
        .districts
        .iter()
        .find(|d| d.id == "undercity")
        .expect("undercity view");
    assert!(claimed.controlled_by_player);
    assert_eq!(claimed.control_bps, 10_000);
    assert_eq!(claimed.controller_name, "Vito Moretti Family");
    assert!(!claimed.can_claim);
    assert_eq!(
        claimed.claim_block_reason.as_deref(),
        Some("Your crew already controls The Undercity.")
    );

    // Save round-trip: reload from disk and check the claim persisted.
    let reloaded = save_of(dir.path());
    assert_eq!(reloaded.last_claim_tick, Some(tick));
    assert_eq!(reloaded.district_history.len(), 1);
    assert_eq!(
        reloaded
            .districts
            .iter()
            .filter(|d| d.controller_type == "org")
            .count(),
        2
    );
    assert_eq!(
        hash_canonical(&reloaded).expect("hash").to_hex(),
        result.notice.state_hash
    );
}

#[test]
fn claim_refuses_without_cash_already_owned_unknown_and_twice_per_tick() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    me_app::set_engine_clock_ms(Some(FIXED_TICK * TICK_MS));

    // No cash: Harbor Row costs $45,000 and the fresh wallet has $25,000.
    let error = claim_district(
        dir.path(),
        &ClaimDistrictRequest {
            district_id: "harbor_row".to_owned(),
        },
    )
    .expect_err("no cash refusal")
    .to_string();
    assert!(
        error.contains("Harbor Row can not be claimed yet."),
        "{error}"
    );
    assert!(
        error.contains("Claim cost: $45,000.00 — you have $25,000.00"),
        "{error}"
    );
    let after_refusal = save_of(dir.path());
    assert_eq!(balance(&after_refusal, "wallet:char-1"), 2_500_000);
    assert!(after_refusal.district_history.is_empty());
    assert_eq!(after_refusal.last_claim_tick, None);

    // Already owned: the home district is under player control from creation.
    let error = claim_district(
        dir.path(),
        &ClaimDistrictRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect_err("already owned refusal")
    .to_string();
    assert!(
        error.contains("Your crew already controls Lantern Quarter."),
        "{error}"
    );
    assert_eq!(balance(&save_of(dir.path()), "wallet:char-1"), 2_500_000);

    // Unknown district.
    let error = claim_district(
        dir.path(),
        &ClaimDistrictRequest {
            district_id: "nowhere".to_owned(),
        },
    )
    .expect_err("unknown district refusal")
    .to_string();
    assert!(error.contains("Unknown district: nowhere."), "{error}");

    // Twice in the same tick: fund the wallet so cash is not the blocker.
    fund_wallet(dir.path(), 10_000_000);
    let first = claim_district(
        dir.path(),
        &ClaimDistrictRequest {
            district_id: "undercity".to_owned(),
        },
    )
    .expect("first claim");
    assert!(first.dashboard.territory.controlled_districts == 2);
    let wallet_after_first = balance(&save_of(dir.path()), "wallet:char-1");
    let error = claim_district(
        dir.path(),
        &ClaimDistrictRequest {
            district_id: "emerald_park".to_owned(),
        },
    )
    .expect_err("same tick refusal")
    .to_string();
    assert!(
        error.contains("You can only claim one district per tick. Wait for the next tick."),
        "{error}"
    );
    let blocked = save_of(dir.path());
    assert_eq!(balance(&blocked, "wallet:char-1"), wallet_after_first);
    assert_eq!(blocked.district_history.len(), 1);

    // The next tick unlocks a second claim.
    advance_ticks(dir.path(), 1);
    let second = claim_district(
        dir.path(),
        &ClaimDistrictRequest {
            district_id: "emerald_park".to_owned(),
        },
    )
    .expect("second claim after one tick");
    assert_eq!(second.dashboard.territory.controlled_districts, 3);
    let final_save = save_of(dir.path());
    assert_eq!(final_save.district_history.len(), 2);
    assert_eq!(final_save.last_claim_tick, Some(FIXED_TICK + 1));
}

#[test]
fn adjacency_bonus_is_modest_data_driven_and_changes_opportunity_and_income() {
    assert_eq!(ADJACENCY_OPPORTUNITY_BONUS_BPS, 250);
    assert_eq!(ADJACENCY_OPPORTUNITY_BONUS_CAP_BPS, 1_000);
    const {
        assert!(ADJACENCY_OPPORTUNITY_BONUS_BPS > 0 && ADJACENCY_OPPORTUNITY_BONUS_BPS <= 500);
        assert!(ADJACENCY_OPPORTUNITY_BONUS_CAP_BPS <= 2_000);
    }

    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    me_app::set_engine_clock_ms(Some(FIXED_TICK * TICK_MS));

    let state = dashboard_of(dir.path());
    let DashboardState::Ready { dashboard, .. } = state else {
        panic!("ready");
    };
    let find = |id: &str| {
        dashboard
            .territory
            .districts
            .iter()
            .find(|d| d.id == id)
            .unwrap_or_else(|| panic!("district {id}"))
            .clone()
    };
    // Lantern Quarter is the home district, so its borders get the bonus.
    let lantern_before = find("lantern_quarter");
    assert_eq!(lantern_before.base_opportunity_bps, 8_200);
    assert_eq!(lantern_before.adjacency_bonus_bps, 0);
    assert_eq!(lantern_before.opportunity_bps, 8_200);
    assert_eq!(
        lantern_before.adjacency_label,
        "Your crew controls no bordering district. No adjacency bonus."
    );
    let harbor_before = find("harbor_row");
    assert_eq!(harbor_before.base_opportunity_bps, 7_400);
    assert_eq!(harbor_before.adjacency_bonus_bps, 250);
    assert_eq!(harbor_before.opportunity_bps, 7_650);
    assert_eq!(
        harbor_before.adjacent_controlled_names,
        vec!["Lantern Quarter"]
    );
    assert_eq!(
        harbor_before.adjacency_label,
        "Your crew controls 1 bordering district (Lantern Quarter): +2.5% business opportunity."
    );
    let corner_before = save_of(dir.path())
        .businesses
        .iter()
        .find(|b| b.id == "biz-corner-bar")
        .expect("bar")
        .net_cents_per_day;
    assert_eq!(corner_before, 80_880);

    claim_district(
        dir.path(),
        &ClaimDistrictRequest {
            district_id: "undercity".to_owned(),
        },
    )
    .expect("claim undercity");

    let state = dashboard_of(dir.path());
    let DashboardState::Ready { dashboard, .. } = state else {
        panic!("ready");
    };
    let find = |id: &str| {
        dashboard
            .territory
            .districts
            .iter()
            .find(|d| d.id == id)
            .unwrap_or_else(|| panic!("district {id}"))
            .clone()
    };
    // Lantern Quarter now borders a crew-controlled district: +2.5%.
    let lantern_after = find("lantern_quarter");
    assert_eq!(lantern_after.adjacency_bonus_bps, 250);
    assert_eq!(lantern_after.opportunity_bps, 8_450);
    assert_eq!(
        lantern_after.adjacent_controlled_names,
        vec!["The Undercity"]
    );
    assert_eq!(
        lantern_after.adjacency_label,
        "Your crew controls 1 bordering district (The Undercity): +2.5% business opportunity."
    );
    // Harbor Row and Old Town Row each add the new neighbor to Lantern Quarter.
    let harbor_after = find("harbor_row");
    assert_eq!(harbor_after.adjacency_bonus_bps, 500);
    assert_eq!(harbor_after.opportunity_bps, 7_900);
    assert_eq!(
        harbor_after.adjacent_controlled_names,
        vec!["Lantern Quarter", "The Undercity"]
    );
    assert_eq!(
        harbor_after.adjacency_label,
        "Your crew controls 2 bordering districts (Lantern Quarter, The Undercity): +5% business opportunity."
    );
    let old_town_after = find("old_town_row");
    assert_eq!(old_town_after.adjacency_bonus_bps, 500);

    // Corner Bar in Lantern Quarter earns the live demand bonus: 82% -> 84.5%.
    let corner_after = save_of(dir.path())
        .businesses
        .iter()
        .find(|b| b.id == "biz-corner-bar")
        .expect("bar")
        .net_cents_per_day;
    assert_eq!(corner_after, 84_480);
    assert!(corner_after > corner_before);

    // The cap keeps stacked bonuses modest: any district is bounded by the cap.
    for district in &dashboard.territory.districts {
        assert!(
            district.adjacency_bonus_bps <= ADJACENCY_OPPORTUNITY_BONUS_CAP_BPS,
            "{} over cap",
            district.name
        );
    }
}

#[test]
fn district_detail_lists_businesses_properties_adjacency_and_history() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    me_app::set_engine_clock_ms(Some(FIXED_TICK * TICK_MS));
    claim_district(
        dir.path(),
        &ClaimDistrictRequest {
            district_id: "undercity".to_owned(),
        },
    )
    .expect("claim");

    let detail = get_district_detail(
        dir.path(),
        &DistrictDetailRequest {
            district_id: "undercity".to_owned(),
        },
    )
    .expect("detail");
    assert_eq!(detail.district.id, "undercity");
    assert_eq!(detail.district.name, "The Undercity");
    assert_eq!(detail.district.district_type_label, "Undercity");
    assert_eq!(detail.district.adjacency_bonus_bps, 250);
    assert_eq!(
        detail.district.adjacency_label,
        "Your crew controls 1 bordering district (Lantern Quarter): +2.5% business opportunity."
    );
    assert!(!detail.businesses.is_empty());
    assert!(!detail.properties.is_empty());
    assert!(
        detail
            .businesses
            .iter()
            .any(|b| b.name == "Undercity Chem Lab")
    );
    assert!(
        detail
            .properties
            .iter()
            .any(|p| p.name == "Harbor Row Warehouse")
    );
    assert_eq!(detail.history.len(), 1);
    assert_eq!(detail.history[0].from_controller, "Unclaimed");
    assert_eq!(detail.history[0].to_controller, "Vito Moretti Family");
    assert_eq!(detail.history[0].cost_display, "$18,000.00");
    assert_eq!(detail.history_summary, "1 control change recorded.");

    // The home district lists the starter bar as owned in that district.
    let home = get_district_detail(
        dir.path(),
        &DistrictDetailRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect("home detail");
    let bar = home
        .businesses
        .iter()
        .find(|b| b.name == "Corner Bar")
        .expect("corner bar listing");
    assert!(bar.owned_here);
    assert_eq!(home.history_summary, "No control changes recorded yet.");
    assert!(home.history.is_empty());
    assert_eq!(
        home.district.adjacency_label,
        "Your crew controls 1 bordering district (The Undercity): +2.5% business opportunity."
    );
}

fn claim_script_hash(dir: &Path) -> String {
    new_world(dir);
    fund_wallet(dir, 10_000_000);
    claim_district(
        dir,
        &ClaimDistrictRequest {
            district_id: "undercity".to_owned(),
        },
    )
    .expect("claim 1");
    advance_ticks(dir, 1);
    claim_district(
        dir,
        &ClaimDistrictRequest {
            district_id: "emerald_park".to_owned(),
        },
    )
    .expect("claim 2");
    advance_ticks(dir, 1);
    claim_district(
        dir,
        &ClaimDistrictRequest {
            district_id: "maple_heights".to_owned(),
        },
    )
    .expect("claim 3");
    let save = save_of(dir);
    assert_eq!(save.district_history.len(), 3);
    assert_eq!(
        save.districts
            .iter()
            .filter(|d| d.controller_type == "org")
            .count(),
        4
    );
    hash_canonical(&save).expect("hash").to_hex()
}

#[test]
fn scripted_claim_sequence_under_fixed_clock_has_stable_hash() {
    let first = tempfile::tempdir().expect("temp dir");
    let second = tempfile::tempdir().expect("temp dir");
    let hash_a = claim_script_hash(first.path());
    let hash_b = claim_script_hash(second.path());
    assert_eq!(hash_a, hash_b, "same claim script under the same clock");
    assert_eq!(hash_a.len(), 64);
    // v11 adds district heat, investigations, the police log, notoriety and
    // jail/legal timers to the saved payload, so the canonical save hash moved
    // with the save shape. The seed 7 me-sim replay hash is separate and
    // unchanged.
    assert_eq!(
        hash_a,
        "7f3d8b7bdc12d4e7ca4227dfb69b4b48927bd67cc3ed9dde21f3ef6aa9487b84"
    );
}
