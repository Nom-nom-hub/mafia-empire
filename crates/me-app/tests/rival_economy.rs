//! Phase 11 rival economy, raids, guards and the 60-day passive world balance.

use std::collections::BTreeMap;
use std::path::Path;

use me_app::ledger_ops::{TransferRequest, post_transfer};
use me_app::{
    AttackDistrictRequest, CollectIncomeRequest, CreateWorldRequest, DashboardState, DashboardView,
    DeclareWarRequest, DistrictDetailRequest, GuardDistrictRequest, HireGuardRequest,
    OfferTruceRequest, PressRivalRequest, WorldSave, advance_world, attack_district,
    collect_income, create_solo_world, declare_war, get_dashboard, get_district_detail,
    guard_district, hire_guard, load_world, offer_truce, persist_world, press_rival, world_path,
};
use me_content::catalogue::{
    GUARD_MAX_PER_DISTRICT, GUARD_WAGE_CENTS_PER_DAY, RIVAL_GUARD_DEFENSE_WEIGHT,
};
use me_core::AccountId;
use me_core::time::{TICK_MS, TICKS_PER_DAY};

/// Five ticks before midnight so one short advance crosses one day boundary
/// at tick 20,001 * TICKS_PER_DAY.
const FIXED_TICK: u64 = 20_000 * TICKS_PER_DAY + TICKS_PER_DAY - 5;
const NEXT_DAY_TICK: u64 = 20_001 * TICKS_PER_DAY;
const SEED: u64 = 7;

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

fn pin_seed(dir: &Path, seed: u64) {
    let mut loaded = load_world(dir).expect("load").expect("world");
    loaded.save.seed = seed;
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist seed");
}

fn new_seeded_world(dir: &Path) {
    new_world(dir);
    pin_seed(dir, SEED);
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

fn dashboard_of(dir: &Path) -> DashboardView {
    let DashboardState::Ready { dashboard, .. } = get_dashboard(dir).expect("dashboard") else {
        panic!("ready dashboard");
    };
    *dashboard
}

fn advance_ticks(dir: &Path, ticks: u64) {
    let mut loaded = load_world(dir).expect("load").expect("world");
    let target = loaded.save.tick + ticks;
    while loaded.save.tick < target {
        let next = (loaded.save.tick + 400).min(target);
        advance_world(&loaded.store, &mut loaded.save, next * TICK_MS).expect("advance");
    }
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist advance");
    me_app::set_engine_clock_ms(Some(target * TICK_MS));
}

fn copy_world(from: &Path, to: &Path) {
    std::fs::create_dir_all(to.join("worlds")).expect("worlds dir");
    std::fs::copy(world_path(from), world_path(to)).expect("copy world file");
}

fn transfer(dir: &Path, from: &str, to: &str, cents: i64, tx: &str) {
    let mut loaded = load_world(dir).expect("load").expect("world");
    {
        let conn = loaded.store.connection().expect("conn");
        let tick = loaded.save.tick;
        post_transfer(
            &mut loaded.save.ledger,
            conn,
            &TransferRequest {
                tx_id: tx,
                key: tx,
                from,
                to,
                cents,
                kind: "grant",
                memo: "test transfer",
                tick,
                created_utc_ms: tick * TICK_MS,
                actor_id: &loaded.save.character.id,
            },
        )
        .expect("transfer");
    }
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist transfer");
}

fn drain_rivals(dir: &Path) {
    let save = save_of(dir);
    let accounts: Vec<(String, i64)> = save
        .ai_organizations
        .iter()
        .map(|ai| {
            let account = format!("org:{}", ai.id);
            (account.clone(), balance(&save, &account))
        })
        .collect();
    let mut loaded = load_world(dir).expect("load").expect("world");
    {
        let conn = loaded.store.connection().expect("conn");
        let tick = loaded.save.tick;
        for (index, (account, cents)) in accounts.into_iter().enumerate() {
            if cents <= 0 {
                continue;
            }
            let tx = format!("test-drain-{index}");
            post_transfer(
                &mut loaded.save.ledger,
                conn,
                &TransferRequest {
                    tx_id: &tx,
                    key: &tx,
                    from: &account,
                    to: "source:mint",
                    cents,
                    kind: "grant",
                    memo: "test drain",
                    tick,
                    created_utc_ms: tick * TICK_MS,
                    actor_id: &loaded.save.character.id,
                },
            )
            .expect("drain transfer");
        }
    }
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist drain");
}

fn drain_wallet(dir: &Path) {
    let save = save_of(dir);
    let wallet = save.character.cash_account.clone();
    let cents = balance(&save, &wallet);
    if cents > 0 {
        transfer(dir, &wallet, "source:mint", cents, "test-drain-wallet");
    }
}

fn give_player_district(dir: &Path, district_id: &str) {
    let mut loaded = load_world(dir).expect("load").expect("world");
    let (org_id, org_name) = loaded
        .save
        .organization
        .as_ref()
        .map(|org| (org.id.clone(), org.name.clone()))
        .expect("org");
    let district = loaded
        .save
        .districts
        .iter_mut()
        .find(|district| district.district_id == district_id)
        .expect("district");
    district.controller_type = "org".to_owned();
    district.controller_org_id = Some(org_id);
    district.controller_name = org_name;
    district.control_bps = 10_000;
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist district setup");
}

fn give_player_five_districts(dir: &Path) {
    let mut loaded = load_world(dir).expect("load").expect("world");
    let (org_id, org_name) = loaded
        .save
        .organization
        .as_ref()
        .map(|org| (org.id.clone(), org.name.clone()))
        .expect("org");
    for district in &mut loaded.save.districts {
        if matches!(
            district.district_id.as_str(),
            "lantern_quarter" | "undercity" | "maple_heights" | "cedar_grove" | "civic_plaza"
        ) {
            district.controller_type = "org".to_owned();
            district.controller_org_id = Some(org_id.clone());
            district.controller_name = org_name.clone();
            district.control_bps = 10_000;
        }
    }
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist setup");
}

fn player_districts(save: &WorldSave) -> usize {
    save.districts
        .iter()
        .filter(|district| district.controller_type == "org")
        .count()
}

#[test]
fn rival_businesses_earn_daily_income_through_the_ledger_into_their_pool() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_seeded_world(dir.path());
    drain_rivals(dir.path());
    let before = save_of(dir.path());
    assert!(
        before
            .businesses
            .iter()
            .filter(
                |business| business.owner_type == "org" && business.owner_id.starts_with("ai-org-")
            )
            .count()
            >= 5,
        "each rival owns a seeded business"
    );
    assert_eq!(
        before
            .ai_organizations
            .iter()
            .map(|ai| balance(&before, &format!("org:{}", ai.id)))
            .sum::<i64>(),
        0
    );

    advance_ticks(dir.path(), 10);
    let after = save_of(dir.path());
    for ai in &after.ai_organizations {
        let expected: i64 = after
            .businesses
            .iter()
            .filter(|business| {
                business.owner_type == "org"
                    && business.owner_id == ai.id
                    && business.status == "operating"
            })
            .map(|business| business.net_cents_per_day)
            .sum();
        assert!(expected > 0, "{} earns daily income", ai.name);
        assert_eq!(
            balance(&after, &format!("org:{}", ai.id)),
            expected,
            "{} pool gets daily net income",
            ai.name
        );
        assert_eq!(
            ai.treasury_cents, expected,
            "{} saved cash matches",
            ai.name
        );
    }
    let loaded = load_world(dir.path()).expect("load").expect("world");
    let conn = loaded.store.connection().expect("conn");
    let rival_income_tx: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM ledger_transactions WHERE kind = 'business_income' AND id LIKE '%rival-biz%' AND tick = ?1",
            rusqlite::params![i64::try_from(NEXT_DAY_TICK).unwrap_or(i64::MAX)],
            |row| row.get(0),
        )
        .expect("ledger count");
    assert_eq!(rival_income_tx, 5, "one income entry per rival business");
    assert_eq!(after.ledger.total_balance_cents(), 0);
}

#[test]
fn rival_day_chooses_between_claiming_and_upgrading() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_seeded_world(dir.path());
    let before = save_of(dir.path());
    advance_ticks(dir.path(), 10 * TICKS_PER_DAY);
    let after = save_of(dir.path());

    let upgraded: Vec<&str> = after
        .businesses
        .iter()
        .filter(|business| {
            business.owner_type == "org"
                && business.owner_id.starts_with("ai-org-")
                && business.tier
                    > before
                        .businesses
                        .iter()
                        .find(|old| old.id == business.id)
                        .map(|old| old.tier)
                        .unwrap_or(0)
        })
        .map(|business| business.name.as_str())
        .collect();
    assert!(
        !upgraded.is_empty(),
        "a rival upgraded a business: {upgraded:?}"
    );
    assert!(
        after
            .activity
            .iter()
            .any(|activity| activity.title == "Rival business upgraded"),
        "upgrade is logged"
    );
    assert!(
        !after.district_history.is_empty(),
        "a rival also claimed a district"
    );
    let mut by_day: BTreeMap<u64, usize> = BTreeMap::new();
    for entry in &after.district_history {
        *by_day.entry(entry.at_tick / TICKS_PER_DAY).or_default() += 1;
    }
    assert!(by_day.values().all(|count| *count <= 1), "{by_day:?}");
    let loaded = load_world(dir.path()).expect("load").expect("world");
    let conn = loaded.store.connection().expect("conn");
    let upgrade_tx: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM ledger_transactions WHERE kind = 'business_upgrade' AND id LIKE 'rival-upgrade-%'",
            [],
            |row| row.get(0),
        )
        .expect("upgrade count");
    assert!(upgrade_tx > 0);
    assert_eq!(after.ledger.total_balance_cents(), 0);
}

#[test]
fn hostile_raid_can_take_a_weakened_district_and_logs_why() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_seeded_world(dir.path());
    give_player_district(dir.path(), "undercity");
    drain_rivals(dir.path());
    let before = save_of(dir.path());
    let undecity_name = before
        .districts
        .iter()
        .find(|district| district.district_id == "undercity")
        .expect("undercity")
        .name
        .clone();
    let share_before = dashboard_of(dir.path()).territory.share_bps;
    assert_eq!(player_districts(&before), 2);

    press_rival(
        dir.path(),
        &PressRivalRequest {
            rival_id: "ai-org-2".to_owned(),
        },
    )
    .expect("press Crimson Court");
    advance_ticks(dir.path(), 10);
    let after = save_of(dir.path());
    assert_eq!(after.raid_history.len(), 1);
    let raid = &after.raid_history[0];
    assert_eq!(raid.at_tick, NEXT_DAY_TICK);
    assert_eq!(raid.rival_id, "ai-org-2");
    assert_eq!(raid.rival_name, "Crimson Court");
    assert_eq!(raid.outcome, "lost");
    assert!(
        raid.attack_score > raid.defense_score + 12,
        "raid lost on the score: {raid:?}"
    );
    assert_eq!(raid.guards, 0);
    assert!(raid.reason.contains("Attack"));
    assert!(raid.reason.contains("Defence"));
    assert!(raid.reason.contains("crew muscle"));
    assert!(raid.reason.contains("guards"));
    assert!(raid.reason.contains("roll"));
    assert_eq!(after.last_rival_raid_tick, Some(NEXT_DAY_TICK));
    assert_eq!(player_districts(&after), 1, "last district stays safe");

    let captured = after
        .districts
        .iter()
        .find(|district| district.district_id == raid.district_id)
        .expect("captured district");
    assert_eq!(captured.controller_type, "ai");
    assert_eq!(captured.controller_org_id.as_deref(), Some("ai-org-2"));
    assert_eq!(captured.controller_name, "Crimson Court");
    assert_eq!(captured.control_bps, 10_000);
    let entry = after.district_history.last().expect("history");
    assert_eq!(entry.district_id, captured.district_id);
    assert_eq!(entry.at_tick, NEXT_DAY_TICK);
    assert_eq!(entry.from_controller_name, "Vito Moretti Family");
    assert_eq!(entry.to_controller_name, "Crimson Court");
    assert_eq!(entry.cost_cents, 0, "a raid is not a paid claim");
    assert!(
        after
            .activity
            .iter()
            .any(|activity| activity.title == "Rival raid took district"
                && activity.at_tick == NEXT_DAY_TICK
                && activity.detail.contains("Attack")),
        "tick log explains the raid"
    );
    assert!(after.notifications.iter().any(|notification| {
        notification.title == format!("Rival raid: {undecity_name}")
            && notification.id == format!("rival-raid-{NEXT_DAY_TICK}-{}", captured.district_id)
    }));
    assert_eq!(after.ledger.total_balance_cents(), 0);

    // Dashboard views: map, share, rival last raid and readable reason.
    let dashboard = dashboard_of(dir.path());
    assert!(dashboard.territory.share_bps < share_before);
    let tile = dashboard
        .territory
        .districts
        .iter()
        .find(|district| district.id == captured.district_id)
        .expect("tile");
    assert_eq!(tile.controller_name, "Crimson Court");
    assert!(!tile.controlled_by_player);
    let crimson = dashboard
        .territory
        .rivals
        .iter()
        .find(|rival| rival.id == "ai-org-2")
        .expect("crimson view");
    assert_eq!(crimson.last_raid_outcome.as_deref(), Some("lost"));
    assert_eq!(
        crimson.last_raid_outcome_label.as_deref(),
        Some("District lost")
    );
    assert_eq!(
        crimson.last_raid_district_name.as_deref(),
        Some(undecity_name.as_str())
    );
    assert!(
        crimson
            .last_raid_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("Attack"))
    );
    assert!(crimson.businesses_owned >= 1);
    assert!(!crimson.businesses_summary.is_empty());

    // Detail screen history marks the raid as a zero-cost takeover.
    let detail = get_district_detail(
        dir.path(),
        &DistrictDetailRequest {
            district_id: captured.district_id.clone(),
        },
    )
    .expect("detail");
    assert_eq!(detail.history[0].to_controller, "Crimson Court");
    assert_eq!(detail.history[0].cost_display, "$0.00");

    // The player now holds one district. Still-hostile Crimson may not raid or
    // claim the player's last district.
    advance_ticks(dir.path(), 10);
    let after_second = save_of(dir.path());
    assert_eq!(
        after_second.raid_history.len(),
        1,
        "last district cannot be raided"
    );
    assert_eq!(player_districts(&after_second), 1);
    let lantern = after_second
        .districts
        .iter()
        .find(|district| district.district_id == "lantern_quarter")
        .expect("lantern");
    assert_eq!(lantern.controller_type, "org");
}

#[test]
fn guards_raise_defence_cap_at_three_and_charge_a_daily_wage() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_seeded_world(dir.path());
    let base = dashboard_of(dir.path());
    let lantern = base
        .territory
        .districts
        .iter()
        .find(|district| district.id == "lantern_quarter")
        .expect("lantern tile");
    assert_eq!(lantern.guards, 0);
    assert_eq!(lantern.max_guards, GUARD_MAX_PER_DISTRICT);
    assert_eq!(lantern.guard_wage_cents, 0);
    assert_eq!(lantern.guard_wage_display, "$0.00/day");
    assert_eq!(lantern.defense_score, 19, "crew muscle 10 + 1 business 9");
    assert!(lantern.defense_breakdown.contains("crew muscle 10"));
    assert!(lantern.can_guard);
    assert_eq!(lantern.risk_level, "high");
    assert_eq!(
        lantern.top_threat_rival_name.as_deref(),
        Some("Crimson Court")
    );
    assert!(lantern.risk_detail.contains("Attack") || lantern.risk_detail.contains("attack"));
    let exposure = &base.territory.exposure;
    assert_eq!(exposure.len(), 1);
    assert_eq!(exposure[0].district_id, "lantern_quarter");
    assert_eq!(exposure[0].risk_level, "high");

    // Refusals: rival district and unknown district.
    let error = guard_district(
        dir.path(),
        &GuardDistrictRequest {
            district_id: "harbor_row".to_owned(),
        },
    )
    .expect_err("rival district")
    .to_string();
    assert!(
        error.contains("only station guards in a district your crew controls"),
        "{error}"
    );
    let error = guard_district(
        dir.path(),
        &GuardDistrictRequest {
            district_id: "nowhere".to_owned(),
        },
    )
    .expect_err("unknown district")
    .to_string();
    assert!(error.contains("Unknown district: nowhere."), "{error}");

    let wallet_before = balance(&save_of(dir.path()), "wallet:char-1");
    let first = guard_district(
        dir.path(),
        &GuardDistrictRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect("first guard");
    assert_eq!(first.notice.action, "guard");
    assert_eq!(first.notice.guards, 1);
    assert_eq!(first.notice.defense_score, 19 + RIVAL_GUARD_DEFENSE_WEIGHT);
    assert!(first.notice.message.contains("$90.00/day"));
    assert_eq!(
        balance(&save_of(dir.path()), "wallet:char-1"),
        wallet_before - 50_000,
        "a Rookie guard costs $500.00 to hire"
    );
    assert_eq!(first.notice.guard_name, "Marco Bellini");
    assert_eq!(first.notice.tier_label, "Rookie");
    assert_eq!(first.notice.hire_cost_cents, 50_000);
    let second = guard_district(
        dir.path(),
        &GuardDistrictRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect("second guard");
    assert_eq!(second.notice.guards, 2);
    let third = guard_district(
        dir.path(),
        &GuardDistrictRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect("third guard");
    assert_eq!(third.notice.guards, 3);
    assert_eq!(
        third.notice.defense_score,
        19 + 3 * RIVAL_GUARD_DEFENSE_WEIGHT
    );
    let tile = third
        .dashboard
        .territory
        .districts
        .iter()
        .find(|district| district.id == "lantern_quarter")
        .expect("tile");
    assert_eq!(tile.guards, 3);
    assert!(!tile.can_guard);
    assert!(
        tile.guard_block_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("maximum of 3"))
    );
    let error = guard_district(
        dir.path(),
        &GuardDistrictRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect_err("cap")
    .to_string();
    assert!(error.contains("maximum of 3 guard posts"), "{error}");

    // Daily wage: 3 guards x $90 = $270 leaves the wallet at the day boundary,
    // together with the Corner Bar's $72 payroll.
    let before_day = save_of(dir.path());
    let wallet_before_day = balance(&before_day, "wallet:char-1");
    advance_ticks(dir.path(), 10);
    let after_day = save_of(dir.path());
    let expected_guard_wages = 3 * GUARD_WAGE_CENTS_PER_DAY;
    assert_eq!(expected_guard_wages, 27_000);
    assert_eq!(
        balance(&after_day, "wallet:char-1"),
        wallet_before_day - expected_guard_wages - 7_200
    );
    assert_eq!(after_day.guard_posts.get("lantern_quarter"), Some(&3));
    assert!(after_day.activity.iter().any(|activity| {
        activity.title == "Guard wages paid" && activity.detail.contains("$270.00")
    }));
    assert_eq!(after_day.ledger.total_balance_cents(), 0);

    // Broke wallet: guards whose wage cannot be paid leave their posts.
    drain_wallet(dir.path());
    advance_ticks(dir.path(), TICKS_PER_DAY);
    let after_broke = save_of(dir.path());
    assert_eq!(
        after_broke
            .guard_posts
            .get("lantern_quarter")
            .copied()
            .unwrap_or(0),
        0
    );
    assert!(
        after_broke
            .activity
            .iter()
            .any(|activity| activity.title == "Guard post left")
    );
}

#[test]
fn guarded_districts_are_hard_but_not_impossible_and_only_one_raid_runs_per_day() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_seeded_world(dir.path());
    give_player_district(dir.path(), "undercity");
    drain_rivals(dir.path());
    for district_id in ["lantern_quarter", "undercity"] {
        for _ in 0..GUARD_MAX_PER_DISTRICT {
            guard_district(
                dir.path(),
                &GuardDistrictRequest {
                    district_id: district_id.to_owned(),
                },
            )
            .expect("guard");
        }
    }
    // Two hostile rivals, both with income but not enough cash to claim.
    for rival_id in ["ai-org-1", "ai-org-3"] {
        press_rival(
            dir.path(),
            &PressRivalRequest {
                rival_id: rival_id.to_owned(),
            },
        )
        .expect("press");
    }
    let before = save_of(dir.path());
    let control_before: BTreeMap<String, i32> = before
        .districts
        .iter()
        .filter(|district| district.controller_type == "org")
        .map(|district| (district.district_id.clone(), district.control_bps))
        .collect();

    advance_ticks(dir.path(), 10);
    let after = save_of(dir.path());
    assert_eq!(
        after.raid_history.len(),
        1,
        "one raid per day across all hostile rivals"
    );
    let raid = &after.raid_history[0];
    assert_eq!(raid.at_tick, NEXT_DAY_TICK);
    assert_eq!(raid.guards, GUARD_MAX_PER_DISTRICT);
    assert!(
        matches!(raid.outcome.as_str(), "held" | "repelled"),
        "guards made the district hard to take: {raid:?}"
    );
    assert!(
        raid.defense_score >= raid.crew_muscle + 3 * RIVAL_GUARD_DEFENSE_WEIGHT,
        "three guards add 75 defence before business and roll: {raid:?}"
    );
    assert!(raid.defense_score <= raid.crew_muscle + 9 + 3 * RIVAL_GUARD_DEFENSE_WEIGHT + 9);
    assert_eq!(after.last_rival_raid_tick, Some(NEXT_DAY_TICK));
    assert_eq!(player_districts(&after), 2);
    let target_after = after
        .districts
        .iter()
        .find(|district| district.district_id == raid.district_id)
        .expect("target");
    assert_eq!(target_after.controller_type, "org");
    if raid.outcome == "held" {
        assert_eq!(target_after.control_bps, 9_000);
        assert!(
            after
                .activity
                .iter()
                .any(|activity| activity.title == "Rival raid held")
        );
        assert!(after.notifications.iter().any(|notification| {
            notification.title == format!("Raid held: {}", raid.district_name)
        }));
        assert_eq!(
            target_after.control_bps,
            control_before
                .get(&raid.district_id)
                .copied()
                .unwrap_or(10_000)
                - 1_000
        );
    } else {
        assert_eq!(target_after.control_bps, 10_000);
        assert!(
            after
                .activity
                .iter()
                .any(|activity| activity.title == "Rival raid repelled")
        );
    }
    assert!(raid.reason.contains("guards"));
    let hostile_with_raid = after
        .ai_organizations
        .iter()
        .filter(|ai| {
            after
                .raid_history
                .iter()
                .any(|entry| entry.rival_id == ai.id && entry.at_tick == NEXT_DAY_TICK)
        })
        .count();
    assert_eq!(hostile_with_raid, 1);
    assert_eq!(after.ledger.total_balance_cents(), 0);

    // A second tick on the same day cannot add another raid.
    advance_ticks(dir.path(), 1);
    let same_day = save_of(dir.path());
    assert_eq!(same_day.raid_history.len(), 1);
}

#[test]
fn save_round_trip_keeps_guards_and_raids_at_payload_version_10() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_seeded_world(dir.path());
    give_player_district(dir.path(), "undercity");
    drain_rivals(dir.path());
    guard_district(
        dir.path(),
        &GuardDistrictRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect("guard");
    press_rival(
        dir.path(),
        &PressRivalRequest {
            rival_id: "ai-org-2".to_owned(),
        },
    )
    .expect("press");
    advance_ticks(dir.path(), 10);
    let saved = save_of(dir.path());
    assert_eq!(saved.payload_version, 10);
    assert_eq!(saved.guard_posts.get("lantern_quarter"), Some(&1));
    assert_eq!(saved.raid_history.len(), 1);
    assert_eq!(saved.last_rival_raid_tick, Some(NEXT_DAY_TICK));
    assert!(
        saved
            .businesses
            .iter()
            .any(|business| business.owner_id == "ai-org-1" && business.net_cents_per_day > 0)
    );
    let loaded = load_world(dir.path()).expect("reload").expect("world");
    let hash_before = loaded.load.state_hash.clone();
    assert_eq!(loaded.save, saved);
    assert_eq!(loaded.save.payload_version, 10);
    let reloaded = load_world(dir.path())
        .expect("reload again")
        .expect("world");
    assert_eq!(reloaded.load.state_hash, hash_before);
    assert_eq!(reloaded.save, saved);
}

#[test]
fn sixty_day_passive_world_report_is_deterministic_and_player_keeps_districts() {
    let first = tempfile::tempdir().expect("temp dir");
    new_world(first.path());
    pin_seed(first.path(), SEED);
    give_player_five_districts(first.path());
    let second = tempfile::tempdir().expect("temp dir");
    copy_world(first.path(), second.path());
    let before = save_of(first.path());
    let player_before = player_districts(&before);
    assert_eq!(player_before, 5);
    let rival_start: BTreeMap<String, (i64, u32, u32)> = before
        .ai_organizations
        .iter()
        .map(|ai| {
            let biz = before
                .businesses
                .iter()
                .find(|business| business.owner_id == ai.id);
            (
                ai.id.clone(),
                (
                    ai.treasury_cents,
                    ai.districts_controlled,
                    biz.map(|business| u32::from(business.tier)).unwrap_or(0),
                ),
            )
        })
        .collect();

    advance_ticks(first.path(), 60 * TICKS_PER_DAY);
    advance_ticks(second.path(), 60 * TICKS_PER_DAY);
    let a = save_of(first.path());
    let b = save_of(second.path());
    let hash_a = me_core::hash_canonical(&a).expect("hash").to_hex();
    let hash_b = me_core::hash_canonical(&b).expect("hash").to_hex();
    assert_eq!(a, b);
    assert_eq!(hash_a, hash_b);
    assert_eq!(a.payload_version, 10);

    let player_after = player_districts(&a);
    let lost_claims = a
        .district_history
        .iter()
        .filter(|entry| entry.from_controller_name == "Vito Moretti Family")
        .count();
    let lost_raids = a
        .raid_history
        .iter()
        .filter(|raid| raid.outcome == "lost")
        .count();
    println!(
        "60-DAY REPORT seed {SEED} hash {hash_a}; player districts {player_before} -> {player_after}; history losses {lost_claims}; raid losses {lost_raids}; raids {}; rival claims {}",
        a.raid_history.len(),
        a.district_history.len()
    );
    for ai in &a.ai_organizations {
        let (start_cash, start_districts, start_tier) =
            rival_start.get(&ai.id).copied().unwrap_or((0, 0, 0));
        let held: Vec<String> = a
            .districts
            .iter()
            .filter(|district| district.controller_org_id.as_deref() == Some(ai.id.as_str()))
            .map(|district| district.name.clone())
            .collect();
        let biz = a
            .businesses
            .iter()
            .find(|business| business.owner_id == ai.id);
        println!(
            "  {} cash {} -> {}; districts {} -> {}; business T{} net {} -> T{} net {}; holdings {:?}",
            ai.name,
            start_cash,
            ai.treasury_cents,
            start_districts,
            ai.districts_controlled,
            start_tier,
            before
                .businesses
                .iter()
                .find(|business| business.owner_id == ai.id)
                .map(|business| business.net_cents_per_day)
                .unwrap_or(0),
            biz.map(|business| business.tier).unwrap_or(0),
            biz.map(|business| business.net_cents_per_day).unwrap_or(0),
            held
        );
    }
    let mut by_holder: BTreeMap<&str, usize> = BTreeMap::new();
    for district in &a.districts {
        *by_holder
            .entry(district.controller_name.as_str())
            .or_default() += 1;
    }
    println!("  final holders: {by_holder:?}");

    assert!(
        player_after >= 3,
        "passive player keeps a few districts, got {player_after}"
    );
    assert!(
        player_after < player_before,
        "rivals still take ground from a sleeping player"
    );
    assert!(
        a.raid_history.is_empty(),
        "no hostile rivals in a passive world"
    );
    assert!(
        a.ai_organizations.iter().any(|ai| {
            ai.districts_controlled
                > rival_start
                    .get(&ai.id)
                    .map(|(_, districts, _)| *districts)
                    .unwrap_or(0)
        }),
        "at least one rival grows its holdings"
    );
    assert!(
        a.businesses.iter().any(|business| {
            business.owner_type == "org"
                && business.owner_id.starts_with("ai-org-")
                && business.tier > 0
        }),
        "at least one rival upgrades a business"
    );
    assert_eq!(a.ledger.total_balance_cents(), 0);
    let detail = get_district_detail(
        first.path(),
        &DistrictDetailRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect("detail");
    assert_eq!(detail.rivals.len(), 5);
}

fn run_aggressive_sixty_days(dir: &Path) {
    new_world(dir);
    pin_seed(dir, SEED);
    // Three Rookie guards at home make every fresh rival district winnable.
    for _ in 0..3 {
        hire_guard(
            dir,
            &HireGuardRequest {
                district_id: "lantern_quarter".to_owned(),
                tier: Some(1),
            },
        )
        .expect("hire rookie");
    }
    let wallet_account = save_of(dir).character.cash_account.clone();
    let targets = ["ai-org-2", "ai-org-1", "ai-org-3", "ai-org-4", "ai-org-5"];
    for _day in 0..60 {
        let _ = collect_income(
            dir,
            &CollectIncomeRequest {
                target_kind: "business".to_owned(),
                target_id: "biz-corner-bar".to_owned(),
            },
        );
        // Attack a rival-held district if at war and cash allows.
        let dash = dashboard_of(dir);
        let wallet = balance(&save_of(dir), &wallet_account);
        let war_target = dash
            .territory
            .rivals
            .iter()
            .filter(|rival| rival.at_war && !rival.owned_district_ids.is_empty())
            .find(|_| wallet >= 250_000 + 40_000)
            .and_then(|rival| rival.owned_district_ids.first().cloned());
        if let Some(district_id) = war_target {
            let _ = attack_district(dir, &AttackDistrictRequest { district_id });
        } else {
            // Declare war and take one district, then offer a truce.
            let next = targets.iter().find_map(|rival_id| {
                let rival = dashboard_of(dir)
                    .territory
                    .rivals
                    .into_iter()
                    .find(|rival| rival.id == *rival_id)?;
                if rival.at_war || rival.owned_district_ids.is_empty() {
                    return None;
                }
                if wallet < 500_000 + 250_000 + 300_000 + 60_000 {
                    return None;
                }
                Some((rival.id, rival.owned_district_ids[0].clone()))
            });
            if let Some((rival_id, district_id)) = next {
                declare_war(
                    dir,
                    &DeclareWarRequest {
                        rival_id: rival_id.clone(),
                    },
                )
                .expect("declare war");
                attack_district(dir, &AttackDistrictRequest { district_id }).expect("attack");
            }
        }
        // Keep truces renewed for every rival at war; accepted truces stop raids.
        let dash = dashboard_of(dir);
        let wallet = balance(&save_of(dir), &wallet_account);
        if wallet >= 300_000 + 60_000 {
            for rival in dash.territory.rivals.iter() {
                if rival.at_war && rival.can_offer_truce {
                    let _ = offer_truce(
                        dir,
                        &OfferTruceRequest {
                            rival_id: rival.id.clone(),
                        },
                    );
                    break;
                }
            }
        }
        advance_ticks(dir, TICKS_PER_DAY);
    }
}

#[test]
fn sixty_day_aggressive_player_report_wins_ground_without_breaking_the_economy() {
    let first = tempfile::tempdir().expect("temp dir");
    run_aggressive_sixty_days(first.path());
    let second = tempfile::tempdir().expect("temp dir");
    run_aggressive_sixty_days(second.path());
    let a = save_of(first.path());
    let b = save_of(second.path());
    let hash_a = me_core::hash_canonical(&a).expect("hash").to_hex();
    let hash_b = me_core::hash_canonical(&b).expect("hash").to_hex();
    assert_eq!(a, b);
    assert_eq!(hash_a, hash_b);
    let player_after = player_districts(&a);
    let wallet_account = a.character.cash_account.clone();
    let wallet_after = balance(&a, &wallet_account);
    let player_net: i64 = a
        .businesses
        .iter()
        .filter(|business| {
            (business.owner_type == "character" && business.owner_id == a.character.id)
                || (business.owner_type == "org"
                    && Some(business.owner_id.as_str())
                        == a.organization.as_ref().map(|org| org.id.as_str()))
        })
        .map(|business| business.net_cents_per_day)
        .sum();
    let declared = a
        .war_history
        .iter()
        .filter(|record| record.kind == "declared")
        .count();
    let attacks = a
        .war_history
        .iter()
        .filter(|record| record.kind == "attack" && record.attacker == "player")
        .count();
    let taken = a
        .war_history
        .iter()
        .filter(|record| record.kind == "attack" && record.outcome == "taken")
        .count();
    let rival_raids = a
        .war_history
        .iter()
        .filter(|record| record.attacker == "rival")
        .count();
    println!(
        "60-DAY AGGRESSIVE REPORT seed {SEED} hash {hash_a}; player districts 1 -> {player_after}; wallet {}; net income {} cents/day; wars declared {declared}; attacks {attacks}; districts taken {taken}; rival raids {rival_raids}; total history {}",
        wallet_after,
        player_net,
        a.district_history.len()
    );
    for ai in &a.ai_organizations {
        let biz = a
            .businesses
            .iter()
            .find(|business| business.owner_id == ai.id);
        let held: Vec<String> = a
            .districts
            .iter()
            .filter(|district| district.controller_org_id.as_deref() == Some(ai.id.as_str()))
            .map(|district| district.name.clone())
            .collect();
        println!(
            "  {} cash {}; districts {}; business net {} cents/day; holdings {:?}",
            ai.name,
            ai.treasury_cents,
            ai.districts_controlled,
            biz.map(|business| business.net_cents_per_day).unwrap_or(0),
            held
        );
    }
    assert!(
        player_after > 1,
        "aggressive player should win ground, got {player_after}"
    );
    assert!(taken >= 1, "at least one rival district was taken");
    assert_eq!(a.ai_organizations.len(), 5, "rivals are never deleted");
    assert!(
        a.ai_organizations
            .iter()
            .any(|ai| ai.districts_controlled > 0 || ai.treasury_cents > 0),
        "rivals stay alive with cash or land"
    );
    assert_eq!(a.ledger.total_balance_cents(), 0);
    assert!(wallet_after >= 0);
}
