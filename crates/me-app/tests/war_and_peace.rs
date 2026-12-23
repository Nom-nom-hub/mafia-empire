//! Phase 12 wars, named guard officers, peace offers, save v10 and the war record.

use std::path::Path;

use me_app::ledger_ops::{TransferRequest, post_transfer};
use me_app::{
    AttackDistrictRequest, CreateWorldRequest, DashboardState, DashboardView, DeclareWarRequest,
    DemandTributeRequest, DismissGuardRequest, DistrictDetailRequest, HireGuardRequest,
    OfferTruceRequest, WorldSave, advance_world, attack_district, create_solo_world, declare_war,
    demand_tribute, dismiss_guard, get_dashboard, get_district_detail, hire_guard, load_world,
    offer_truce, persist_world, world_path,
};
use me_content::catalogue::{
    GUARD_MAX_PER_DISTRICT, GUARD_TIER_HIRE_COST_CENTS, GUARD_TIER_WAGE_CENTS_PER_DAY,
    WAR_ATTACK_COST_CENTS, WAR_DECLARATION_COST_CENTS, WAR_TRIBUTE_CENTS, WAR_TRUCE_GIFT_CENTS,
};
use me_core::time::{TICK_MS, TICKS_PER_DAY};
use me_core::{AccountId, hash_bytes};
use me_store::{SAVE_FORMAT_VERSION, SAVE_MAGIC, SaveEnvelope, WorldStore};

const FIXED_TICK: u64 = 20_000 * TICKS_PER_DAY + TICKS_PER_DAY - 5;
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

fn fund(dir: &Path, account: &str, cents: i64) {
    transfer(dir, "source:mint", account, cents, "test-fund");
}

fn drain_account(dir: &Path, account: &str, keep_cents: i64) {
    let save = save_of(dir);
    let have = balance(&save, account);
    if have > keep_cents {
        transfer(dir, account, "source:mint", have - keep_cents, "test-drain");
    }
}

fn copy_world(from: &Path, to: &Path) {
    std::fs::create_dir_all(to.join("worlds")).expect("worlds dir");
    std::fs::copy(world_path(from), world_path(to)).expect("copy world file");
}

fn rival<'a>(dashboard: &'a DashboardView, id: &str) -> &'a me_app::RivalView {
    dashboard
        .territory
        .rivals
        .iter()
        .find(|rival| rival.id == id)
        .expect("rival")
}

fn hire_elites(dir: &Path) -> i64 {
    for _ in 0..3 {
        hire_guard(
            dir,
            &HireGuardRequest {
                district_id: "lantern_quarter".to_owned(),
                tier: Some(3),
            },
        )
        .expect("hire elite");
    }
    3 * GUARD_TIER_HIRE_COST_CENTS[2]
}

#[test]
fn war_declaration_costs_cash_sets_hostile_and_attacks_are_daily() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_seeded_world(dir.path());
    fund(dir.path(), "wallet:char-1", 2_000_000);
    let before = dashboard_of(dir.path());
    let crimson = rival(&before, "ai-org-2");
    assert_eq!(crimson.stance, "neutral");
    assert!(!crimson.at_war);
    assert!(crimson.can_declare_war);

    // No attack before a war is declared.
    let error = attack_district(
        dir.path(),
        &AttackDistrictRequest {
            district_id: "old_town_row".to_owned(),
        },
    )
    .expect_err("no war")
    .to_string();
    assert!(error.contains("Declare war on Crimson Court"), "{error}");

    let wallet_before = balance(&save_of(dir.path()), "wallet:char-1");
    let declared = declare_war(
        dir.path(),
        &DeclareWarRequest {
            rival_id: "ai-org-2".to_owned(),
        },
    )
    .expect("declare war");
    assert_eq!(declared.notice.action, "declare_war");
    assert_eq!(declared.notice.cost_cents, WAR_DECLARATION_COST_CENTS);
    assert_eq!(declared.notice.cost_display, "$5,000.00");
    assert_eq!(
        balance(&save_of(dir.path()), "wallet:char-1"),
        wallet_before - WAR_DECLARATION_COST_CENTS
    );
    let after = dashboard_of(dir.path());
    let crimson = rival(&after, "ai-org-2");
    assert!(crimson.at_war);
    assert_eq!(crimson.war_state, "war");
    assert_eq!(crimson.stance, "hostile");
    assert!(crimson.war_declared_at_tick.is_some());
    assert!(crimson.next_action.contains("At war"));
    let record = after
        .territory
        .war_log
        .iter()
        .find(|record| record.kind == "declared")
        .expect("declared record");
    assert_eq!(record.rival_name, "Crimson Court");
    assert_eq!(record.cost_cents, WAR_DECLARATION_COST_CENTS);
    assert!(record.reason.contains("declared war"));
    let save = save_of(dir.path());
    assert!(
        save.notifications
            .iter()
            .any(|note| note.title == "War declared: Crimson Court")
    );
    assert!(
        save.activity
            .iter()
            .any(|entry| entry.title == "War declared")
    );

    // Declaring again is refused.
    let error = declare_war(
        dir.path(),
        &DeclareWarRequest {
            rival_id: "ai-org-2".to_owned(),
        },
    )
    .expect_err("already at war")
    .to_string();
    assert!(
        error.contains("already at war with Crimson Court"),
        "{error}"
    );

    // With no guards the aggressive rival's defence always repels the attack.
    let first = attack_district(
        dir.path(),
        &AttackDistrictRequest {
            district_id: "old_town_row".to_owned(),
        },
    )
    .expect("attack");
    assert_eq!(first.notice.outcome, "repelled");
    assert!(first.notice.reason.contains("was repelled"));
    assert!(first.notice.reason.contains("Attack "));
    assert!(first.notice.reason.contains("Defence "));
    assert_eq!(
        balance(&save_of(dir.path()), "wallet:char-1"),
        wallet_before - WAR_DECLARATION_COST_CENTS - WAR_ATTACK_COST_CENTS
    );
    let view = rival(&first.dashboard, "ai-org-2");
    assert_eq!(view.last_attack_outcome.as_deref(), Some("repelled"));
    assert!(
        view.last_attack_reason
            .as_deref()
            .is_some_and(|r| r.contains("repelled"))
    );
    assert!(
        view.last_attack_cost_display
            .as_deref()
            .is_some_and(|c| c.contains("$2,500.00"))
    );

    // One player attack per day across all rivals.
    let error = attack_district(
        dir.path(),
        &AttackDistrictRequest {
            district_id: "old_town_row".to_owned(),
        },
    )
    .expect_err("daily cap")
    .to_string();
    assert!(
        error.contains("only attack one rival district per day"),
        "{error}"
    );
    advance_ticks(dir.path(), TICKS_PER_DAY);
    let second = attack_district(
        dir.path(),
        &AttackDistrictRequest {
            district_id: "old_town_row".to_owned(),
        },
    )
    .expect("next day attack allowed");
    assert_eq!(second.notice.action, "attack");
}

#[test]
fn deterministic_attacks_can_soften_and_take_districts() {
    // Find a seed where one Rookie guard softens a mid-strength rival district.
    let mut softened_seed = None;
    for seed in 0..40u64 {
        let dir = tempfile::tempdir().expect("temp dir");
        new_world(dir.path());
        pin_seed(dir.path(), seed);
        fund(dir.path(), "wallet:char-1", 2_000_000);
        declare_war(
            dir.path(),
            &DeclareWarRequest {
                rival_id: "ai-org-3".to_owned(),
            },
        )
        .expect("declare war");
        hire_guard(
            dir.path(),
            &HireGuardRequest {
                district_id: "lantern_quarter".to_owned(),
                tier: Some(1),
            },
        )
        .expect("rookie guard");
        let notice = attack_district(
            dir.path(),
            &AttackDistrictRequest {
                district_id: "ironworks".to_owned(),
            },
        )
        .expect("attack")
        .notice;
        if notice.outcome == "softened" {
            let after = save_of(dir.path());
            let district = after
                .districts
                .iter()
                .find(|district| district.district_id == "ironworks")
                .expect("ironworks");
            assert!(
                district.control_bps < 10_000 && district.control_bps >= 3_500,
                "softened control dropped to {}",
                district.control_bps
            );
            assert!(notice.reason.contains("softened it"), "{}", notice.reason);
            let dash = dashboard_of(dir.path());
            let ironworks = rival(&dash, "ai-org-3");
            assert!(ironworks.income_penalty_label.is_some());
            assert_eq!(ironworks.stance, "hostile");
            let war = after
                .war_states
                .iter()
                .find(|war| war.rival_id == "ai-org-3")
                .expect("war state");
            assert!(
                war.income_penalty_until_tick
                    .is_some_and(|until| until > after.tick)
            );
            softened_seed = Some(seed);
            break;
        }
    }
    assert!(
        softened_seed.is_some(),
        "some seed should soften the district"
    );

    // A strong player takes a district deterministically; the same seed and tick
    // on a copied world gives the same scores, outcome and reason.
    let first = tempfile::tempdir().expect("temp dir");
    new_seeded_world(first.path());
    fund(first.path(), "wallet:char-1", 2_000_000);
    declare_war(
        first.path(),
        &DeclareWarRequest {
            rival_id: "ai-org-2".to_owned(),
        },
    )
    .expect("declare war");
    hire_elites(first.path());
    let second = tempfile::tempdir().expect("temp dir");
    copy_world(first.path(), second.path());

    let a = attack_district(
        first.path(),
        &AttackDistrictRequest {
            district_id: "old_town_row".to_owned(),
        },
    )
    .expect("attack a");
    let b = attack_district(
        second.path(),
        &AttackDistrictRequest {
            district_id: "old_town_row".to_owned(),
        },
    )
    .expect("attack b");
    assert_eq!(a.notice.outcome, "taken");
    assert_eq!(
        a.notice.outcome, b.notice.outcome,
        "b notice: {:?} state {} vs {}",
        b.notice, b.notice.state_hash, a.notice.state_hash
    );
    assert_eq!(a.notice.attack_score, b.notice.attack_score);
    assert_eq!(a.notice.defense_score, b.notice.defense_score);
    assert_eq!(a.notice.reason, b.notice.reason);
    assert_eq!(a.notice.state_hash, b.notice.state_hash);
    assert_eq!(save_of(first.path()), save_of(second.path()));
    assert!(a.notice.reason.contains("took the district"));
    assert!(a.notice.reason.contains("Attack ") && a.notice.reason.contains("Defence "));

    // The taken district becomes the player's with every read model updated.
    let after = save_of(first.path());
    let district = after
        .districts
        .iter()
        .find(|district| district.district_id == "old_town_row")
        .expect("old town row");
    assert_eq!(district.controller_type, "org");
    assert_eq!(district.control_bps, 10_000);
    let dash = dashboard_of(first.path());
    let tile = dash
        .territory
        .districts
        .iter()
        .find(|tile| tile.id == "old_town_row")
        .expect("tile");
    assert!(tile.controlled_by_player);
    assert_eq!(tile.control_bps, 10_000);
    assert_eq!(dash.territory.controlled_districts, 2);
    let detail = get_district_detail(
        first.path(),
        &DistrictDetailRequest {
            district_id: "old_town_row".to_owned(),
        },
    )
    .expect("detail");
    assert!(detail.controlling_rival.is_none());
    assert_eq!(detail.history[0].to_controller, "Vito Moretti Family");
    assert_eq!(detail.history[0].cost_display, "$0.00");
    assert!(
        after
            .notifications
            .iter()
            .any(|note| note.title == "District taken: Old Town Row")
    );
    assert!(
        after
            .activity
            .iter()
            .any(|entry| entry.title == "District taken")
    );

    // A zero-district rival is not deleted and becomes broken with cash intact.
    let crimson = rival(&dash, "ai-org-2");
    assert_eq!(crimson.districts_held, 0);
    assert_eq!(crimson.stance, "broken");
    assert!(crimson.war_state_label.contains("Broken"));
    assert!(crimson.next_action.contains("broken"));
    assert!(after.ai_organizations.iter().any(|ai| ai.id == "ai-org-2"));
    let broken_account = format!("org:{}", "ai-org-2");
    assert!(balance(&after, &broken_account) >= 0);

    // It stays alive and can rebuild by claiming a district.
    advance_ticks(first.path(), 30 * TICKS_PER_DAY);
    let rebuilt = save_of(first.path());
    let rebuilt_ai = rebuilt
        .ai_organizations
        .iter()
        .find(|ai| ai.id == "ai-org-2")
        .expect("rival survives");
    assert!(
        rebuilt_ai.districts_controlled > 0,
        "broken rival should rebuild by claiming, has {}",
        rebuilt_ai.districts_controlled
    );
    let rebuilt_dash = dashboard_of(first.path());
    let rebuilt_view = rival(&rebuilt_dash, "ai-org-2");
    assert!(rebuilt_view.districts_held >= 1);
    assert_ne!(rebuilt_view.stance, "broken");
}

#[test]
fn rivals_counter_raid_with_war_state_one_raid_per_day_and_record_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_seeded_world(dir.path());
    fund(dir.path(), "wallet:char-1", 2_000_000);
    // A second player district lets a rival raid without touching the last one.
    me_app::claim_district(
        dir.path(),
        &me_app::ClaimDistrictRequest {
            district_id: "undercity".to_owned(),
        },
    )
    .expect("claim undercity");
    declare_war(
        dir.path(),
        &DeclareWarRequest {
            rival_id: "ai-org-2".to_owned(),
        },
    )
    .expect("declare war");
    advance_ticks(dir.path(), TICKS_PER_DAY);
    let after = save_of(dir.path());
    let rival_raids: Vec<_> = after
        .war_history
        .iter()
        .filter(|record| record.attacker == "rival" && record.kind == "counter_raid")
        .collect();
    assert_eq!(rival_raids.len(), 1, "one rival raid record for the day");
    let record = rival_raids[0];
    assert_eq!(record.rival_id, "ai-org-2");
    assert_eq!(record.rival_name, "Crimson Court");
    assert!(!record.district_name.is_empty());
    assert!(record.reason.contains("Attack ") && record.reason.contains("Defence "));
    assert!(!record.cost_label.is_empty());
    assert!(
        after
            .raid_history
            .iter()
            .any(|raid| raid.rival_id == "ai-org-2")
    );
    let dash = dashboard_of(dir.path());
    let crimson = rival(&dash, "ai-org-2");
    assert!(crimson.last_raid_tick.is_some());
    assert!(crimson.last_raid_time_label.is_some());
    assert!(crimson.last_raid_outcome.is_some());
    let log = dash
        .territory
        .war_log
        .iter()
        .find(|entry| entry.kind == "counter_raid")
        .expect("counter raid in war log");
    assert_eq!(log.attacker, "rival");
    assert_eq!(log.attacker_label, "Crimson Court");
    assert_eq!(log.outcome, record.outcome);
    assert!(log.outcome_label == "Held with damage" || log.outcome_label == "District lost");
    // At most one rival raid per day even after another day.
    advance_ticks(dir.path(), TICKS_PER_DAY);
    let after_two = save_of(dir.path());
    let rival_records: Vec<_> = after_two
        .war_history
        .iter()
        .filter(|record| record.attacker == "rival")
        .collect();
    assert!(rival_records.len() <= 2);
}

#[test]
fn guard_tiers_have_real_rosters_costs_wages_and_dismissal() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_seeded_world(dir.path());
    fund(dir.path(), "wallet:char-1", 2_000_000);
    let base = get_district_detail(
        dir.path(),
        &DistrictDetailRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect("detail");
    assert_eq!(base.district.defense_score, 19);
    assert_eq!(base.district.guard_options.len(), 3);
    assert_eq!(base.district.guard_options[0].tier_label, "Rookie");
    assert_eq!(base.district.guard_options[0].defense_bonus, 25);
    assert_eq!(base.district.guard_options[0].hire_cost_cents, 50_000);
    assert_eq!(base.district.guard_options[0].wage_display, "$90.00/day");
    assert_eq!(base.district.guard_options[1].tier_label, "Veteran");
    assert_eq!(base.district.guard_options[1].defense_bonus, 40);
    assert_eq!(base.district.guard_options[1].hire_cost_cents, 120_000);
    assert_eq!(base.district.guard_options[1].wage_display, "$150.00/day");
    assert_eq!(base.district.guard_options[2].tier_label, "Elite");
    assert_eq!(base.district.guard_options[2].defense_bonus, 60);
    assert_eq!(base.district.guard_options[2].hire_cost_cents, 250_000);
    assert_eq!(base.district.guard_options[2].wage_display, "$240.00/day");
    assert!(base.guard_officers.is_empty());
    assert!(base.guard_roster_summary.contains("No guard officers"));

    // Invalid tier refused.
    let error = hire_guard(
        dir.path(),
        &HireGuardRequest {
            district_id: "lantern_quarter".to_owned(),
            tier: Some(4),
        },
    )
    .expect_err("bad tier")
    .to_string();
    assert!(error.contains("Guard tier must be"), "{error}");

    let wallet_before = balance(&save_of(dir.path()), "wallet:char-1");
    let rookie = hire_guard(
        dir.path(),
        &HireGuardRequest {
            district_id: "lantern_quarter".to_owned(),
            tier: Some(1),
        },
    )
    .expect("rookie");
    let veteran = hire_guard(
        dir.path(),
        &HireGuardRequest {
            district_id: "lantern_quarter".to_owned(),
            tier: Some(2),
        },
    )
    .expect("veteran");
    let elite = hire_guard(
        dir.path(),
        &HireGuardRequest {
            district_id: "lantern_quarter".to_owned(),
            tier: Some(3),
        },
    )
    .expect("elite");
    assert_eq!(rookie.notice.defense_score, 19 + 25);
    assert_eq!(veteran.notice.defense_score, 19 + 25 + 40);
    assert_eq!(elite.notice.defense_score, 19 + 25 + 40 + 60);
    assert_eq!(rookie.notice.guard_name, "Marco Bellini");
    assert_eq!(veteran.notice.tier_label, "Veteran");
    assert_eq!(elite.notice.tier_label, "Elite");
    assert_ne!(rookie.notice.guard_name, veteran.notice.guard_name);
    assert_ne!(veteran.notice.guard_name, elite.notice.guard_name);
    assert_eq!(
        balance(&save_of(dir.path()), "wallet:char-1"),
        wallet_before - 50_000 - 120_000 - 250_000
    );

    // Roster visible and readable in District detail.
    let detail = get_district_detail(
        dir.path(),
        &DistrictDetailRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect("detail");
    assert_eq!(detail.guard_officers.len(), 3);
    assert_eq!(detail.guard_officers[0].name, "Marco Bellini");
    assert_eq!(detail.guard_officers[0].tier_label, "Rookie");
    assert_eq!(detail.guard_officers[0].wage_display, "$90.00/day");
    assert_eq!(detail.guard_officers[1].tier_label, "Veteran");
    assert_eq!(detail.guard_officers[2].tier_label, "Elite");
    assert!(detail.guard_roster_summary.contains("Marco Bellini"));
    assert_eq!(detail.district.guards, 3);
    assert!(!detail.district.can_guard);
    let save = save_of(dir.path());
    assert_eq!(save.guard_posts.get("lantern_quarter"), Some(&3));

    // Cap at three officers.
    let error = hire_guard(
        dir.path(),
        &HireGuardRequest {
            district_id: "lantern_quarter".to_owned(),
            tier: Some(1),
        },
    )
    .expect_err("cap")
    .to_string();
    assert!(error.contains("maximum of 3 guard posts"), "{error}");
    assert_eq!(GUARD_MAX_PER_DISTRICT, 3);

    // Dismiss one officer; no refund, roster and defence drop.
    let wallet_before_dismiss = balance(&save_of(dir.path()), "wallet:char-1");
    let dismissed = dismiss_guard(
        dir.path(),
        &DismissGuardRequest {
            guard_id: veteran.notice.guard_id.clone(),
        },
    )
    .expect("dismiss");
    assert_eq!(dismissed.notice.action, "dismiss_guard");
    assert_eq!(dismissed.notice.guard_name, veteran.notice.guard_name);
    assert_eq!(dismissed.notice.guards, 2);
    assert_eq!(dismissed.notice.defense_score, 19 + 25 + 60);
    assert_eq!(
        balance(&save_of(dir.path()), "wallet:char-1"),
        wallet_before_dismiss
    );
    let detail = get_district_detail(
        dir.path(),
        &DistrictDetailRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect("detail after dismiss");
    assert_eq!(detail.guard_officers.len(), 2);
    assert!(
        !detail
            .guard_officers
            .iter()
            .any(|officer| officer.id == veteran.notice.guard_id)
    );
    assert!(detail.district.can_guard);
    assert_eq!(
        save_of(dir.path()).guard_posts.get("lantern_quarter"),
        Some(&2)
    );

    // Daily wages: Rookie $90 + Elite $240 = $330, plus Corner Bar payroll $72.
    let before_day = save_of(dir.path());
    let wallet_before_day = balance(&before_day, "wallet:char-1");
    advance_ticks(dir.path(), 10);
    let after_day = save_of(dir.path());
    assert_eq!(
        balance(&after_day, "wallet:char-1"),
        wallet_before_day
            - GUARD_TIER_WAGE_CENTS_PER_DAY[0]
            - GUARD_TIER_WAGE_CENTS_PER_DAY[2]
            - 7_200
    );
    assert!(
        after_day
            .activity
            .iter()
            .any(|entry| { entry.title == "Guard wages paid" && entry.detail.contains("$330.00") })
    );

    // Unpaid leave: a broke wallet empties the roster at the next day boundary.
    let have = balance(&after_day, "wallet:char-1");
    drain_account(dir.path(), "wallet:char-1", 0);
    assert_eq!(balance(&save_of(dir.path()), "wallet:char-1"), 0);
    assert!(have > 0);
    advance_ticks(dir.path(), TICKS_PER_DAY);
    let after_broke = save_of(dir.path());
    assert!(after_broke.guard_officers.is_empty());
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
            .any(|entry| entry.title == "Guard post left")
    );
}

#[test]
fn truce_acceptance_refusal_cooldown_and_stops_raids() {
    // Refusal: a weak player offering a gift to aggressive Crimson is refused.
    let refused_dir = tempfile::tempdir().expect("temp dir");
    new_seeded_world(refused_dir.path());
    fund(refused_dir.path(), "wallet:char-1", 2_000_000);
    declare_war(
        refused_dir.path(),
        &DeclareWarRequest {
            rival_id: "ai-org-2".to_owned(),
        },
    )
    .expect("declare war");
    let wallet_before = balance(&save_of(refused_dir.path()), "wallet:char-1");
    let refused = offer_truce(
        refused_dir.path(),
        &OfferTruceRequest {
            rival_id: "ai-org-2".to_owned(),
        },
    )
    .expect("truce offer");
    assert!(!refused.notice.accepted);
    assert_eq!(refused.notice.gift_cents, 0);
    assert!(refused.notice.reason.contains("refused the truce"));
    assert!(refused.notice.reason.contains("Truce score"));
    assert_eq!(
        balance(&save_of(refused_dir.path()), "wallet:char-1"),
        wallet_before,
        "refused truce pays no gift"
    );
    assert_eq!(refused.notice.cooldown_days_left, 10);
    let error = offer_truce(
        refused_dir.path(),
        &OfferTruceRequest {
            rival_id: "ai-org-2".to_owned(),
        },
    )
    .expect_err("cooldown")
    .to_string();
    assert!(
        error.contains("recently") || error.contains("hostile"),
        "{error}"
    );

    // Accepted: a strong player offering a gift to cautious Vesper is accepted.
    let dir = tempfile::tempdir().expect("temp dir");
    new_seeded_world(dir.path());
    fund(dir.path(), "wallet:char-1", 2_000_000);
    declare_war(
        dir.path(),
        &DeclareWarRequest {
            rival_id: "ai-org-1".to_owned(),
        },
    )
    .expect("declare war on vesper");
    hire_elites(dir.path());
    let wallet_before = balance(&save_of(dir.path()), "wallet:char-1");
    let accepted = offer_truce(
        dir.path(),
        &OfferTruceRequest {
            rival_id: "ai-org-1".to_owned(),
        },
    )
    .expect("truce offer");
    assert!(accepted.notice.accepted, "{}", accepted.notice.reason);
    assert_eq!(accepted.notice.gift_cents, WAR_TRUCE_GIFT_CENTS);
    assert_eq!(accepted.notice.truce_days_left, 15);
    assert_eq!(accepted.notice.cooldown_days_left, 10);
    assert_eq!(
        balance(&save_of(dir.path()), "wallet:char-1"),
        wallet_before - WAR_TRUCE_GIFT_CENTS
    );
    let dash = dashboard_of(dir.path());
    let vesper = rival(&dash, "ai-org-1");
    assert_eq!(vesper.war_state, "truce");
    assert_eq!(vesper.truce_days_left, 15);
    assert!(vesper.at_war);
    assert!(!vesper.can_offer_truce);
    assert!(vesper.war_state_label.contains("Truce"));
    let record = dash
        .territory
        .war_log
        .iter()
        .find(|record| record.kind == "truce")
        .expect("truce record");
    assert_eq!(record.outcome, "accepted");
    assert_eq!(record.cost_cents, WAR_TRUCE_GIFT_CENTS);

    // Truce stops attacks.
    let error = attack_district(
        dir.path(),
        &AttackDistrictRequest {
            district_id: "harbor_row".to_owned(),
        },
    )
    .expect_err("truce blocks attack")
    .to_string();
    assert!(error.contains("truce with Vesper Dockers"), "{error}");

    // A second offer while the truce holds is refused.
    let error = offer_truce(
        dir.path(),
        &OfferTruceRequest {
            rival_id: "ai-org-1".to_owned(),
        },
    )
    .expect_err("active truce")
    .to_string();
    assert!(error.contains("already active"), "{error}");

    // No rival raids during the truce.
    advance_ticks(dir.path(), 2 * TICKS_PER_DAY);
    let during = save_of(dir.path());
    assert!(
        !during
            .war_history
            .iter()
            .any(|record| record.attacker == "rival"),
        "no rival raid may land while a truce holds"
    );

    // The truce runs 15 days; the 10-day offer cooldown is already done by then.
    advance_ticks(dir.path(), 12 * TICKS_PER_DAY);
    let dash = dashboard_of(dir.path());
    let vesper = rival(&dash, "ai-org-1");
    assert_eq!(vesper.war_state, "truce");
    assert_eq!(vesper.truce_cooldown_days_left, 0);
    assert!(!vesper.can_offer_truce);
    let error = offer_truce(
        dir.path(),
        &OfferTruceRequest {
            rival_id: "ai-org-1".to_owned(),
        },
    )
    .expect_err("truce still active")
    .to_string();
    assert!(error.contains("already active"), "{error}");

    // After the 15-day truce ends the player can offer again.
    advance_ticks(dir.path(), 2 * TICKS_PER_DAY);
    let dash = dashboard_of(dir.path());
    assert_eq!(rival(&dash, "ai-org-1").war_state, "war");
    let again = offer_truce(
        dir.path(),
        &OfferTruceRequest {
            rival_id: "ai-org-1".to_owned(),
        },
    )
    .expect("offer again");
    assert!(again.notice.accepted, "{}", again.notice.reason);
}

#[test]
fn tribute_demand_pays_cash_refuses_poor_rivals_and_has_cooldown() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_seeded_world(dir.path());
    fund(dir.path(), "wallet:char-1", 2_000_000);
    hire_elites(dir.path());
    let wallet_before = balance(&save_of(dir.path()), "wallet:char-1");
    let rival_account = "org:ai-org-3";
    let rival_before = balance(&save_of(dir.path()), rival_account);
    let paid = demand_tribute(
        dir.path(),
        &DemandTributeRequest {
            rival_id: "ai-org-3".to_owned(),
        },
    )
    .expect("demand");
    assert!(paid.notice.accepted, "{}", paid.notice.reason);
    assert_eq!(paid.notice.amount_cents, WAR_TRIBUTE_CENTS);
    assert!(paid.notice.reason.contains("paid $2,500.00 in tribute"));
    assert!(paid.notice.reason.contains("Tribute score"));
    let after = save_of(dir.path());
    assert_eq!(
        balance(&after, "wallet:char-1"),
        wallet_before + WAR_TRIBUTE_CENTS
    );
    assert_eq!(
        balance(&after, rival_account),
        rival_before - WAR_TRIBUTE_CENTS
    );
    let dash = dashboard_of(dir.path());
    let record = dash
        .territory
        .war_log
        .iter()
        .find(|record| record.kind == "tribute")
        .expect("tribute record");
    assert_eq!(record.outcome, "accepted");
    assert_eq!(record.cost_cents, WAR_TRIBUTE_CENTS);
    assert!(record.cost_display.contains("received"));
    assert!(
        after
            .activity
            .iter()
            .any(|entry| entry.title == "Tribute paid")
    );

    // Cooldown blocks a second demand for 7 days.
    let error = demand_tribute(
        dir.path(),
        &DemandTributeRequest {
            rival_id: "ai-org-3".to_owned(),
        },
    )
    .expect_err("cooldown")
    .to_string();
    assert!(
        error.contains("recently") && error.contains("7 days"),
        "{error}"
    );
    advance_ticks(dir.path(), 7 * TICKS_PER_DAY);
    let again = demand_tribute(
        dir.path(),
        &DemandTributeRequest {
            rival_id: "ai-org-3".to_owned(),
        },
    )
    .expect("after cooldown");
    assert_eq!(again.notice.action, "tribute");

    // A rival that cannot pay is refused and pays nothing.
    // Clear the cooldown from the previous demand, then drain the rival so it
    // cannot pay the next demand.
    advance_ticks(dir.path(), 7 * TICKS_PER_DAY);
    drain_account(dir.path(), rival_account, 100_000);
    let wallet_before = balance(&save_of(dir.path()), "wallet:char-1");
    let refused = demand_tribute(
        dir.path(),
        &DemandTributeRequest {
            rival_id: "ai-org-3".to_owned(),
        },
    )
    .expect("refusal is a result, not an error");
    assert!(!refused.notice.accepted);
    assert_eq!(refused.notice.amount_cents, 0);
    assert!(refused.notice.reason.contains("cannot pay"));
    assert_eq!(
        balance(&save_of(dir.path()), "wallet:char-1"),
        wallet_before,
        "refused tribute moves no cash"
    );
    let dash = dashboard_of(dir.path());
    let last = dash
        .territory
        .war_log
        .iter()
        .find(|record| record.kind == "tribute")
        .expect("latest tribute record");
    assert_eq!(last.outcome, "rejected");
}

#[test]
fn save_version_10_migrates_v9_guards_and_round_trips_war_state() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_seeded_world(dir.path());
    // Build a v9-shaped save: guard counts, no officers, no war state.
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    loaded
        .save
        .guard_posts
        .insert("lantern_quarter".to_owned(), 2);
    loaded.save.guard_officers.clear();
    loaded.save.guard_counter = 0;
    loaded.save.war_states.clear();
    loaded.save.war_history.clear();
    loaded.save.last_player_raid_tick = None;
    loaded.save.payload_version = 9;
    let full = serde_json::to_string(&loaded.save).expect("serialize");
    let index = full
        .find(",\"guardOfficers\":")
        .expect("guardOfficers marker");
    let legacy_text = format!("{}}}", &full[..index]);
    let legacy_hash = hash_bytes(legacy_text.as_bytes()).to_hex();
    let payload: serde_json::Value = serde_json::from_str(&legacy_text).expect("legacy value");

    let legacy_dir = tempfile::tempdir().expect("temp dir");
    new_world(legacy_dir.path());
    {
        let store = WorldStore::open(&world_path(legacy_dir.path())).expect("open store");
        let envelope = SaveEnvelope {
            format: SAVE_MAGIC.to_owned(),
            format_version: SAVE_FORMAT_VERSION,
            rules_version: loaded.save.rules_version,
            content_version: loaded.save.content_version.clone(),
            content_hash: loaded.save.content_hash.clone(),
            created_utc_ms: loaded.save.created_utc_ms,
            payload,
        };
        store
            .put_save("current", &envelope)
            .expect("put legacy save");
        store
            .set_meta("state_hash", &legacy_hash)
            .expect("set hash");
    }
    let migrated = load_world(legacy_dir.path())
        .expect("v9 loads")
        .expect("world exists");
    assert_eq!(migrated.save.payload_version, 11);
    assert_eq!(migrated.save.guard_officers.len(), 2);
    assert!(
        migrated
            .save
            .guard_officers
            .iter()
            .all(|officer| officer.district_id == "lantern_quarter" && officer.tier == 1)
    );
    assert_eq!(migrated.save.guard_posts.get("lantern_quarter"), Some(&2));
    assert_eq!(migrated.save.war_states.len(), 5);
    assert!(migrated.save.war_states.iter().all(|war| !war.war_declared));

    // Round trip keeps named officers, war state and war record.
    let loaded = migrated;
    {
        let conn = loaded.store.connection().expect("conn");
        let tick = loaded.save.tick;
        let _ = conn;
        let declared = {
            // Use the public action to create war state and history, then persist.
            drop(loaded);
            let funded = tempfile::tempdir().expect("temp dir");
            let _ = funded;
            tick
        };
        let _ = declared;
    }
    // Re-open and mutate via public actions on a fresh funded copy.
    let funded = legacy_dir.path();
    fund(funded, "wallet:char-1", 2_000_000);
    declare_war(
        funded,
        &DeclareWarRequest {
            rival_id: "ai-org-2".to_owned(),
        },
    )
    .expect("declare war");
    hire_guard(
        funded,
        &HireGuardRequest {
            district_id: "lantern_quarter".to_owned(),
            tier: Some(2),
        },
    )
    .expect("hire veteran");
    attack_district(
        funded,
        &AttackDistrictRequest {
            district_id: "old_town_row".to_owned(),
        },
    )
    .expect("attack");
    let saved = save_of(funded);
    assert_eq!(saved.payload_version, 11);
    assert_eq!(saved.guard_officers.len(), 3);
    assert!(saved.guard_officers.iter().any(|officer| officer.tier == 2));
    assert!(saved.war_history.len() >= 2);
    assert!(saved.last_player_raid_tick.is_some());
    let reloaded = load_world(funded).expect("reload").expect("world");
    assert_eq!(reloaded.save, saved);
    assert_eq!(
        reloaded.load.state_hash,
        me_core::hash_canonical(&saved).unwrap().to_hex()
    );
}
