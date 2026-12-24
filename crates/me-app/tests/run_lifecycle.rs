//! Phase 14 run lifecycle: Boss of the City and stretch milestones, rival
//! race, collapse, jail loss, hold streaks, score and rank on losses, legacy,
//! new game, save v12 migration and three 60-day scripted balance runs.

use std::path::Path;

use me_app::ledger_ops::{
    INCOME_SOURCE, TransferRequest, balance_or_zero, ensure_income_source, post_transfer,
};
use me_app::{
    AttackDistrictRequest, CelebrationRequest, ClaimDistrictRequest, CollectIncomeRequest,
    CreateWorldRequest, DashboardState, DashboardView, DeclareWarRequest, DemandTributeRequest,
    HireGuardRequest, NewGameRequest, OfferTruceRequest, PoliceEmptyRequest, PoliceRecordSave,
    StartJobRequest, WarRecordSave, WorldSave, acknowledge_celebration, advance_world,
    attack_district, bribe_official, claim_district, collect_income, create_solo_world,
    declare_war, demand_tribute, get_dashboard, hire_guard, hire_lawyer, lay_low, load_world,
    new_game, offer_truce, persist_world, serve_jail_day, start_job, world_path,
};
use me_content::catalogue::{
    COLLAPSE_CASH_CENTS, HOLD_DAYS_TO_WIN, JAIL_LOSS_DAYS, LAWYER_RETAINER_BASE_CENTS,
    LAWYER_RETAINER_NOTORIETY_CENTS, LAWYER_RETAINER_RANK_CENTS, STRETCH_CONTROL_BPS,
    STRETCH_HOLD_DAYS,
};
use me_core::hash_bytes;
use me_core::time::{TICK_MS, TICKS_PER_DAY, Tick, day_of};
use me_store::{SAVE_FORMAT_VERSION, SAVE_MAGIC, SaveEnvelope, WorldStore};

const FIXED_TICK: u64 = 20_000 * TICKS_PER_DAY + TICKS_PER_DAY / 2;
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
    let mut loaded = load_world(dir).expect("load").expect("world");
    loaded.save.seed = SEED;
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist seed");
}

fn save_of(dir: &Path) -> WorldSave {
    load_world(dir).expect("load").expect("world").save
}

fn wallet(save: &WorldSave) -> i64 {
    balance_or_zero(&save.ledger, &save.character.cash_account)
}

fn dashboard_of(dir: &Path) -> DashboardView {
    let DashboardState::Ready { dashboard, .. } = get_dashboard(dir).expect("dashboard") else {
        panic!("ready dashboard");
    };
    *dashboard
}

fn pin_clock(dir: &Path, tick: u64, setup: impl FnOnce(&mut WorldSave)) -> WorldSave {
    let mut loaded = load_world(dir).expect("load").expect("world");
    let mut save = loaded.save;
    save.tick = tick;
    save.now_ms = tick * TICK_MS;
    save.max_seen_ms = tick * TICK_MS;
    setup(&mut save);
    persist_world(&mut loaded.store, &mut save, dir).expect("persist pinned world");
    me_app::set_engine_clock_ms(Some(tick * TICK_MS));
    save
}

fn advance_ticks(dir: &Path, ticks: u64) {
    let mut loaded = load_world(dir).expect("load").expect("world");
    let target = loaded.save.tick + ticks;
    while loaded.save.tick < target {
        let before = loaded.save.tick;
        let next = (loaded.save.tick + 400).min(target);
        advance_world(&loaded.store, &mut loaded.save, next * TICK_MS).expect("advance");
        if loaded.save.tick == before {
            break; // a finished run is frozen
        }
    }
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist advance");
    me_app::set_engine_clock_ms(Some(target * TICK_MS));
}

fn advance_days(dir: &Path, days: u64) {
    advance_ticks(dir, days * TICKS_PER_DAY);
}

fn grant_wallet(dir: &Path, cents: i64) {
    let mut loaded = load_world(dir).expect("load").expect("world");
    let tick = loaded.save.tick;
    let wallet = loaded.save.character.cash_account.clone();
    let actor = loaded.save.character.id.clone();
    {
        let conn = loaded.store.connection().expect("conn");
        ensure_income_source(&mut loaded.save.ledger, conn).expect("income source");
        let tx_id = format!("test-grant-{tick}-{cents}");
        post_transfer(
            &mut loaded.save.ledger,
            conn,
            &TransferRequest {
                tx_id: &tx_id,
                key: &tx_id,
                from: INCOME_SOURCE,
                to: &wallet,
                cents,
                kind: "test_grant",
                memo: "test grant",
                tick,
                created_utc_ms: tick * TICK_MS,
                actor_id: &actor,
            },
        )
        .expect("grant");
    }
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist grant");
}

fn grant_rival(dir: &Path, rival_id: &str, cents: i64) {
    let mut loaded = load_world(dir).expect("load").expect("world");
    let tick = loaded.save.tick;
    let account = format!("org:{rival_id}");
    let actor = loaded.save.character.id.clone();
    {
        let conn = loaded.store.connection().expect("conn");
        ensure_income_source(&mut loaded.save.ledger, conn).expect("income source");
        let tx_id = format!("test-rival-grant-{rival_id}-{tick}-{cents}");
        post_transfer(
            &mut loaded.save.ledger,
            conn,
            &TransferRequest {
                tx_id: &tx_id,
                key: &tx_id,
                from: INCOME_SOURCE,
                to: &account,
                cents,
                kind: "test_grant",
                memo: "test rival grant",
                tick,
                created_utc_ms: tick * TICK_MS,
                actor_id: &actor,
            },
        )
        .expect("grant rival");
    }
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist rival grant");
}

fn disarm_rivals(save: &mut WorldSave) {
    let org_id = save.organization.as_ref().map(|o| o.id.clone());
    save.businesses.retain(|b| {
        (b.owner_type == "character" && b.owner_id == save.character.id)
            || (b.owner_type == "org" && Some(b.owner_id.clone()) == org_id)
            || b.owner_type != "org"
    });
    let rivals: Vec<String> = save
        .ai_organizations
        .iter()
        .map(|ai| ai.id.clone())
        .collect();
    for rival_id in rivals {
        let account = format!("org:{rival_id}");
        let have = balance_or_zero(&save.ledger, &account);
        if have > 0 {
            save.ledger
                .transfer(
                    format!("test-disarm-{rival_id}-{}", save.tick),
                    format!("test-disarm-key-{rival_id}-{}", save.tick),
                    account.as_str(),
                    INCOME_SOURCE,
                    me_core::MoneyCents::from_cents(have),
                )
                .expect("disarm rival");
        }
    }
}

fn set_player_districts(save: &mut WorldSave, count: usize) {
    let org_id = save
        .organization
        .as_ref()
        .map(|o| o.id.clone())
        .expect("org");
    let org_name = save
        .organization
        .as_ref()
        .map(|o| o.name.clone())
        .expect("org");
    for (index, district) in save.districts.iter_mut().enumerate() {
        if index < count {
            district.controller_type = "org".to_owned();
            district.controller_org_id = Some(org_id.clone());
            district.controller_name = org_name.clone();
            district.control_bps = 10_000;
        } else if district.controller_type == "org" {
            district.controller_type = "none".to_owned();
            district.controller_org_id = None;
            district.controller_name = "Unclaimed".to_owned();
            district.control_bps = 0;
        }
    }
}

fn set_rival_districts(save: &mut WorldSave, rival_id: &str, count: usize) {
    let rival_name = save
        .ai_organizations
        .iter()
        .find(|ai| ai.id == rival_id)
        .map(|ai| ai.name.clone())
        .expect("rival");
    let mut given = 0usize;
    for district in save.districts.iter_mut() {
        if given < count && district.controller_type != "org" {
            district.controller_type = "ai".to_owned();
            district.controller_org_id = Some(rival_id.to_owned());
            district.controller_name = rival_name.clone();
            district.control_bps = 10_000;
            given += 1;
        }
    }
}

fn clear_player_assets(save: &mut WorldSave) {
    let org_id = save.organization.as_ref().map(|o| o.id.clone());
    save.businesses.retain(|b| {
        !((b.owner_type == "character" && b.owner_id == save.character.id)
            || (b.owner_type == "org" && Some(b.owner_id.clone()) == org_id))
    });
    for district in save.districts.iter_mut() {
        if district.controller_type == "org" {
            district.controller_type = "none".to_owned();
            district.controller_org_id = None;
            district.controller_name = "Unclaimed".to_owned();
            district.control_bps = 0;
        }
    }
}

// ---------------------------------------------------------------------------
// Boss of the City, stretch goal, rival victory, collapse and jail loss
// ---------------------------------------------------------------------------

#[test]
fn boss_of_city_is_a_milestone_and_play_continues() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    pin_clock(dir.path(), FIXED_TICK, |save| {
        set_player_districts(save, 9);
        disarm_rivals(save);
        save.player_hold_days = 0;
    });
    let before = dashboard_of(dir.path());
    assert_eq!(before.run.milestones.len(), 10);
    assert_eq!(before.run.hold_days_needed, 10);
    assert_eq!(before.run.stretch_hold_days_needed, 20);
    assert_eq!(before.run.stretch_target_bps, STRETCH_CONTROL_BPS);
    // Day 1..9: live progress climbs, run stays open, no Boss milestone yet.
    for day in 1..=9 {
        advance_days(dir.path(), 1);
        let dash = dashboard_of(dir.path());
        assert!(!dash.run.ended, "day {day} must not end the run");
        assert_eq!(dash.run.hold_days, day);
        assert_eq!(dash.run.hold_days_needed, 10);
        assert!(!dash.run.boss_city_done);
        assert!(
            dash.run
                .progress_line
                .contains(&format!("hold {day}/10 days")),
            "{}",
            dash.run.progress_line
        );
        assert_eq!(dash.run.city_control, 7_500);
    }
    let rep_before = save_of(dir.path()).character.reputation;
    let wallet_before = wallet(&save_of(dir.path()));
    // Day 10 earns Boss of the City. The run does not end.
    advance_days(dir.path(), 1);
    let save = save_of(dir.path());
    assert!(
        save.run_end.is_none(),
        "Boss of the City must not end the run"
    );
    assert!(
        save.legacy_runs.is_empty(),
        "no legacy record for a milestone"
    );
    let boss = save
        .milestones
        .iter()
        .find(|m| m.id == "boss_city")
        .expect("Boss of the City milestone");
    assert_eq!(boss.reward_cents, 10_000_000);
    assert_eq!(boss.reward_reputation, 25);
    assert_eq!(save.character.reputation, rep_before + 25);
    assert!(
        wallet(&save) >= wallet_before + 10_000_000 - 50_000,
        "Boss cash reward posted through the ledger"
    );
    assert_eq!(save.ledger.total_balance_cents(), 0);
    assert_eq!(save.pending_celebrations, vec!["boss_city".to_owned()]);
    let dash = dashboard_of(dir.path());
    assert!(!dash.run.ended);
    assert!(dash.run.end.is_none());
    assert!(dash.run.boss_city_done);
    assert!(dash.run.federal_task_force);
    assert!(
        dash.run
            .federal_task_force_line
            .contains("Federal task force open")
    );
    let card = dash.run.celebration.clone().expect("full-screen card");
    assert_eq!(card.id, "boss_city");
    assert!(card.eyebrow.contains("Boss of the City"));
    assert!(card.narrative.contains("Play") || card.narrative.contains("run goes on"));
    assert!(card.reward_label.contains("$100,000.00"));
    assert!(card.federal_line.is_some());
    assert!(!dash.run.stretch_done);
    assert!(
        dash.run
            .milestones
            .iter()
            .any(|m| m.id == "city_sovereign" && !m.completed && m.order == 10),
        "stretch goal is the final ordered milestone"
    );
    // Acknowledge the card through the real command; play continues.
    let tick_before = save.tick;
    let state = acknowledge_celebration(
        dir.path(),
        &CelebrationRequest {
            milestone_id: Some("boss_city".to_owned()),
        },
    )
    .expect("acknowledge");
    let DashboardState::Ready { dashboard, .. } = state else {
        panic!("ready");
    };
    assert!(dashboard.run.celebration.is_none());
    assert!(dashboard.run.federal_task_force);
    assert!(!dashboard.run.ended);
    advance_days(dir.path(), 3);
    let save = save_of(dir.path());
    assert!(save.run_end.is_none());
    assert_eq!(save.tick, tick_before + 3 * TICKS_PER_DAY);
    assert!(save.legacy_runs.is_empty());
    let dash = dashboard_of(dir.path());
    assert!(
        dash.run
            .stretch_progress_line
            .contains("/ 90.0%, hold 0/20 days"),
        "stretch progress is live: {}",
        dash.run.stretch_progress_line
    );
    // No end screen until a real loss.
    assert!(dash.run.end.is_none());
}

#[test]
fn stretch_goal_needs_ninety_percent_for_twenty_days_and_shows_a_card() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    pin_clock(dir.path(), FIXED_TICK, |save| {
        set_player_districts(save, 11);
        disarm_rivals(save);
        save.player_hold_days = 0;
        save.stretch_hold_days = 0;
    });
    assert_eq!(dashboard_of(dir.path()).run.city_control, 9_166);
    advance_days(dir.path(), 9);
    let dash = dashboard_of(dir.path());
    assert!(!dash.run.ended);
    assert_eq!(dash.run.stretch_hold_days, 9);
    assert!(!dash.run.stretch_done);
    assert!(dash.run.stretch_progress_line.contains("hold 9/20 days"));
    // Boss of the City lands on day 10, stretch is still 10 days away.
    advance_days(dir.path(), 1);
    let dash = dashboard_of(dir.path());
    assert!(dash.run.boss_city_done);
    assert!(!dash.run.stretch_done);
    assert!(!dash.run.ended);
    assert!(
        dash.run
            .celebration
            .as_ref()
            .is_some_and(|c| c.id == "boss_city")
    );
    advance_days(dir.path(), 9);
    assert!(!dashboard_of(dir.path()).run.stretch_done);
    let rep_before = save_of(dir.path()).character.reputation;
    let wallet_before = wallet(&save_of(dir.path()));
    // Day 20 of the stretch hold earns City Sovereign. Play still continues.
    advance_days(dir.path(), 1);
    let save = save_of(dir.path());
    assert!(save.run_end.is_none());
    assert!(save.legacy_runs.is_empty());
    let stretch = save
        .milestones
        .iter()
        .find(|m| m.id == "city_sovereign")
        .expect("stretch milestone");
    assert_eq!(stretch.reward_cents, 25_000_000);
    assert_eq!(stretch.reward_reputation, 50);
    assert_eq!(save.character.reputation, rep_before + 50);
    assert!(wallet(&save) >= wallet_before + 25_000_000 - 50_000);
    assert_eq!(
        save.pending_celebrations,
        vec!["boss_city".to_owned(), "city_sovereign".to_owned()]
    );
    let dash = dashboard_of(dir.path());
    assert!(dash.run.stretch_done);
    assert!(
        dash.run
            .celebration
            .as_ref()
            .is_some_and(|c| c.id == "boss_city")
    );
    // Acknowledge both; the second card is the stretch card.
    let _ = acknowledge_celebration(dir.path(), &CelebrationRequest::default()).expect("ack 1");
    let dash = dashboard_of(dir.path());
    assert!(
        dash.run
            .celebration
            .as_ref()
            .is_some_and(|c| c.id == "city_sovereign")
    );
    let _ = acknowledge_celebration(dir.path(), &CelebrationRequest::default()).expect("ack 2");
    let dash = dashboard_of(dir.path());
    assert!(dash.run.celebration.is_none());
    assert!(!dash.run.ended);
}

#[test]
fn boss_earned_lets_rivals_claim_player_districts_again() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    pin_clock(dir.path(), FIXED_TICK, |save| {
        set_player_districts(save, 9);
        set_rival_districts(save, "ai-org-1", 3);
        save.player_hold_days = 0;
        save.stretch_hold_days = 0;
    });
    grant_rival(dir.path(), "ai-org-1", 500_000_000);
    // Before Boss of the City, an unpressed rival skips player districts at 70%.
    advance_days(dir.path(), 6);
    let save = save_of(dir.path());
    assert!(!save.milestones.iter().any(|m| m.id == "boss_city"));
    assert_eq!(
        save.districts
            .iter()
            .filter(|d| d.controller_type == "org")
            .count(),
        9,
        "claim immunity protects the hold before Boss of the City"
    );
    // Day 10 earns Boss of the City. From then on rivals can claim player land.
    advance_days(dir.path(), 4);
    let save = save_of(dir.path());
    assert!(save.milestones.iter().any(|m| m.id == "boss_city"));
    assert!(save.run_end.is_none());
    let history_before = save.district_history.len();
    let mut contested = false;
    for _ in 0..12 {
        advance_days(dir.path(), 1);
        let save = save_of(dir.path());
        let owned = save
            .districts
            .iter()
            .filter(|d| d.controller_type == "org")
            .count();
        if owned < 9 || save.district_history.len() > history_before {
            contested = true;
            break;
        }
    }
    assert!(
        contested,
        "after Boss of the City a funded rival must claim a player district"
    );
}

#[test]
fn hold_streak_resets_when_control_drops_below_seventy_percent() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    pin_clock(dir.path(), FIXED_TICK, |save| {
        set_player_districts(save, 9);
        disarm_rivals(save);
        save.player_hold_days = 0;
    });
    advance_days(dir.path(), 4);
    assert_eq!(dashboard_of(dir.path()).run.hold_days, 4);
    // Drop one district: control is 8/12 = 66.6%, below 70%.
    pin_clock(dir.path(), save_of(dir.path()).tick, |save| {
        set_player_districts(save, 8);
        disarm_rivals(save);
    });
    advance_days(dir.path(), 1);
    let dash = dashboard_of(dir.path());
    assert_eq!(dash.run.hold_days, 0, "streak must reset");
    assert_eq!(dash.run.city_control, 6_666);
    assert!(!dash.run.ended);
    // Go back to 9 districts and hold 9 days: no Boss milestone yet.
    pin_clock(dir.path(), save_of(dir.path()).tick, |save| {
        set_player_districts(save, 9);
        disarm_rivals(save);
    });
    advance_days(dir.path(), 9);
    let dash = dashboard_of(dir.path());
    assert!(!dash.run.ended);
    assert!(!dash.run.boss_city_done);
    assert_eq!(dash.run.hold_days, 9);
    // The 10th day earns Boss of the City and the run stays open.
    advance_days(dir.path(), 1);
    let dash = dashboard_of(dir.path());
    assert!(!dash.run.ended);
    assert!(dash.run.boss_city_done);
    assert!(dash.run.celebration.is_some());
    assert_eq!(
        dashboard_of(dir.path()).run.hold_days,
        HOLD_DAYS_TO_WIN as u32
    );
}

#[test]
fn rival_wins_after_holding_seventy_percent_for_ten_days_and_is_visible_ahead() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    pin_clock(dir.path(), FIXED_TICK, |save| {
        set_rival_districts(save, "ai-org-1", 9);
        disarm_rivals(save);
        save.player_hold_days = 0;
    });
    let dash = dashboard_of(dir.path());
    assert!(dash.run.rival_near_finish);
    assert_eq!(dash.run.rival_leader_id.as_deref(), Some("ai-org-1"));
    assert_eq!(dash.run.rival_leader_bps, 7_500);
    assert!(
        dash.run.rival_race_line.contains("Vesper Dockers"),
        "{}",
        dash.run.rival_race_line
    );
    assert!(dash.run.rival_race_line.contains("closest"));
    assert!(dash.run.rivals[0].close);
    advance_days(dir.path(), 1);
    let dash = dashboard_of(dir.path());
    assert_eq!(dash.run.rival_leader_hold_days, 1);
    assert_eq!(dash.run.rival_leader_days_left, 9);
    assert!(dash.run.rival_race_line.contains("9 more days"));
    advance_days(dir.path(), 8);
    let dash = dashboard_of(dir.path());
    assert_eq!(dash.run.rival_leader_hold_days, 9);
    assert!(!dash.run.ended, "rival is one day from the finish");
    assert!(dash.run.rival_race_line.contains("1 more day"));
    advance_days(dir.path(), 1);
    let save = save_of(dir.path());
    let end = save.run_end.clone().expect("run ended");
    assert_eq!(end.result, "loss");
    assert_eq!(end.reason, "rival_victory");
    assert!(end.title.contains("takes the city"), "{}", end.title);
    assert!(end.narrative.contains("10 days"), "{}", end.narrative);
    assert_eq!(save.legacy_runs.last().expect("legacy").result, "loss");
}

#[test]
fn collapse_loss_needs_ten_days_with_no_businesses_no_districts_and_low_cash() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    pin_clock(dir.path(), FIXED_TICK, |save| {
        clear_player_assets(save);
        let wallet = save.character.cash_account.clone();
        let have = balance_or_zero(&save.ledger, &wallet);
        let keep = COLLAPSE_CASH_CENTS - 10_000;
        if have > keep {
            save.ledger
                .transfer(
                    "test-drain-collapse",
                    "test-drain-collapse-key",
                    wallet.as_str(),
                    INCOME_SOURCE,
                    me_core::MoneyCents::from_cents(have - keep),
                )
                .expect("drain");
        }
        save.businesses.clear();
        save.player_hold_days = 0;
    });
    let dash = dashboard_of(dir.path());
    assert!(dash.run.collapse_active);
    assert!(dash.run.collapse_line.contains("Collapse warning"));
    advance_days(dir.path(), 9);
    let dash = dashboard_of(dir.path());
    assert!(!dash.run.ended, "nine days is not a collapse yet");
    assert_eq!(dash.run.collapse_days, 9);
    advance_days(dir.path(), 1);
    let save = save_of(dir.path());
    let end = save.run_end.expect("collapse end");
    assert_eq!(end.result, "loss");
    assert_eq!(end.reason, "collapse");
    assert!(
        end.narrative.contains("no businesses, no districts"),
        "{}",
        end.narrative
    );
}

#[test]
fn collapse_streak_resets_when_cash_recovers() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    pin_clock(dir.path(), FIXED_TICK, |save| {
        clear_player_assets(save);
        save.businesses.clear();
        let wallet = save.character.cash_account.clone();
        let have = balance_or_zero(&save.ledger, &wallet);
        let keep = COLLAPSE_CASH_CENTS - 10_000;
        if have > keep {
            save.ledger
                .transfer(
                    "test-drain-reset",
                    "test-drain-reset-key",
                    wallet.as_str(),
                    INCOME_SOURCE,
                    me_core::MoneyCents::from_cents(have - keep),
                )
                .expect("drain reset");
        }
    });
    advance_days(dir.path(), 5);
    assert_eq!(dashboard_of(dir.path()).run.collapse_days, 5);
    grant_wallet(dir.path(), 1_000_000);
    advance_days(dir.path(), 1);
    let dash = dashboard_of(dir.path());
    assert_eq!(dash.run.collapse_days, 0);
    assert!(!dash.run.collapse_active);
    assert!(!dash.run.ended);
}

#[test]
fn thirty_days_served_in_jail_ends_the_run_as_a_loss() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let tick = FIXED_TICK;
    pin_clock(dir.path(), tick, |save| {
        save.character.jail_until_tick = tick + (JAIL_LOSS_DAYS + 2) * TICKS_PER_DAY;
    });
    // Serving days through the real jail action advances the world.
    let mut dashboard = dashboard_of(dir.path());
    let mut served = 0;
    while !dashboard.run.ended && served < 40 {
        let _ = serve_jail_day(dir.path(), &PoliceEmptyRequest {});
        served += 1;
        dashboard = dashboard_of(dir.path());
    }
    assert_eq!(served, 30, "loss lands on the 30th served day");
    let save = save_of(dir.path());
    let end = save.run_end.expect("jail end");
    assert_eq!(end.result, "loss");
    assert_eq!(end.reason, "jail");
    assert!(
        end.narrative.contains("served 30 days in jail"),
        "{}",
        end.narrative
    );
    assert_eq!(save.jail_days_served, 30);
    assert!(
        dashboard.run.jail_days_needed == 30,
        "jail counter is shown on the Empire screen"
    );
}

// ---------------------------------------------------------------------------
// Milestones, score and rank
// ---------------------------------------------------------------------------

#[test]
fn milestones_check_real_state_and_pay_cash_or_reputation_once() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let before = dashboard_of(dir.path());
    assert_eq!(before.run.milestones.len(), 10);
    assert_eq!(
        before.run.next_milestones.len(),
        2,
        "Empire shows the next two"
    );
    assert_eq!(before.run.milestones[0].id, "first_business");
    assert_eq!(before.run.milestones[1].id, "first_district");
    // First two milestones complete at the first day boundary (starting front).
    advance_days(dir.path(), 1);
    let dash = dashboard_of(dir.path());
    let done: Vec<&str> = dash
        .run
        .milestones
        .iter()
        .filter(|m| m.completed)
        .map(|m| m.id.as_str())
        .collect();
    assert!(done.contains(&"first_business"));
    assert!(done.contains(&"first_district"));
    let save = save_of(dir.path());
    assert!(save.milestones.iter().any(|m| m.id == "first_business"));
    assert_eq!(
        save.character.reputation, 2,
        "first two milestones pay reputation"
    );

    // First million pays $25,000.00.
    let wallet_before = wallet(&save);
    grant_wallet(dir.path(), 100_000_000);
    advance_days(dir.path(), 1);
    let save = save_of(dir.path());
    let million = save
        .milestones
        .iter()
        .find(|m| m.id == "first_million")
        .expect("first million done");
    assert_eq!(million.reward_cents, 2_500_000);
    assert!(
        wallet(&save) >= wallet_before + 100_000_000 + 2_500_000 - 20_000,
        "cash reward posted through the ledger"
    );
    assert_eq!(save.ledger.total_balance_cents(), 0);

    // War take, crackdown survival and truce are read from real records.
    pin_clock(dir.path(), save_of(dir.path()).tick, |save| {
        save.war_history.push(WarRecordSave {
            rival_id: "ai-org-2".to_owned(),
            rival_name: "Crimson Court".to_owned(),
            district_id: "old_town_row".to_owned(),
            district_name: "Old Town Row".to_owned(),
            at_tick: save.tick,
            attacker: "player".to_owned(),
            kind: "attack".to_owned(),
            outcome: "taken".to_owned(),
            attack_score: 80,
            defense_score: 20,
            cost_cents: 250_000,
            cost_label: "$2,500.00 paid".to_owned(),
            reason: "test".to_owned(),
        });
        save.war_history.push(WarRecordSave {
            rival_id: "ai-org-3".to_owned(),
            rival_name: "Ironworks Combine".to_owned(),
            district_id: String::new(),
            district_name: String::new(),
            at_tick: save.tick,
            attacker: "player".to_owned(),
            kind: "truce".to_owned(),
            outcome: "accepted".to_owned(),
            attack_score: 50,
            defense_score: 40,
            cost_cents: 300_000,
            cost_label: "$3,000.00 paid".to_owned(),
            reason: "test".to_owned(),
        });
        save.police_log.push(PoliceRecordSave {
            at_tick: save.tick,
            district_id: "lantern_quarter".to_owned(),
            district_name: "Lantern Quarter".to_owned(),
            kind: "raid".to_owned(),
            title: "Police raid: business shut down".to_owned(),
            message: "test".to_owned(),
            outcome: "business_shutdown".to_owned(),
            cost_cents: 0,
            cost_label: "No cash".to_owned(),
        });
        save.clean_days = 29;
    });
    let rep_before = save_of(dir.path()).character.reputation;
    let cash_before = wallet(&save_of(dir.path()));
    advance_days(dir.path(), 1);
    let save = save_of(dir.path());
    for id in ["war_take", "survive_crackdown", "truce", "clean_30"] {
        assert!(
            save.milestones.iter().any(|m| m.id == id),
            "milestone {id} should complete"
        );
    }
    assert_eq!(save.character.reputation, rep_before + 10);
    assert!(
        wallet(&save) >= cash_before + 500_000 - 30_000,
        "clean_30 and crackdown cash rewards posted"
    );
    let count_before = save.milestones.len();
    advance_days(dir.path(), 1);
    assert_eq!(
        save_of(dir.path()).milestones.len(),
        count_before,
        "milestones pay only once"
    );
    assert!(save.ledger.total_balance_cents() == 0);

    // Control milestones: 40% pays on reach; Boss of the City needs the full
    // 10-day hold; City Sovereign needs 90% for 20 days.
    pin_clock(dir.path(), save_of(dir.path()).tick, |save| {
        set_player_districts(save, 5);
        disarm_rivals(save);
        save.player_hold_days = 0;
        save.stretch_hold_days = 0;
    });
    advance_days(dir.path(), 1);
    let save = save_of(dir.path());
    assert!(save.milestones.iter().any(|m| m.id == "control_40"));
    assert!(!save.milestones.iter().any(|m| m.id == "boss_city"));
    pin_clock(dir.path(), save.tick, |save| {
        set_player_districts(save, 9);
        disarm_rivals(save);
        save.player_hold_days = 0;
        save.stretch_hold_days = 0;
    });
    advance_days(dir.path(), 9);
    let save = save_of(dir.path());
    assert!(
        !save.milestones.iter().any(|m| m.id == "boss_city"),
        "nine days is not Boss of the City yet"
    );
    advance_days(dir.path(), 1);
    let save = save_of(dir.path());
    let boss = save
        .milestones
        .iter()
        .find(|m| m.id == "boss_city")
        .expect("Boss of the City done");
    assert_eq!(boss.reward_cents, 10_000_000);
    assert_eq!(boss.reward_reputation, 25);
    assert!(
        save.run_end.is_none(),
        "Boss of the City is not a loss or an end"
    );
    assert!(
        save.pending_celebrations.iter().any(|id| id == "boss_city"),
        "celebration card queued"
    );
    let dash = dashboard_of(dir.path());
    assert!(
        dash.run
            .next_milestones
            .iter()
            .any(|m| m.id == "city_sovereign"),
        "stretch goal is the next milestone"
    );
    // 90% for 20 days completes the stretch goal; the run still continues.
    pin_clock(dir.path(), save.tick, |save| {
        set_player_districts(save, 11);
        disarm_rivals(save);
        save.stretch_hold_days = 0;
    });
    advance_days(dir.path(), STRETCH_HOLD_DAYS - 1);
    assert!(
        !save_of(dir.path())
            .milestones
            .iter()
            .any(|m| m.id == "city_sovereign")
    );
    advance_days(dir.path(), 1);
    let save = save_of(dir.path());
    let stretch = save
        .milestones
        .iter()
        .find(|m| m.id == "city_sovereign")
        .expect("stretch goal done");
    assert_eq!(stretch.reward_cents, 25_000_000);
    assert_eq!(stretch.reward_reputation, 50);
    assert!(save.run_end.is_none());
    let dash = dashboard_of(dir.path());
    assert!(
        dash.run.next_milestones.is_empty(),
        "all milestones complete"
    );
    assert!(dash.run.stretch_hold_days_needed == STRETCH_HOLD_DAYS as u32);
}

#[test]
fn score_uses_real_numbers_and_maps_to_a_rank_title_on_losses() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    pin_clock(dir.path(), FIXED_TICK, |save| {
        set_player_districts(save, 3);
        set_rival_districts(save, "ai-org-1", 9);
        disarm_rivals(save);
        save.rival_hold_days.insert("ai-org-1".to_owned(), 9);
        save.player_hold_days = 0;
        save.notoriety = 30;
        save.arrests = 2;
        save.war_history.push(WarRecordSave {
            rival_id: "ai-org-2".to_owned(),
            rival_name: "Crimson Court".to_owned(),
            district_id: "old_town_row".to_owned(),
            district_name: "Old Town Row".to_owned(),
            at_tick: save.tick,
            attacker: "player".to_owned(),
            kind: "attack".to_owned(),
            outcome: "taken".to_owned(),
            attack_score: 80,
            defense_score: 20,
            cost_cents: 250_000,
            cost_label: "$2,500.00 paid".to_owned(),
            reason: "test".to_owned(),
        });
    });
    advance_days(dir.path(), 1);
    let save = save_of(dir.path());
    let end = save.run_end.expect("loss ends the run");
    assert_eq!(end.result, "loss");
    assert_eq!(end.reason, "rival_victory");
    let dash = dashboard_of(dir.path());
    let view = dash.run.end.expect("end view");
    let total: i32 = view.score_parts.iter().map(|p| p.points).sum();
    assert_eq!(end.score as i32, total.max(0));
    assert_eq!(end.score, view.score);
    assert!(
        view.score_parts
            .iter()
            .any(|p| p.label == "Arrests" && p.points == -80)
    );
    assert!(
        view.score_parts
            .iter()
            .any(|p| p.label == "Wars won" && p.points == 300)
    );
    assert!(
        view.score_parts
            .iter()
            .any(|p| p.label == "Days taken" && p.points > 0),
        "days survived score points on a loss"
    );
    let expected_rank = match end.score {
        8000.. => "City Legend",
        5000..=7999 => "Crime Lord",
        3000..=4999 => "Boss",
        1500..=2999 => "Made Man",
        _ => "Street Runner",
    };
    assert_eq!(end.rank, expected_rank);
    assert_eq!(
        view.key_numbers
            .iter()
            .find(|k| k.label == "Arrests")
            .map(|k| k.value.as_str()),
        Some("2")
    );
    assert_eq!(
        view.key_numbers
            .iter()
            .find(|k| k.label == "Wars won")
            .map(|k| k.value.as_str()),
        Some("1")
    );
}

// ---------------------------------------------------------------------------
// Legacy, new game, save migration
// ---------------------------------------------------------------------------

#[test]
fn legacy_persists_across_new_game_and_best_run_is_shown() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    pin_clock(dir.path(), FIXED_TICK, |save| {
        set_player_districts(save, 2);
        set_rival_districts(save, "ai-org-1", 9);
        disarm_rivals(save);
        save.rival_hold_days.insert("ai-org-1".to_owned(), 9);
        save.player_hold_days = 0;
    });
    advance_days(dir.path(), 1);
    let first_end = save_of(dir.path()).run_end.expect("first end");
    assert_eq!(first_end.result, "loss");
    assert!(first_end.score > 0);
    // New game on the same seed.
    let state = new_game(
        dir.path(),
        &NewGameRequest {
            same_seed: true,
            seed: None,
        },
    )
    .expect("new game same seed");
    let DashboardState::Ready { dashboard, .. } = state else {
        panic!("ready after new game");
    };
    assert!(!dashboard.run.ended, "new run is live");
    assert!(dashboard.run.end.is_none());
    assert_eq!(dashboard.run.legacy_runs.len(), 1);
    let best = dashboard.run.best_legacy.clone().expect("best legacy");
    assert_eq!(best.result, "loss");
    assert_eq!(best.result_label, "Loss");
    assert_eq!(best.seed, SEED);
    assert_eq!(best.score, first_end.score);
    assert_eq!(best.rank, first_end.rank);
    let fresh = save_of(dir.path());
    assert_eq!(fresh.seed, SEED, "same seed kept");
    assert!(fresh.run_end.is_none());
    assert_eq!(fresh.legacy_runs.len(), 1);
    assert_eq!(fresh.legacy_runs[0].score, first_end.score);
    assert_eq!(
        fresh
            .districts
            .iter()
            .filter(|d| d.controller_type == "org")
            .count(),
        1,
        "districts reset"
    );
    assert_eq!(wallet(&fresh), 2_500_000, "wallet reset to the start");

    // Second run: collapse quickly, then start with a new seed and keep both.
    pin_clock(dir.path(), fresh.tick, |save| {
        clear_player_assets(save);
        save.businesses.clear();
        let wallet_account = save.character.cash_account.clone();
        let have = balance_or_zero(&save.ledger, &wallet_account);
        let keep = COLLAPSE_CASH_CENTS - 10_000;
        if have > keep {
            save.ledger
                .transfer(
                    "test-legacy-drain",
                    "test-legacy-drain-key",
                    wallet_account.as_str(),
                    INCOME_SOURCE,
                    me_core::MoneyCents::from_cents(have - keep),
                )
                .expect("drain");
        }
        save.collapse_days = 9;
    });
    advance_days(dir.path(), 1);
    let second_end = save_of(dir.path()).run_end.expect("second end");
    assert_eq!(second_end.result, "loss");
    assert_eq!(second_end.reason, "collapse");
    assert!(second_end.score < first_end.score);
    let state = new_game(
        dir.path(),
        &NewGameRequest {
            same_seed: false,
            seed: None,
        },
    )
    .expect("new game new seed");
    let DashboardState::Ready { dashboard, .. } = state else {
        panic!("ready");
    };
    assert_eq!(dashboard.run.legacy_runs.len(), 2);
    assert_eq!(save_of(dir.path()).seed, SEED + 1, "new seed");
    let best = dashboard.run.best_legacy.expect("best");
    assert_eq!(best.result, "loss", "best run stays the higher score");
    assert_eq!(best.score, first_end.score);
    assert!(!dashboard.run.ended);
}

#[test]
fn save_v11_migrates_to_v12_with_defaults_and_round_trips() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let loaded = load_world(dir.path()).expect("load").expect("world");
    let mut legacy = loaded.save.clone();
    // Shape a v11 save: drop the fields added in v12 and mark version 11.
    legacy.payload_version = 11;
    legacy.run_end = None;
    legacy.player_hold_days = 0;
    legacy.rival_hold_days.clear();
    legacy.collapse_days = 0;
    legacy.jail_days_served = 0;
    legacy.clean_days = 0;
    legacy.milestones.clear();
    legacy.legacy_runs.clear();
    legacy.peak_city_control_bps = 0;
    legacy.stretch_hold_days = 0;
    legacy.pending_celebrations.clear();
    let full = serde_json::to_string(&legacy).expect("serialize");
    let index = full.find(",\"runEnd\":").expect("runEnd marker");
    let legacy_text = format!("{}}}", &full[..index]);
    let legacy_hash = hash_bytes(legacy_text.as_bytes()).to_hex();
    let payload: serde_json::Value = serde_json::from_str(&legacy_text).expect("legacy value");

    let legacy_dir = tempfile::tempdir().expect("legacy dir");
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
            .expect("set legacy hash");
    }
    let migrated = load_world(legacy_dir.path())
        .expect("v11 loads")
        .expect("world exists");
    assert_eq!(migrated.save.payload_version, 13);
    assert!(migrated.save.run_end.is_none());
    assert_eq!(migrated.save.player_hold_days, 0);
    assert!(migrated.save.rival_hold_days.is_empty());
    assert_eq!(migrated.save.collapse_days, 0);
    assert_eq!(migrated.save.jail_days_served, 0);
    assert!(migrated.save.milestones.is_empty());
    assert!(migrated.save.legacy_runs.is_empty());
    assert_eq!(migrated.save.stretch_hold_days, 0);
    assert!(migrated.save.pending_celebrations.is_empty());
    // Round-trip: persist and load keeps the hash and the state.
    let mut loaded = migrated;
    let hash_before = persist_world(&mut loaded.store, &mut loaded.save, legacy_dir.path())
        .expect("persist migrated");
    let reloaded = load_world(legacy_dir.path())
        .expect("reload")
        .expect("world");
    let hash_after = me_core::hash_canonical(&reloaded.save)
        .expect("hash")
        .to_hex();
    assert_eq!(reloaded.save.payload_version, 13);
    assert_eq!(hash_before, hash_after);
    assert_eq!(
        reloaded.save.character.cash_account,
        loaded.save.character.cash_account
    );
}

// ---------------------------------------------------------------------------
// Three 60-day scripted balance runs
// ---------------------------------------------------------------------------

fn run_fast_aggressive(dir: &Path) -> WorldSave {
    new_world(dir);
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
        if dashboard_of(dir).run.ended {
            break;
        }
        for business_id in ["biz-corner-bar", "biz-chop-shop"] {
            let _ = collect_income(
                dir,
                &CollectIncomeRequest {
                    target_kind: "business".to_owned(),
                    target_id: business_id.to_owned(),
                },
            );
        }
        let dash = dashboard_of(dir);
        for rival in &dash.territory.rivals {
            let _ = demand_tribute(
                dir,
                &DemandTributeRequest {
                    rival_id: rival.id.clone(),
                },
            );
        }
        let dash = dashboard_of(dir);
        let wallet = balance_or_zero(&save_of(dir).ledger, &wallet_account);
        // Buy unclaimed ground once the war chest has a safe reserve.
        let mut unclaimed: Vec<(i64, String)> = dash
            .territory
            .districts
            .iter()
            .filter(|d| !d.controlled_by_player && d.controller_rival_id.is_none())
            .map(|d| (d.claim_cost_cents, d.id.clone()))
            .collect();
        unclaimed.sort();
        if let Some((cost, id)) = unclaimed.first()
            && wallet >= cost + 900_000
        {
            let _ = claim_district(
                dir,
                &ClaimDistrictRequest {
                    district_id: id.clone(),
                },
            );
        }
        let dash = dashboard_of(dir);
        let wallet = balance_or_zero(&save_of(dir).ledger, &wallet_account);
        let war_target = dash
            .territory
            .rivals
            .iter()
            .filter(|rival| {
                rival.at_war && !rival.owned_district_ids.is_empty() && rival.truce_days_left == 0
            })
            .find(|_| wallet >= 250_000 + 40_000)
            .and_then(|rival| rival.owned_district_ids.first().cloned());
        if let Some(district_id) = war_target {
            let _ = attack_district(dir, &AttackDistrictRequest { district_id });
        } else {
            let next = targets.iter().find_map(|rival_id| {
                let rival = dashboard_of(dir)
                    .territory
                    .rivals
                    .into_iter()
                    .find(|r| r.id == *rival_id)?;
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
                let _ = attack_district(dir, &AttackDistrictRequest { district_id });
            }
        }
        let dash = dashboard_of(dir);
        let wallet = balance_or_zero(&save_of(dir).ledger, &wallet_account);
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
        advance_days(dir, 1);
    }
    save_of(dir)
}

fn run_careful(dir: &Path) -> (WorldSave, i64, i64, i64, i64) {
    new_world(dir);
    let mut income_collected = 0i64;
    let mut spent_lawyers = 0i64;
    let mut spent_bribes = 0i64;
    for _day in 0..60 {
        let dash = dashboard_of(dir);
        let save = save_of(dir);
        if dash.police.can_hire_lawyer
            && wallet(&save) >= dash.police.lawyer_cost_cents + 90_000
            && let Ok(result) = hire_lawyer(dir, &PoliceEmptyRequest {})
        {
            spent_lawyers += result.notice.cost_cents;
        }
        let dash = dashboard_of(dir);
        if let Some(inv) = dash.police.investigations.first() {
            if inv.can_bribe
                && wallet(&save_of(dir)) >= inv.bribe_cost_cents + 60_000
                && let Ok(result) = bribe_official(
                    dir,
                    &me_app::PoliceDistrictRequest {
                        district_id: inv.district_id.clone(),
                    },
                )
            {
                spent_bribes += result.notice.cost_cents;
            } else if dash.police.can_lay_low && lay_low(dir, &PoliceEmptyRequest {}).is_ok() {
            }
        }
        let dash = dashboard_of(dir);
        let save = save_of(dir);
        let heat = save
            .district_heat
            .get("lantern_quarter")
            .copied()
            .unwrap_or(0);
        if !dash.police.lay_low_active
            && !dash.police.jailed
            && heat < 300
            && wallet(&save) > 700_000
            && save.investigations.is_empty()
        {
            let _ = start_job(
                dir,
                &StartJobRequest {
                    crime_id: "pickpocket".to_owned(),
                    district_id: Some("lantern_quarter".to_owned()),
                },
            );
        }
        if let Ok(result) = collect_income(
            dir,
            &CollectIncomeRequest {
                target_kind: "business".to_owned(),
                target_id: "biz-corner-bar".to_owned(),
            },
        ) {
            income_collected += result.notice.collected_cents;
        }
        advance_days(dir, 1);
    }
    (
        save_of(dir),
        income_collected,
        spent_lawyers,
        spent_bribes,
        wallet(&save_of(dir)),
    )
}

fn run_losing_rival(dir: &Path) -> WorldSave {
    new_world(dir);
    // A runaway rival already holds 9 of 12 districts; the player idles.
    pin_clock(dir, FIXED_TICK, |save| {
        set_rival_districts(save, "ai-org-1", 9);
        save.rival_hold_days.insert("ai-org-1".to_owned(), 0);
        save.player_hold_days = 0;
    });
    for _day in 0..60 {
        if dashboard_of(dir).run.ended {
            break;
        }
        let _ = collect_income(
            dir,
            &CollectIncomeRequest {
                target_kind: "business".to_owned(),
                target_id: "biz-corner-bar".to_owned(),
            },
        );
        advance_days(dir, 1);
    }
    save_of(dir)
}

#[test]
fn three_sixty_day_reports_aggressive_boss_careful_profit_and_rival_loss() {
    // Aggressive run: reaches Boss of the City before day 60 and keeps going.
    let fast_dir = tempfile::tempdir().expect("fast dir");
    let fast = run_fast_aggressive(fast_dir.path());
    assert!(
        fast.run_end.is_none(),
        "Boss of the City must not end the aggressive run: {:?}",
        fast.run_end.as_ref().map(|e| e.reason.clone())
    );
    assert!(
        fast.legacy_runs.is_empty(),
        "no legacy record for a live run"
    );
    let boss = fast
        .milestones
        .iter()
        .find(|m| m.id == "boss_city")
        .expect("fast run earns Boss of the City");
    let start_day = day_of(Tick::from_ticks(fast.character.created_tick));
    let boss_day = day_of(Tick::from_ticks(boss.completed_tick)).saturating_sub(start_day);
    let boss_label_day = day_of(Tick::from_ticks(boss.completed_tick)) + 1;
    assert!(
        boss_day < 60,
        "Boss of the City lands before day 60: {boss_day}"
    );
    let final_day = day_of(Tick::from_ticks(fast.tick)).saturating_sub(start_day);
    let days_after_boss = final_day.saturating_sub(boss_day);
    assert!(
        days_after_boss > 0,
        "the aggressive run continues after Boss"
    );
    assert_eq!(boss.reward_cents, 10_000_000);
    assert_eq!(boss.reward_reputation, 25);
    assert!(
        fast.pending_celebrations.iter().any(|id| id == "boss_city"),
        "Boss celebration is waiting"
    );
    assert_eq!(fast.ledger.total_balance_cents(), 0);
    let fast_hash = me_core::hash_canonical(&fast).expect("hash").to_hex();
    let fast_dash = dashboard_of(fast_dir.path());
    assert!(fast_dash.run.federal_task_force);
    assert!(fast_dash.run.boss_city_done);
    assert!(!fast_dash.run.ended);
    let fast_districts = fast
        .districts
        .iter()
        .filter(|d| d.controller_type == "org")
        .count();
    let fast_businesses = fast
        .businesses
        .iter()
        .filter(|b| {
            (b.owner_type == "character" && b.owner_id == fast.character.id)
                || (b.owner_type == "org"
                    && Some(b.owner_id.as_str())
                        == fast.organization.as_ref().map(|o| o.id.as_str()))
        })
        .count();
    let federal_cases = fast
        .police_log
        .iter()
        .filter(|r| r.title.contains("Federal task force"))
        .count();
    let mut war_rivals: Vec<&str> = fast
        .war_history
        .iter()
        .filter(|r| r.attacker == "player" && r.outcome == "taken" && !r.rival_id.is_empty())
        .map(|r| r.rival_id.as_str())
        .collect();
    war_rivals.sort_unstable();
    war_rivals.dedup();
    let wars_won_distinct = war_rivals.len();
    println!(
        "PHASE14 FAST REPORT seed {SEED} hash {fast_hash}; boss_day {boss_day} (world label day {boss_label_day}); days_after_boss {days_after_boss}; final_day {final_day}; ended {}; wallet {}; districts {fast_districts}; businesses {fast_businesses}; notoriety {}; arrests {}; wars_won_distinct {wars_won_distinct}; stretch_hold {}; federal_cases {federal_cases}; legacy_runs {}",
        fast.run_end.is_some(),
        wallet(&fast),
        fast.notoriety,
        fast.arrests,
        fast.stretch_hold_days,
        fast.legacy_runs.len()
    );

    // Careful run: no arrests, no raids, and lawyers cost less than crimes bring in.
    let careful_dir = tempfile::tempdir().expect("careful dir");
    let (careful, income, lawyers, bribes, careful_wallet) = run_careful(careful_dir.path());
    let careful_hash = me_core::hash_canonical(&careful).expect("hash").to_hex();
    let careful_dash = dashboard_of(careful_dir.path());
    println!(
        "PHASE14 CAREFUL REPORT seed {SEED} hash {careful_hash}; wallet_end {careful_wallet}; collected_income {income}; spent_lawyers {lawyers}; spent_bribes {bribes}; arrests {}; raids {}; crimes_done {}; crimes_failed {}; notoriety {}; ended {}; day {}",
        careful.arrests,
        careful
            .police_log
            .iter()
            .filter(|r| r.kind == "raid")
            .count(),
        careful.crimes_done,
        careful.crimes_failed,
        careful.notoriety,
        careful_dash.run.ended,
        careful_dash.world.day
    );
    assert!(
        !careful_dash.run.ended,
        "careful run does not win yet, but stays alive"
    );
    assert_eq!(careful.arrests, 0, "careful run stays clean");
    assert_eq!(
        careful
            .police_log
            .iter()
            .filter(|r| r.kind == "raid")
            .count(),
        0,
        "no raids hit the careful run"
    );
    assert!(
        careful_wallet > 2_200_000,
        "careful play keeps most of its cash after the price retune: {careful_wallet}"
    );
    assert!(
        lawyers < income,
        "lawyers ({lawyers}) must cost less than collected income ({income})"
    );
    // Retainer price still scales with rank and notoriety.
    let retainer = save_of(careful_dir.path());
    let rank_index = i64::from(me_core::CriminalRank::from_xp(retainer.character.xp).index());
    let quoted = LAWYER_RETAINER_BASE_CENTS
        + rank_index * LAWYER_RETAINER_RANK_CENTS
        + i64::from(retainer.notoriety) * LAWYER_RETAINER_NOTORIETY_CENTS;
    assert!(quoted > LAWYER_RETAINER_BASE_CENTS);

    // Losing run: a runaway rival holds 70% for 10 days and ends the run.
    let loss_dir = tempfile::tempdir().expect("loss dir");
    let loss = run_losing_rival(loss_dir.path());
    let loss_end = loss.run_end.clone().expect("loss run ends");
    assert_eq!(loss_end.result, "loss");
    assert_eq!(loss_end.reason, "rival_victory");
    assert!(
        (10..60).contains(&loss_end.days_taken),
        "rival victory lands after a full 10-day hold: {}",
        loss_end.days_taken
    );
    let loss_dash = dashboard_of(loss_dir.path());
    assert!(loss_dash.run.ended);
    assert!(
        loss_dash
            .run
            .end
            .as_ref()
            .is_some_and(|e| !e.rank.is_empty()),
        "loss gets score and rank"
    );
    let loss_hash = me_core::hash_canonical(&loss).expect("hash").to_hex();
    println!(
        "PHASE14 LOSS REPORT seed {SEED} hash {loss_hash}; result {} reason {}; days {}; score {} rank {}; wallet {}; districts {}; businesses {}; notoriety {}; arrests {}; legacy_runs {}",
        loss_end.result,
        loss_end.reason,
        loss_end.days_taken,
        loss_end.score,
        loss_end.rank,
        wallet(&loss),
        loss.districts
            .iter()
            .filter(|d| d.controller_type == "org")
            .count(),
        loss.businesses
            .iter()
            .filter(|b| {
                (b.owner_type == "character" && b.owner_id == loss.character.id)
                    || (b.owner_type == "org"
                        && Some(b.owner_id.as_str())
                            == loss.organization.as_ref().map(|o| o.id.as_str()))
            })
            .count(),
        loss.notoriety,
        loss.arrests,
        loss.legacy_runs.len()
    );
    // Determinism: the losing run repeats to the same state hash.
    let loss_dir_two = tempfile::tempdir().expect("loss dir two");
    let loss_two = run_losing_rival(loss_dir_two.path());
    assert_eq!(
        me_core::hash_canonical(&loss_two).expect("hash").to_hex(),
        loss_hash
    );
    let fast_dir_two = tempfile::tempdir().expect("fast dir two");
    let fast_two = run_fast_aggressive(fast_dir_two.path());
    assert_eq!(
        me_core::hash_canonical(&fast_two).expect("hash").to_hex(),
        fast_hash
    );
    let careful_dir_two = tempfile::tempdir().expect("careful dir two");
    let (careful_two, ..) = run_careful(careful_dir_two.path());
    assert_eq!(
        me_core::hash_canonical(&careful_two)
            .expect("hash")
            .to_hex(),
        careful_hash
    );
    assert_eq!(
        fast.ledger.total_balance_cents(),
        0,
        "fast run ledger balances"
    );
    assert_eq!(
        careful.ledger.total_balance_cents(),
        0,
        "careful run ledger balances"
    );
    assert_eq!(
        loss.ledger.total_balance_cents(),
        0,
        "loss run ledger balances"
    );
}
