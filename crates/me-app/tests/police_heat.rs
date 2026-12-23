//! Phase 13 police loop: district heat, investigations, raids, jail actions,
//! notoriety gates, save v11 and the 60-day reckless vs careful reports.

use std::path::Path;

use me_app::ledger_ops::{SINK_ACCOUNT, business_pending_account};
use me_app::{
    CollectIncomeRequest, CreateWorldRequest, DashboardState, DashboardView, DeclareWarRequest,
    DistrictHeatView, HireGuardRequest, InvestigationSave, JobsScreen, PoliceDistrictRequest,
    PoliceEmptyRequest, StartJobRequest, WorldSave, advance_world, bribe_official, collect_income,
    create_solo_world, declare_war, get_businesses_screen, get_dashboard, get_jobs_screen,
    hire_guard, hire_lawyer, jail_lawyer, lay_low, load_world, order_crew, pay_fixer,
    persist_world, serve_jail_day, start_job, world_path,
};
use me_content::catalogue::{
    BRIBE_HEAT_CENTS, BRIBE_NOTORIETY_CENTS, DISTRICT_HEAT_CRIME_MULTIPLIER,
    DISTRICT_HEAT_DECAY_PER_DAY, DISTRICT_HEAT_LAY_LOW_DECAY_PER_DAY, JAIL_CREW_COST_CENTS,
    JAIL_CREW_INCOME_SHARE_BPS, NOTORIETY_TIER3_MIN,
};
use me_core::time::{TICK_MS, TICKS_PER_DAY};
use me_core::{AccountId, hash_bytes};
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
    balance(save, &save.character.cash_account)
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
        let next = (loaded.save.tick + 400).min(target);
        advance_world(&loaded.store, &mut loaded.save, next * TICK_MS).expect("advance");
    }
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist advance");
    me_app::set_engine_clock_ms(Some(target * TICK_MS));
}

fn investigation(stage: &str, ends_tick: u64, tick: u64) -> InvestigationSave {
    let official = match stage {
        "warrant" => "duty_magistrate",
        "raid_squad" => "precinct_chief",
        _ => "patrol_captain",
    };
    InvestigationSave {
        id: format!("test-inv-{stage}"),
        district_id: "lantern_quarter".to_owned(),
        district_name: "Lantern Quarter".to_owned(),
        stage: stage.to_owned(),
        stage_started_tick: tick,
        stage_ends_tick: ends_tick,
        started_tick: tick,
        heat_at_start: 320,
        official_id: official.to_owned(),
    }
}

fn district_heat_view<'a>(dash: &'a DashboardView, id: &str) -> &'a DistrictHeatView {
    dash.police
        .districts
        .iter()
        .find(|district| district.district_id == id)
        .expect("district heat view")
}

fn empty() -> PoliceEmptyRequest {
    PoliceEmptyRequest {}
}

// ---------------------------------------------------------------------------
// 1. Heat gain, decay and labels
// ---------------------------------------------------------------------------

#[test]
fn crimes_add_district_heat_and_notoriety_and_heat_decays_each_day() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let before = save_of(dir.path());
    assert_eq!(before.notoriety, 0);
    let start_job_result = start_job(
        dir.path(),
        &StartJobRequest {
            crime_id: "pickpocket".to_owned(),
            district_id: Some("lantern_quarter".to_owned()),
        },
    )
    .expect("pickpocket");
    let after_crime = save_of(dir.path());
    let heat = after_crime
        .district_heat
        .get("lantern_quarter")
        .copied()
        .unwrap_or(0);
    let expected = start_job_result.outcome.heat_added * DISTRICT_HEAT_CRIME_MULTIPLIER;
    assert_eq!(heat, expected, "district heat follows crime heat gain");
    assert!(heat >= 25, "at least half heat on a failed crime");
    assert!(after_crime.notoriety >= 1, "crimes add notoriety");
    let dash = dashboard_of(dir.path());
    let view = district_heat_view(&dash, "lantern_quarter");
    assert_eq!(view.heat, heat);
    assert!(
        !view.heat_label.contains('.'),
        "no fake decimals: {}",
        view.heat_label
    );
    assert!(
        view.heat_label.starts_with("Quiet · ") || view.heat_label.starts_with("Watched · "),
        "{}",
        view.heat_label
    );
    assert_eq!(
        view.cooling_label,
        format!("Cools {DISTRICT_HEAT_DECAY_PER_DAY}/day")
    );

    // One day boundary cools the district by exactly the daily decay.
    advance_ticks(dir.path(), TICKS_PER_DAY);
    let after_day = save_of(dir.path());
    let cooled = after_day
        .district_heat
        .get("lantern_quarter")
        .copied()
        .unwrap_or(0);
    assert_eq!(cooled, heat.saturating_sub(DISTRICT_HEAT_DECAY_PER_DAY));
}

#[test]
fn heat_labels_use_plain_thresholds_without_decimals() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    for (heat, level, label) in [
        (0u32, "quiet", "Quiet · 0"),
        (149, "quiet", "Quiet · 149"),
        (150, "watched", "Watched · 150"),
        (299, "watched", "Watched · 299"),
        (300, "hot", "Hot · 300"),
        (599, "hot", "Hot · 599"),
        (600, "crackdown", "Crackdown · 600"),
        (1_000, "crackdown", "Crackdown · 1000"),
    ] {
        pin_clock(dir.path(), FIXED_TICK, |save| {
            save.district_heat.clear();
            if heat > 0 {
                save.district_heat
                    .insert("lantern_quarter".to_owned(), heat);
            }
            save.investigations.clear();
        });
        let dash = dashboard_of(dir.path());
        let view = district_heat_view(&dash, "lantern_quarter");
        assert_eq!(view.level, level, "heat {heat}");
        assert_eq!(view.label, label.split(" · ").next().unwrap());
        assert_eq!(view.heat_label, label, "heat {heat}");
        assert!(!view.heat_label.contains('.'));
        let tile = dash
            .territory
            .districts
            .iter()
            .find(|district| district.id == "lantern_quarter")
            .expect("lantern tile");
        assert_eq!(tile.heat, heat);
        assert_eq!(tile.heat_label, label);
    }
}

// ---------------------------------------------------------------------------
// 2. Investigation stages
// ---------------------------------------------------------------------------

#[test]
fn investigation_moves_through_patrols_warrant_raid_squad_then_raids() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    // Heat just under hot; a pickpocket pushes it over and opens patrols.
    pin_clock(dir.path(), FIXED_TICK, |save| {
        save.district_heat.insert("lantern_quarter".to_owned(), 290);
        save.investigations.clear();
    });
    start_job(
        dir.path(),
        &StartJobRequest {
            crime_id: "pickpocket".to_owned(),
            district_id: Some("lantern_quarter".to_owned()),
        },
    )
    .expect("pickpocket");
    let dash = dashboard_of(dir.path());
    assert_eq!(dash.police.investigations.len(), 1);
    let inv = &dash.police.investigations[0];
    assert_eq!(inv.stage, "patrols");
    assert_eq!(inv.stage_label, "Patrols");
    assert_eq!(inv.official_name, "Mara Voss");
    assert_eq!(inv.official_title, "Patrol Captain");
    assert!(inv.stage_index == 0);
    assert_eq!(inv.stages, vec!["Patrols", "Warrants", "Raid Squad"]);
    assert!(!inv.countdown_label.is_empty());
    assert!(inv.stage_ends_tick > save_of(dir.path()).tick);
    assert!(!inv.next_action.is_empty());
    assert!(dash.police.next_action.contains("Lantern Quarter"));

    // Patrols -> warrant (2 days + boundary alignment).
    advance_ticks(dir.path(), 3 * TICKS_PER_DAY);
    let dash = dashboard_of(dir.path());
    assert_eq!(dash.police.investigations[0].stage, "warrant");
    assert_eq!(dash.police.investigations[0].official_name, "Ellis Crane");
    assert_eq!(dash.police.investigations[0].stage_index, 1);
    // Warrant -> raid squad.
    advance_ticks(dir.path(), 2 * TICKS_PER_DAY);
    let dash = dashboard_of(dir.path());
    assert_eq!(dash.police.investigations[0].stage, "raid_squad");
    assert_eq!(dash.police.investigations[0].official_name, "Anton Rourke");
    // Raid squad -> raid executes and the investigation is removed.
    advance_ticks(dir.path(), TICKS_PER_DAY);
    let dash = dashboard_of(dir.path());
    assert!(dash.police.investigations.is_empty());
    let save = save_of(dir.path());
    let raid = save
        .police_log
        .iter()
        .find(|record| record.kind == "raid")
        .expect("raid record");
    assert!(matches!(
        raid.outcome.as_str(),
        "business_shutdown" | "cash_seized" | "guard_arrested" | "player_arrested"
    ));
    assert!(raid.message.contains("Anton Rourke"), "{}", raid.message);
    assert!(raid.message.contains("Lantern Quarter"), "{}", raid.message);
    let heat = save
        .district_heat
        .get("lantern_quarter")
        .copied()
        .unwrap_or(0);
    assert!(heat < 100, "raid cuts heat by 250; heat {heat}");
    assert!(dash.police.log.iter().any(|r| r.kind == "raid"));
    assert!(!dash.police.log[0].message.is_empty());
}

// ---------------------------------------------------------------------------
// 3. Bribes
// ---------------------------------------------------------------------------

#[test]
fn bribe_price_scales_with_heat_rank_and_notoriety_and_has_cooldown() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let tick = FIXED_TICK;
    // Patrol stage, Runner rank (index 2), notoriety 0, heat 300.
    pin_clock(dir.path(), tick, |save| {
        save.character.xp = 900;
        save.notoriety = 0;
        save.district_heat.insert("lantern_quarter".to_owned(), 300);
        save.investigations = vec![investigation("patrols", tick + TICKS_PER_DAY, tick)];
    });
    let first = dashboard_of(dir.path()).police.investigations[0].bribe_cost_cents;
    let expected_first = 150_000 + 300 * BRIBE_HEAT_CENTS + 2 * 60_000;
    assert_eq!(first, expected_first);

    // More heat and notoriety cost more, with the exact coefficients.
    pin_clock(dir.path(), tick, |save| {
        save.district_heat.insert("lantern_quarter".to_owned(), 500);
        save.notoriety = 20;
    });
    let second = dashboard_of(dir.path()).police.investigations[0].bribe_cost_cents;
    assert_eq!(
        second - first,
        200 * BRIBE_HEAT_CENTS + 20 * BRIBE_NOTORIETY_CENTS
    );

    // Rank changes price too: Enforcer (index 3) costs one rank step more.
    pin_clock(dir.path(), tick, |save| {
        save.character.xp = 2_200;
        save.notoriety = 0;
        save.district_heat.insert("lantern_quarter".to_owned(), 300);
    });
    let third = dashboard_of(dir.path()).police.investigations[0].bribe_cost_cents;
    assert_eq!(third - first, 60_000);

    // Actual bribe: wallet drops, case closes, heat falls 250, cooldown starts.
    pin_clock(dir.path(), tick, |save| {
        save.character.xp = 900;
        save.notoriety = 0;
        save.district_heat.insert("lantern_quarter".to_owned(), 300);
        save.investigations = vec![investigation("patrols", tick + TICKS_PER_DAY, tick)];
    });
    let wallet_before = wallet(&save_of(dir.path()));
    let sink_before = balance(&save_of(dir.path()), SINK_ACCOUNT);
    let result = bribe_official(
        dir.path(),
        &PoliceDistrictRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect("bribe");
    assert_eq!(result.notice.action, "bribe");
    assert_eq!(result.notice.cost_cents, expected_first);
    assert!(result.notice.message.contains("Mara Voss"));
    assert_eq!(
        result.dashboard.police.bribe_cooldown_days_left, 5,
        "five-day bribe cooldown starts"
    );
    let save = save_of(dir.path());
    assert_eq!(wallet(&save), wallet_before - expected_first);
    assert_eq!(
        balance(&save, SINK_ACCOUNT),
        sink_before + expected_first,
        "bribe leaves the economy to the sink"
    );
    assert!(save.investigations.is_empty());
    assert_eq!(
        save.district_heat
            .get("lantern_quarter")
            .copied()
            .unwrap_or(0),
        50
    );
    let again = bribe_official(
        dir.path(),
        &PoliceDistrictRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    );
    assert!(again.is_err(), "no investigation now and cooldown active");

    // New investigation during cooldown is blocked with a plain reason.
    pin_clock(dir.path(), tick + TICKS_PER_DAY, |save| {
        save.character.xp = 2_200;
        save.character.rank_id = "enforcer".to_owned();
        save.investigations = vec![investigation(
            "patrols",
            tick + 2 * TICKS_PER_DAY,
            tick + TICKS_PER_DAY,
        )];
    });
    let blocked = bribe_official(
        dir.path(),
        &PoliceDistrictRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect_err("cooldown blocks bribe");
    assert!(blocked.to_string().contains("Wait 4 days"), "{blocked}");
    let dash = dashboard_of(dir.path());
    assert!(!dash.police.investigations[0].can_bribe);
    assert!(
        dash.police.investigations[0]
            .bribe_block_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("Wait 4 days"))
    );

    // After the cooldown the same official can be bribed again.
    advance_ticks(dir.path(), 4 * TICKS_PER_DAY);
    let dash = dashboard_of(dir.path());
    // The investigation advanced during those days; find it still live.
    assert_eq!(dash.police.investigations.len(), 1);
    assert!(
        dash.police.investigations[0].can_bribe,
        "block: {:?}",
        dash.police.investigations[0].bribe_block_reason
    );
    let ok = bribe_official(
        dir.path(),
        &PoliceDistrictRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect("bribe after cooldown");
    assert_eq!(ok.notice.action, "bribe");
}

#[test]
fn bribe_is_gated_by_rank_and_wallet() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let tick = FIXED_TICK;
    // Civilian (index 0) cannot bribe a Patrol Captain (min index 1).
    pin_clock(dir.path(), tick, |save| {
        save.character.xp = 0;
        save.character.rank_id = "civilian".to_owned();
        save.district_heat.insert("lantern_quarter".to_owned(), 300);
        save.investigations = vec![investigation("patrols", tick + TICKS_PER_DAY, tick)];
    });
    let dash = dashboard_of(dir.path());
    assert!(!dash.police.investigations[0].can_bribe);
    assert!(
        dash.police.investigations[0]
            .bribe_block_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("Associate"))
    );
    let blocked = bribe_official(
        dir.path(),
        &PoliceDistrictRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect_err("rank gate");
    assert!(blocked.to_string().contains("Associate"), "{blocked}");

    // Runner (index 2) passes patrols but not the Enforcer-gated raid squad.
    pin_clock(dir.path(), tick, |save| {
        save.character.xp = 900;
        save.investigations = vec![investigation("raid_squad", tick + TICKS_PER_DAY, tick)];
    });
    let dash = dashboard_of(dir.path());
    assert!(!dash.police.investigations[0].can_bribe);
    assert!(
        dash.police.investigations[0]
            .bribe_block_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("Enforcer"))
    );

    // Rank and stage passed, but wallet is short.
    pin_clock(dir.path(), tick, |save| {
        save.character.xp = 900;
        save.investigations = vec![investigation("patrols", tick + TICKS_PER_DAY, tick)];
    });
    // Drain the wallet through a normal ledger transfer.
    let wallet_account = save_of(dir.path()).character.cash_account.clone();
    let cents = wallet(&save_of(dir.path()));
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    {
        let conn = loaded.store.connection().expect("conn");
        let tick = loaded.save.tick;
        me_app::ledger_ops::post_transfer(
            &mut loaded.save.ledger,
            conn,
            &me_app::ledger_ops::TransferRequest {
                tx_id: "test-drain-police",
                key: "test-drain-police",
                from: &wallet_account,
                to: "source:mint",
                cents,
                kind: "grant",
                memo: "test drain",
                tick,
                created_utc_ms: tick * TICK_MS,
                actor_id: &loaded.save.character.id,
            },
        )
        .expect("drain");
    }
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist drain");
    let dash = dashboard_of(dir.path());
    assert!(!dash.police.investigations[0].can_bribe);
    assert!(
        dash.police.investigations[0]
            .bribe_block_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("costs"))
    );
    let blocked = bribe_official(
        dir.path(),
        &PoliceDistrictRequest {
            district_id: "lantern_quarter".to_owned(),
        },
    )
    .expect_err("wallet gate");
    assert!(blocked.to_string().contains("costs"), "{blocked}");
}

// ---------------------------------------------------------------------------
// 4. Lay low
// ---------------------------------------------------------------------------

#[test]
fn lay_low_blocks_crimes_and_wars_cools_heat_pauses_investigations_and_has_cooldown() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let tick = FIXED_TICK;
    pin_clock(dir.path(), tick, |save| {
        save.character.xp = 4_500;
        save.character.rank_id = "collector".to_owned();
        save.district_heat.insert("lantern_quarter".to_owned(), 400);
        save.investigations = vec![investigation("patrols", tick + TICKS_PER_DAY, tick)];
    });
    let inv_ends_before = save_of(dir.path()).investigations[0].stage_ends_tick;
    let result = lay_low(dir.path(), &empty()).expect("lay low");
    assert_eq!(result.notice.action, "lay_low");
    assert_eq!(result.notice.cost_cents, 0);
    assert_eq!(result.notice.title, "Laying low");
    let save = save_of(dir.path());
    assert_eq!(save.lay_low_until_tick, tick + 3 * TICKS_PER_DAY);
    assert_eq!(
        save.district_heat
            .get("lantern_quarter")
            .copied()
            .unwrap_or(0),
        200,
        "immediate 200 heat cut"
    );
    assert_eq!(
        save.investigations[0].stage_ends_tick,
        inv_ends_before + 3 * TICKS_PER_DAY,
        "investigation countdown paused for the lay-low days"
    );
    let dash = dashboard_of(dir.path());
    assert!(dash.police.lay_low_active);
    assert_eq!(dash.police.lay_low_days_left, 3);
    assert!(!dash.police.can_lay_low);

    // Crimes are blocked.
    let jobs = match get_jobs_screen(dir.path()).expect("jobs") {
        JobsScreen::Ready { jobs, .. } => jobs,
        JobsScreen::NeedsWorld => panic!("world exists"),
    };
    assert!(
        jobs.lay_low_notice
            .as_deref()
            .is_some_and(|notice| notice.contains("laying low"))
    );
    let blocked = start_job(
        dir.path(),
        &StartJobRequest {
            crime_id: "pickpocket".to_owned(),
            district_id: Some("lantern_quarter".to_owned()),
        },
    )
    .expect_err("lay low blocks crime");
    assert!(blocked.to_string().contains("laying low"), "{blocked}");
    // Declaring war is blocked too.
    let war_blocked = declare_war(
        dir.path(),
        &DeclareWarRequest {
            rival_id: "ai-org-2".to_owned(),
        },
    )
    .expect_err("lay low blocks war");
    assert!(
        war_blocked.to_string().contains("laying low"),
        "{war_blocked}"
    );

    // One day while laying low: heat drops 25 + 150 = 175; stage does not move.
    advance_ticks(dir.path(), TICKS_PER_DAY);
    let save = save_of(dir.path());
    assert_eq!(
        save.district_heat
            .get("lantern_quarter")
            .copied()
            .unwrap_or(0),
        200 - DISTRICT_HEAT_DECAY_PER_DAY - DISTRICT_HEAT_LAY_LOW_DECAY_PER_DAY
    );
    assert_eq!(save.investigations[0].stage, "patrols");
    assert_eq!(
        save.investigations[0].stage_ends_tick,
        inv_ends_before + 3 * TICKS_PER_DAY
    );

    // Lay low ends after three days; cooldown remains then clears after two more.
    advance_ticks(dir.path(), 2 * TICKS_PER_DAY);
    let dash = dashboard_of(dir.path());
    assert!(!dash.police.lay_low_active);
    assert_eq!(dash.police.lay_low_cooldown_days_left, 2);
    let blocked = lay_low(dir.path(), &empty()).expect_err("cooldown");
    assert!(blocked.to_string().contains("again in 2 days"), "{blocked}");
    advance_ticks(dir.path(), 2 * TICKS_PER_DAY);
    let dash = dashboard_of(dir.path());
    assert_eq!(dash.police.lay_low_cooldown_days_left, 0);
    assert!(dash.police.can_lay_low);
    let again = lay_low(dir.path(), &empty()).expect("lay low again");
    assert_eq!(again.notice.action, "lay_low");
}

// ---------------------------------------------------------------------------
// 5. All four raid outcomes
// ---------------------------------------------------------------------------

fn seed_for_roll(target_lo: u32, target_hi: u32, tick: u64) -> u64 {
    for seed in 0..20_000u64 {
        let roll = me_app::police::police_raid_roll(seed, tick, "lantern_quarter");
        if roll >= target_lo && roll < target_hi {
            return seed;
        }
    }
    panic!("no seed for roll {target_lo}..{target_hi}");
}

fn run_raid_case(
    seed: u64,
    boundary: u64,
    with_guard: bool,
    with_business: bool,
) -> (WorldSave, DashboardView) {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    if with_guard {
        hire_guard(
            dir.path(),
            &HireGuardRequest {
                district_id: "lantern_quarter".to_owned(),
                tier: Some(2),
            },
        )
        .expect("hire guard");
    }
    let tick = boundary - 5;
    pin_clock(dir.path(), tick, |save| {
        save.seed = seed;
        save.district_heat.insert("lantern_quarter".to_owned(), 320);
        save.investigations = vec![investigation("raid_squad", tick, tick)];
        if with_business {
            save.business_shutdowns.clear();
        } else {
            for business in &mut save.businesses {
                if business.district_id == "lantern_quarter" {
                    business.status = "closed".to_owned();
                }
            }
        }
    });
    advance_ticks(dir.path(), 10);
    let save = save_of(dir.path());
    (save, dashboard_of(dir.path()))
}

#[test]
fn raid_outcome_roll_ranges_and_fallbacks_are_deterministic() {
    assert_eq!(
        me_app::police::raid_outcome_kind(0, true, true, true),
        "business_shutdown"
    );
    assert_eq!(
        me_app::police::raid_outcome_kind(29, false, true, true),
        "cash_seized"
    );
    assert_eq!(
        me_app::police::raid_outcome_kind(30, true, true, true),
        "cash_seized"
    );
    assert_eq!(
        me_app::police::raid_outcome_kind(55, false, false, true),
        "guard_arrested"
    );
    assert_eq!(
        me_app::police::raid_outcome_kind(75, true, true, true),
        "player_arrested"
    );
    assert_eq!(
        me_app::police::raid_outcome_kind(10, false, false, false),
        "player_arrested",
        "fallback when there is nothing else to hit"
    );
    let a = me_app::police::police_raid_roll(SEED, 1234, "lantern_quarter");
    let b = me_app::police::police_raid_roll(SEED, 1234, "lantern_quarter");
    let c = me_app::police::police_raid_roll(SEED, 1235, "lantern_quarter");
    assert_eq!(a, b);
    assert_ne!(a, c);
}

#[test]
fn raid_can_shut_a_business_for_days_with_lost_income() {
    let boundary = 20_001 * TICKS_PER_DAY;
    let seed = seed_for_roll(0, 30, boundary);
    let (save, dash) = run_raid_case(seed, boundary, true, true);
    let record = save
        .police_log
        .iter()
        .find(|record| record.kind == "raid")
        .expect("raid record");
    assert_eq!(record.outcome, "business_shutdown");
    assert!(
        record.message.contains("Anton Rourke") && record.message.contains("padlocked"),
        "{}",
        record.message
    );
    assert!(record.cost_cents > 0, "lost income is priced");
    let shutdown_until = save
        .business_shutdowns
        .get("biz-corner-bar")
        .copied()
        .expect("corner bar shut down");
    assert!(shutdown_until > boundary);
    assert!(save.investigations.is_empty());
    assert!(
        dash.police
            .log
            .iter()
            .any(|r| r.outcome_label == "Business shut down")
    );
    // The dashboard business list marks the shutdown.
    let business = dash
        .businesses
        .iter()
        .find(|b| b.id == "biz-corner-bar")
        .expect("corner bar");
    assert!(!business.active);
    assert!(business.status_label.contains("Closed by police"));
    assert!(
        business
            .police_shutdown_label
            .as_deref()
            .is_some_and(|label| label.contains("left"))
    );
}

#[test]
fn raid_can_seize_cash_and_the_ledger_stays_balanced() {
    let boundary = 20_001 * TICKS_PER_DAY;
    let seed = seed_for_roll(30, 55, boundary);
    let (save, dash) = run_raid_case(seed, boundary, true, true);
    let record = save
        .police_log
        .iter()
        .find(|record| record.kind == "raid")
        .expect("raid record");
    assert_eq!(record.outcome, "cash_seized");
    assert!(record.cost_cents > 0, "some cash was seized");
    assert!(
        record.message.contains("seized") && record.message.contains("Anton Rourke"),
        "{}",
        record.message
    );
    assert!(
        balance(&save, "city:vesper_bay") >= record.cost_cents,
        "seized cash goes to the city account"
    );
    assert_eq!(save.ledger.total_balance_cents(), 0);
    assert!(
        dash.police
            .log
            .iter()
            .any(|r| r.outcome_label == "Cash seized")
    );
}

#[test]
fn raid_can_arrest_a_named_guard_officer() {
    let boundary = 20_001 * TICKS_PER_DAY;
    let seed = seed_for_roll(55, 75, boundary);
    let (save, dash) = run_raid_case(seed, boundary, true, true);
    let record = save
        .police_log
        .iter()
        .find(|record| record.kind == "raid")
        .expect("raid record");
    assert_eq!(record.outcome, "guard_arrested");
    assert!(record.cost_cents > 0);
    assert!(
        record.message.contains("guard officer") && record.message.contains("arrested"),
        "{}",
        record.message
    );
    assert!(save.guard_officers.is_empty(), "the named officer is gone");
    assert!(
        save.guard_posts
            .get("lantern_quarter")
            .copied()
            .unwrap_or(0)
            == 0
    );
    assert!(
        dash.police
            .log
            .iter()
            .any(|r| r.outcome_label == "Guard officer arrested")
    );
}

#[test]
fn raid_can_arrest_the_player_and_a_lawyer_halves_the_jail_days() {
    let boundary = 20_001 * TICKS_PER_DAY;
    let seed = seed_for_roll(75, 100, boundary);
    let (save, dash) = run_raid_case(seed, boundary, true, true);
    let record = save
        .police_log
        .iter()
        .find(|record| record.kind == "raid")
        .expect("raid record");
    assert_eq!(record.outcome, "player_arrested");
    let jail_ticks = save.character.jail_until_tick.saturating_sub(boundary);
    assert!(jail_ticks >= TICKS_PER_DAY, "at least one day in jail");
    assert_eq!(
        dash.police.release_tick,
        Some(save.character.jail_until_tick),
        "release day is visible"
    );
    assert!(dash.police.jailed);
    assert!(dash.police.release_day_label.is_some());
    assert!(record.message.contains("arrested you"));
    assert!(
        dash.police
            .log
            .iter()
            .any(|r| r.outcome_label == "Player arrested")
    );
    assert!(save.notoriety >= 8, "arrest adds notoriety");

    // Same raid with an active lawyer retainer cuts the days in half.
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    hire_guard(
        dir.path(),
        &HireGuardRequest {
            district_id: "lantern_quarter".to_owned(),
            tier: Some(2),
        },
    )
    .expect("hire guard");
    let tick = boundary - 5;
    pin_clock(dir.path(), tick, |save| {
        save.seed = seed;
        save.lawyer_until_tick = boundary + 5 * TICKS_PER_DAY;
        save.district_heat.insert("lantern_quarter".to_owned(), 320);
        save.investigations = vec![investigation("raid_squad", tick, tick)];
    });
    advance_ticks(dir.path(), 10);
    let softened = save_of(dir.path());
    let soft_ticks = softened.character.jail_until_tick.saturating_sub(boundary);
    assert!(
        soft_ticks < jail_ticks,
        "lawyer softens jail: {soft_ticks} vs {jail_ticks}"
    );
    let full_days = jail_ticks.div_ceil(TICKS_PER_DAY);
    assert_eq!(soft_ticks, full_days.div_ceil(2) * TICKS_PER_DAY);
    let record = softened
        .police_log
        .iter()
        .rev()
        .find(|record| record.kind == "raid")
        .unwrap();
    assert!(
        record.message.contains("lawyer retainer"),
        "{}",
        record.message
    );
}

// ---------------------------------------------------------------------------
// 6. Lawyer retainer, jail lawyer, fixer, crew order and serve time
// ---------------------------------------------------------------------------

#[test]
fn lawyer_retainer_has_cost_cooldown_and_softens_the_next_charge() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let before = save_of(dir.path());
    let sink_before = balance(&before, SINK_ACCOUNT);
    let dash = dashboard_of(dir.path());
    assert!(dash.police.can_hire_lawyer);
    let cost = dash.police.lawyer_cost_cents;
    assert_eq!(dash.police.lawyer_cost_display, "$1,000.00");
    assert!(
        dash.police
            .lawyer_effect_label
            .contains("half the jail days")
    );
    let result = hire_lawyer(dir.path(), &empty()).expect("retainer");
    assert_eq!(result.notice.action, "lawyer");
    assert_eq!(result.notice.cost_cents, cost);
    let save = save_of(dir.path());
    assert_eq!(wallet(&before) - wallet(&save), cost);
    assert_eq!(balance(&save, SINK_ACCOUNT) - sink_before, cost);
    assert_eq!(save.lawyer_until_tick, save.tick + 5 * TICKS_PER_DAY);
    let dash = dashboard_of(dir.path());
    assert!(dash.police.lawyer_active);
    assert!(!dash.police.can_hire_lawyer);
    assert!(
        dash.police
            .hire_lawyer_block_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("active"))
    );
    let again = hire_lawyer(dir.path(), &empty()).expect_err("active");
    assert!(again.to_string().contains("active"), "{again}");
    // Five days later the retainer ends and can be hired again (not in jail).
    advance_ticks(dir.path(), 5 * TICKS_PER_DAY);
    let dash = dashboard_of(dir.path());
    assert!(!dash.police.lawyer_active);
    assert!(dash.police.can_hire_lawyer);
    let next = hire_lawyer(dir.path(), &empty()).expect("second retainer");
    assert_eq!(next.notice.action, "lawyer");
}

#[test]
fn jail_lawyer_cuts_a_day_and_releases_the_last_day_with_one_day_cooldown() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let tick = FIXED_TICK;
    pin_clock(dir.path(), tick, |save| {
        save.character.jail_until_tick = tick + 2 * TICKS_PER_DAY;
    });
    let dash = dashboard_of(dir.path());
    assert!(dash.police.jailed);
    assert_eq!(dash.police.jail_remaining_days, 2);
    assert!(dash.police.can_jail_lawyer);
    let cost = dash.police.jail_lawyer_cost_cents;
    let wallet_before = wallet(&save_of(dir.path()));
    let result = jail_lawyer(dir.path(), &empty()).expect("jail lawyer");
    assert_eq!(result.notice.action, "jail_lawyer");
    assert_eq!(result.notice.cost_cents, cost);
    assert!(result.notice.message.contains("cut one day"));
    let save = save_of(dir.path());
    assert_eq!(wallet(&save), wallet_before - cost);
    assert_eq!(save.character.jail_until_tick, tick + TICKS_PER_DAY);
    let dash = dashboard_of(dir.path());
    assert!(dash.police.jailed);
    assert_eq!(dash.police.jail_remaining_days, 1);
    assert!(!dash.police.can_jail_lawyer);
    let again = jail_lawyer(dir.path(), &empty()).expect_err("cooldown");
    assert!(again.to_string().contains("Wait 1 day"), "{again}");

    // Next day the cooldown clears and the last day is worked down to release.
    advance_ticks(dir.path(), TICKS_PER_DAY);
    // That day boundary crossed the release tick, so the player is already out.
    // Pin one more day and test the last-day release through the action itself.
    let tick2 = save_of(dir.path()).tick + 10;
    pin_clock(dir.path(), tick2, |save| {
        save.character.jail_until_tick = tick2 + TICKS_PER_DAY;
        save.last_case_lawyer_tick = Some(tick2 - TICKS_PER_DAY);
    });
    let dash = dashboard_of(dir.path());
    assert!(dash.police.can_jail_lawyer);
    let last = jail_lawyer(dir.path(), &empty()).expect("last day motion");
    assert!(last.notice.message.contains("released now"));
    assert!(!last.dashboard.police.jailed);
    assert_eq!(last.dashboard.police.jail_remaining_days, 0);
    let save = save_of(dir.path());
    assert!(save.character.jail_until_tick == 0);
}

#[test]
fn pay_fixer_releases_immediately_with_a_three_day_cooldown() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let tick = FIXED_TICK;
    pin_clock(dir.path(), tick, |save| {
        save.character.jail_until_tick = tick + 3 * TICKS_PER_DAY;
    });
    let dash = dashboard_of(dir.path());
    assert!(dash.police.can_pay_fixer);
    let cost = dash.police.fixer_cost_cents;
    let wallet_before = wallet(&save_of(dir.path()));
    let result = pay_fixer(dir.path(), &empty()).expect("fixer");
    assert_eq!(result.notice.action, "pay_fixer");
    assert_eq!(result.notice.cost_cents, cost);
    assert!(result.notice.message.contains("free instead of"));
    let save = save_of(dir.path());
    assert_eq!(wallet(&save), wallet_before - cost);
    assert_eq!(save.character.jail_until_tick, 0);
    let dash = dashboard_of(dir.path());
    assert!(!dash.police.jailed);
    assert!(!dash.police.can_pay_fixer);
    assert!(
        dash.police
            .fixer_block_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("not in jail"))
    );
    let again = pay_fixer(dir.path(), &empty()).expect_err("not jailed");
    assert!(again.to_string().contains("not in jail"), "{again}");
}

#[test]
fn crew_order_costs_fixed_fee_and_keeps_business_income_at_half_while_jailed() {
    // Baseline: a free player's corner bar posts a full day of income.
    let free = tempfile::tempdir().expect("temp dir");
    new_world(free.path());
    advance_ticks(free.path(), TICKS_PER_DAY);
    let baseline = balance(
        &save_of(free.path()),
        &business_pending_account("biz-corner-bar"),
    );
    assert!(baseline > 0, "corner bar posts income while free");

    // Jailed with no crew order: no business income is posted.
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let tick = FIXED_TICK;
    pin_clock(dir.path(), tick, |save| {
        save.character.jail_until_tick = tick + 3 * TICKS_PER_DAY;
        save.crew_running_until_tick = 0;
    });
    let dash = dashboard_of(dir.path());
    assert!(dash.police.can_order_crew);
    assert!(dash.police.crew_income_share_label.contains("no income"));
    advance_ticks(dir.path(), TICKS_PER_DAY);
    let pending = balance(
        &save_of(dir.path()),
        &business_pending_account("biz-corner-bar"),
    );
    assert_eq!(pending, 0, "jailed without crew order posts nothing");

    // Order the crew: fixed fee, then half income while the order runs.
    let crew_dir = tempfile::tempdir().expect("temp dir");
    new_world(crew_dir.path());
    pin_clock(crew_dir.path(), tick, |save| {
        save.character.jail_until_tick = tick + 3 * TICKS_PER_DAY;
    });
    let wallet_before = wallet(&save_of(crew_dir.path()));
    let result = order_crew(crew_dir.path(), &empty()).expect("order crew");
    assert_eq!(result.notice.action, "order_crew");
    assert_eq!(result.notice.cost_cents, JAIL_CREW_COST_CENTS);
    let save = save_of(crew_dir.path());
    assert_eq!(wallet(&save), wallet_before - JAIL_CREW_COST_CENTS);
    assert_eq!(save.crew_running_until_tick, tick + 3 * TICKS_PER_DAY);
    let dash = dashboard_of(crew_dir.path());
    assert!(dash.police.crew_running_active);
    assert!(dash.police.crew_income_share_label.contains("50%"));
    assert!(!dash.police.can_order_crew);
    let again = order_crew(crew_dir.path(), &empty()).expect_err("already running");
    assert!(again.to_string().contains("already"), "{again}");
    advance_ticks(crew_dir.path(), TICKS_PER_DAY);
    let pending = balance(
        &save_of(crew_dir.path()),
        &business_pending_account("biz-corner-bar"),
    );
    let expected = baseline * i64::from(JAIL_CREW_INCOME_SHARE_BPS) / 10_000;
    assert_eq!(pending, expected, "crew keeps businesses at half income");
    assert!(pending > 0 && pending < baseline);
}

#[test]
fn serve_time_advances_a_day_and_releases_when_the_term_ends() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let tick = FIXED_TICK;
    pin_clock(dir.path(), tick, |save| {
        save.character.jail_until_tick = tick + 2 * TICKS_PER_DAY;
    });
    let dash = dashboard_of(dir.path());
    assert!(dash.police.can_serve_time);
    let result = serve_jail_day(dir.path(), &empty()).expect("serve day");
    assert_eq!(result.notice.action, "serve_time");
    assert!(
        result.notice.message.contains("served one day"),
        "{}",
        result.notice.message
    );
    let save = save_of(dir.path());
    assert_eq!(save.tick, tick + TICKS_PER_DAY);
    assert!(save.character.jail_until_tick > save.tick);
    assert!(result.dashboard.police.jailed);
    assert_eq!(result.dashboard.police.jail_remaining_days, 1);
    let result = serve_jail_day(dir.path(), &empty()).expect("serve last day");
    assert!(result.notice.message.contains("released"));
    assert!(!result.dashboard.police.jailed);
    let save = save_of(dir.path());
    assert!(save.character.jail_until_tick == 0);
    // Free again: a job can start.
    start_job(
        dir.path(),
        &StartJobRequest {
            crime_id: "pickpocket".to_owned(),
            district_id: Some("lantern_quarter".to_owned()),
        },
    )
    .expect("job after release");
}

#[test]
fn jail_blocks_crimes_and_wars() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let tick = FIXED_TICK;
    pin_clock(dir.path(), tick, |save| {
        save.character.jail_until_tick = tick + TICKS_PER_DAY;
    });
    let jobs = match get_jobs_screen(dir.path()).expect("jobs") {
        JobsScreen::Ready { jobs, .. } => jobs,
        JobsScreen::NeedsWorld => panic!("world exists"),
    };
    assert!(jobs.jail_notice.is_some());
    assert_eq!(jobs.available_count, 0);
    let blocked = start_job(
        dir.path(),
        &StartJobRequest {
            crime_id: "pickpocket".to_owned(),
            district_id: Some("lantern_quarter".to_owned()),
        },
    )
    .expect_err("jail blocks crime");
    assert!(blocked.to_string().contains("jail"), "{blocked}");
    let war = declare_war(
        dir.path(),
        &DeclareWarRequest {
            rival_id: "ai-org-2".to_owned(),
        },
    )
    .expect_err("jail blocks war");
    assert!(war.to_string().contains("jail"), "{war}");
    let dash = dashboard_of(dir.path());
    assert!(dash.police.jailed);
    assert!(!dash.police.can_lay_low);
    assert!(!dash.police.can_hire_lawyer);
    assert_eq!(dash.police.jail_remaining_days, 1);
    assert!(dash.police.release_day_label.is_some());
}

// ---------------------------------------------------------------------------
// 7. Notoriety gates
// ---------------------------------------------------------------------------

#[test]
fn notoriety_gates_tier_three_crimes_and_changes_bribe_prices() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let tick = FIXED_TICK;
    pin_clock(dir.path(), tick, |save| {
        save.character.xp = 900;
        save.character.rank_id = "runner".to_owned();
        save.notoriety = 0;
        save.police_log.clear();
        save.district_heat.clear();
    });
    let jobs = match get_jobs_screen(dir.path()).expect("jobs") {
        JobsScreen::Ready { jobs, .. } => jobs,
        JobsScreen::NeedsWorld => panic!("world exists"),
    };
    let scam = jobs
        .jobs
        .iter()
        .find(|job| job.def_id == "wire_transfer_scam")
        .expect("scam");
    assert!(!scam.available, "tier 3 needs notoriety");
    let req = scam
        .requirements
        .iter()
        .find(|r| r.key == "notoriety")
        .expect("notoriety requirement");
    assert!(!req.met);
    assert!(
        req.label.contains(&NOTORIETY_TIER3_MIN.to_string()),
        "{}",
        req.label
    );
    let blocked = start_job(
        dir.path(),
        &StartJobRequest {
            crime_id: "wire_transfer_scam".to_owned(),
            district_id: Some("lantern_quarter".to_owned()),
        },
    )
    .expect_err("notoriety gate");
    assert!(blocked.to_string().contains("notoriety"), "{blocked}");

    // With enough notoriety the tier 3 crime opens and raises notoriety further.
    let someone = pin_clock(dir.path(), tick, |save| {
        save.notoriety = NOTORIETY_TIER3_MIN;
    });
    let jobs = match get_jobs_screen(dir.path()).expect("jobs") {
        JobsScreen::Ready { jobs, .. } => jobs,
        JobsScreen::NeedsWorld => panic!("world exists"),
    };
    let scam = jobs
        .jobs
        .iter()
        .find(|job| job.def_id == "wire_transfer_scam")
        .expect("scam");
    assert!(scam.available, "reason: {:?}", scam.unavailable_reason);
    let before_notoriety = someone.notoriety;
    let run = start_job(
        dir.path(),
        &StartJobRequest {
            crime_id: "wire_transfer_scam".to_owned(),
            district_id: Some("lantern_quarter".to_owned()),
        },
    )
    .expect("scam runs");
    let after = save_of(dir.path());
    assert!(after.notoriety > before_notoriety);
    assert_eq!(
        after
            .district_heat
            .get("lantern_quarter")
            .copied()
            .unwrap_or(0),
        run.outcome.heat_added * DISTRICT_HEAT_CRIME_MULTIPLIER
    );
}

// ---------------------------------------------------------------------------
// 8. Save version 11 migration and round-trip
// ---------------------------------------------------------------------------

#[test]
fn save_version_11_upgrades_v10_with_empty_police_state() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    // Build a state with live police data, then cut it to the v10 shape.
    pin_clock(dir.path(), FIXED_TICK, |save| {
        save.notoriety = 17;
        save.district_heat.insert("lantern_quarter".to_owned(), 333);
        save.investigations = vec![investigation(
            "warrant",
            FIXED_TICK + 2 * TICKS_PER_DAY,
            FIXED_TICK,
        )];
    });
    let loaded = load_world(dir.path()).expect("load").expect("world");
    let full = serde_json::to_string(&loaded.save).expect("serialize");
    let index = full
        .find(",\"districtHeat\":")
        .expect("districtHeat marker for v10");
    let legacy_text = format!("{}}}", &full[..index]);
    let legacy_hash = hash_bytes(legacy_text.as_bytes()).to_hex();
    let payload: serde_json::Value = serde_json::from_str(&legacy_text).expect("legacy value");
    drop(loaded);

    let legacy_dir = tempfile::tempdir().expect("temp dir");
    new_world(legacy_dir.path());
    {
        let store = WorldStore::open(&world_path(legacy_dir.path())).expect("open store");
        let save = save_of(dir.path());
        let envelope = SaveEnvelope {
            format: SAVE_MAGIC.to_owned(),
            format_version: SAVE_FORMAT_VERSION,
            rules_version: save.rules_version,
            content_version: save.content_version.clone(),
            content_hash: save.content_hash.clone(),
            created_utc_ms: save.created_utc_ms,
            payload,
        };
        store.put_save("current", &envelope).expect("put v10 save");
        store
            .set_meta("state_hash", &legacy_hash)
            .expect("set legacy hash");
    }
    let migrated = load_world(legacy_dir.path())
        .expect("v10 loads")
        .expect("world exists");
    assert_eq!(migrated.save.payload_version, 12);
    assert!(migrated.save.district_heat.is_empty());
    assert!(migrated.save.investigations.is_empty());
    assert!(migrated.save.police_log.is_empty());
    assert_eq!(migrated.save.notoriety, 0);
    assert_eq!(migrated.save.lay_low_until_tick, 0);
    assert_eq!(migrated.save.lawyer_until_tick, 0);
    assert!(migrated.save.business_shutdowns.is_empty());
    let dash = dashboard_of(legacy_dir.path());
    assert_eq!(dash.police.investigations.len(), 0);
    assert_eq!(dash.police.notoriety, 0);
    let notoriety_stat = dash
        .stats
        .iter()
        .find(|stat| stat.key == "notoriety")
        .expect("notoriety stat on empire");
    assert_eq!(notoriety_stat.value, "0 · Unknown");
}

#[test]
fn save_version_11_round_trips_heat_investigations_log_jail_and_shutdowns() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let tick = FIXED_TICK;
    pin_clock(dir.path(), tick, |save| {
        save.character.jail_until_tick = tick + 2 * TICKS_PER_DAY;
        save.lay_low_until_tick = tick + TICKS_PER_DAY;
        save.lawyer_until_tick = tick + 3 * TICKS_PER_DAY;
        save.notoriety = 21;
        save.district_heat.insert("lantern_quarter".to_owned(), 420);
        save.investigations = vec![investigation("raid_squad", tick + TICKS_PER_DAY, tick)];
        save.business_shutdowns
            .insert("biz-corner-bar".to_owned(), tick + 2 * TICKS_PER_DAY);
        save.last_bribe_tick = Some(tick);
        save.last_lay_low_tick = Some(tick);
        save.last_lawyer_tick = Some(tick);
        save.last_case_lawyer_tick = Some(tick);
        save.last_fixer_tick = Some(tick);
        save.crew_running_until_tick = tick + 2 * TICKS_PER_DAY;
        save.seed = SEED;
    });
    let saved = save_of(dir.path());
    assert_eq!(saved.payload_version, 12);
    let hash_before = me_core::hash_canonical(&saved).expect("hash").to_hex();
    let loaded = load_world(dir.path()).expect("reload").expect("world");
    assert_eq!(loaded.save, saved);
    assert_eq!(loaded.load.state_hash, hash_before);
    assert_eq!(loaded.save.payload_version, 12);
    let dash = dashboard_of(dir.path());
    assert_eq!(dash.police.notoriety, 21);
    assert!(dash.police.jailed);
    assert!(dash.police.lawyer_active);
    assert!(dash.police.lay_low_active);
    assert_eq!(dash.police.investigations.len(), 1);
    assert_eq!(dash.police.investigations[0].stage, "raid_squad");
    assert!(
        dash.police
            .log
            .iter()
            .any(|record| record.kind == "investigation")
            || saved.police_log.is_empty()
    );
}

// ---------------------------------------------------------------------------
// 9. 60-day balance reports
// ---------------------------------------------------------------------------

fn collect_corner_bar(dir: &Path) -> i64 {
    match collect_income(
        dir,
        &CollectIncomeRequest {
            target_kind: "business".to_owned(),
            target_id: "biz-corner-bar".to_owned(),
        },
    ) {
        Ok(result) => result.notice.collected_cents,
        Err(_) => 0,
    }
}

#[derive(Debug, Default)]
struct ReportNumbers {
    hash: String,
    wallet_start: i64,
    wallet_end: i64,
    income_collected: i64,
    spent_total: i64,
    spent_bribes: i64,
    spent_lawyers: i64,
    spent_jail: i64,
    arrests: u32,
    jail_days: u32,
    crimes_done: u32,
    crimes_failed: u32,
    notoriety: u32,
    district_heat_end: u32,
    investigations: usize,
    raids: usize,
    raid_shutdowns: usize,
    raid_cash: usize,
    raid_guards: usize,
    raid_arrests: usize,
    shutdown_days: i64,
    raid_loss_cents: i64,
    bribe_count: usize,
    lay_low_count: usize,
    lawyer_count: usize,
    business_still_owned: bool,
    active_businesses: usize,
    pending_end: i64,
}

fn run_reckless(dir: &Path) -> ReportNumbers {
    new_world(dir);
    let wallet_start = wallet(&save_of(dir));
    let mut income_collected = 0i64;
    let spent_total = 0i64;
    let mut crimes_done = 0u32;
    let mut crimes_failed = 0u32;
    let bribe_count = 0usize;
    let lay_low_count = 0usize;
    let lawyer_count = 0usize;
    for _day in 0..60 {
        let before = save_of(dir);
        let tick = before.tick;
        let jailed = before.character.jail_until_tick > tick;
        if !jailed {
            let _ = start_job(
                dir,
                &StartJobRequest {
                    crime_id: "pickpocket".to_owned(),
                    district_id: Some("lantern_quarter".to_owned()),
                },
            );
        }
        let after_job = save_of(dir);
        if after_job.crimes_done > crimes_done {
            crimes_done = after_job.crimes_done;
        }
        if after_job.crimes_failed > crimes_failed {
            crimes_failed = after_job.crimes_failed;
        }
        if !save_of(dir)
            .character
            .jail_until_tick
            .gt(&save_of(dir).tick)
        {
            let got = collect_corner_bar(dir);
            income_collected += got;
        }
        advance_ticks(dir, TICKS_PER_DAY);
    }
    // Count jail days from the log of arrests and raid outcome records instead
    // of counting the same term repeatedly while it counts down.
    let save = save_of(dir);
    let mut raid_shutdowns = 0usize;
    let mut raid_cash = 0usize;
    let mut raid_guards = 0usize;
    let mut raid_arrests = 0usize;
    let mut raid_loss_cents = 0i64;
    let mut raids = 0usize;
    let mut shutdown_days = 0i64;
    for record in &save.police_log {
        match record.outcome.as_str() {
            "player_arrested" => {
                if record.kind == "raid" {
                    raid_arrests += 1;
                }
            }
            "business_shutdown" => {
                raid_shutdowns += 1;
                shutdown_days += 3;
                raid_loss_cents += record.cost_cents;
            }
            "cash_seized" => {
                raid_cash += 1;
                raid_loss_cents += record.cost_cents;
            }
            "guard_arrested" => {
                raid_guards += 1;
                raid_loss_cents += record.cost_cents;
            }
            _ => {}
        }
        if record.kind == "raid" {
            raids += 1;
        }
    }
    // Track charged jail days by summing the charges in the police log.
    let mut charged_jail_days = 0u32;
    for record in &save.police_log {
        if record.outcome == "player_arrested"
            && let Some(days) = parse_leading_days(&record.cost_label)
        {
            charged_jail_days += days;
        }
    }
    let businesses = get_businesses_screen(dir).expect("businesses screen");
    let (active_businesses, business_still_owned) = match businesses {
        me_app::BusinessesScreen::Ready { businesses, .. } => (
            businesses.iter().filter(|b| b.active).count(),
            businesses.iter().any(|b| b.id == "biz-corner-bar"),
        ),
        me_app::BusinessesScreen::NeedsWorld => (0, false),
    };
    let hash = me_core::hash_canonical(&save).expect("hash").to_hex();
    let report = ReportNumbers {
        hash,
        wallet_start,
        wallet_end: wallet(&save),
        income_collected,
        spent_total,
        spent_bribes: 0,
        spent_lawyers: 0,
        spent_jail: 0,
        arrests: save.arrests,
        jail_days: charged_jail_days,
        crimes_done,
        crimes_failed,
        notoriety: save.notoriety,
        district_heat_end: save
            .district_heat
            .get("lantern_quarter")
            .copied()
            .unwrap_or(0),
        investigations: save.investigations.len(),
        raids,
        raid_shutdowns,
        raid_cash,
        raid_guards,
        raid_arrests,
        shutdown_days,
        raid_loss_cents,
        bribe_count,
        lay_low_count,
        lawyer_count,
        business_still_owned,
        active_businesses,
        pending_end: balance(&save, &business_pending_account("biz-corner-bar")),
    };
    print_report("RECKLESS", &report);
    report
}

fn parse_leading_days(label: &str) -> Option<u32> {
    label
        .split_whitespace()
        .next()
        .and_then(|first| first.parse::<u32>().ok())
}

fn print_report(label: &str, self_: &ReportNumbers) {
    println!(
        "60-DAY {label} REPORT seed {SEED} hash {}; wallet {} -> {} cents; collected income {} cents; spent {} cents (bribes {}, lawyers {}, jail {}) ; arrests {}; charged jail days {}; crimes done {} failed {}; raids {} (shutdown {}, cash {}, guard {}, player arrest {}); shutdown days {}; passive police losses {} cents; bribes {}; lay lows {}; lawyers {}; notoriety {}; heat end {}; investigations live {}; businesses owned {} active {}; pending {} cents",
        self_.hash,
        self_.wallet_start,
        self_.wallet_end,
        self_.income_collected,
        self_.spent_total,
        self_.spent_bribes,
        self_.spent_lawyers,
        self_.spent_jail,
        self_.arrests,
        self_.jail_days,
        self_.crimes_done,
        self_.crimes_failed,
        self_.raids,
        self_.raid_shutdowns,
        self_.raid_cash,
        self_.raid_guards,
        self_.raid_arrests,
        self_.shutdown_days,
        self_.raid_loss_cents,
        self_.bribe_count,
        self_.lay_low_count,
        self_.lawyer_count,
        self_.notoriety,
        self_.district_heat_end,
        self_.investigations,
        self_.business_still_owned,
        self_.active_businesses,
        self_.pending_end
    );
}

fn run_careful(dir: &Path) -> ReportNumbers {
    new_world(dir);
    let wallet_start = wallet(&save_of(dir));
    let mut income_collected = 0i64;
    let mut spent_bribes = 0i64;
    let mut spent_lawyers = 0i64;
    let spent_jail = 0i64;
    let mut bribe_count = 0usize;
    let mut lay_low_count = 0usize;
    let mut lawyer_count = 0usize;
    let mut crimes_done = 0u32;
    let mut crimes_failed = 0u32;
    for _day in 0..60 {
        let dash = dashboard_of(dir);
        let save = save_of(dir);
        // Careful always keeps legal cover on retainer when affordable.
        if dash.police.can_hire_lawyer
            && wallet(&save) >= dash.police.lawyer_cost_cents + 90_000
            && let Ok(result) = hire_lawyer(dir, &empty())
        {
            spent_lawyers += result.notice.cost_cents;
            lawyer_count += 1;
        }
        let dash = dashboard_of(dir);
        if let Some(inv) = dash.police.investigations.first() {
            if inv.can_bribe
                && wallet(&save_of(dir)) >= inv.bribe_cost_cents + 60_000
                && let Ok(result) = bribe_official(
                    dir,
                    &PoliceDistrictRequest {
                        district_id: inv.district_id.clone(),
                    },
                )
            {
                spent_bribes += result.notice.cost_cents;
                bribe_count += 1;
            } else if dash.police.can_lay_low && lay_low(dir, &empty()).is_ok() {
                lay_low_count += 1;
            }
        }
        let dash = dashboard_of(dir);
        let save = save_of(dir);
        let heat = save
            .district_heat
            .get("lantern_quarter")
            .copied()
            .unwrap_or(0);
        // Careful works a few quiet crimes but stops before anyone is watching
        // and lays low when heat climbs.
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
        let after_job = save_of(dir);
        crimes_done = after_job.crimes_done;
        crimes_failed = after_job.crimes_failed;
        let got = collect_corner_bar(dir);
        income_collected += got;
        advance_ticks(dir, TICKS_PER_DAY);
    }
    let spent_total = spent_bribes + spent_lawyers + spent_jail;
    let save = save_of(dir);
    let mut raids = 0usize;
    let mut raid_shutdowns = 0usize;
    let mut raid_cash = 0usize;
    let mut raid_guards = 0usize;
    let mut raid_arrests = 0usize;
    let mut shutdown_days = 0i64;
    let mut raid_loss_cents = 0i64;
    for record in &save.police_log {
        if record.kind == "raid" {
            raids += 1;
            match record.outcome.as_str() {
                "business_shutdown" => {
                    raid_shutdowns += 1;
                    shutdown_days += 3;
                    raid_loss_cents += record.cost_cents;
                }
                "cash_seized" => {
                    raid_cash += 1;
                    raid_loss_cents += record.cost_cents;
                }
                "guard_arrested" => {
                    raid_guards += 1;
                    raid_loss_cents += record.cost_cents;
                }
                "player_arrested" => raid_arrests += 1,
                _ => {}
            }
        }
    }
    let businesses = get_businesses_screen(dir).expect("businesses screen");
    let (active_businesses, business_still_owned) = match businesses {
        me_app::BusinessesScreen::Ready { businesses, .. } => (
            businesses.iter().filter(|b| b.active).count(),
            businesses.iter().any(|b| b.id == "biz-corner-bar"),
        ),
        me_app::BusinessesScreen::NeedsWorld => (0, false),
    };
    let hash = me_core::hash_canonical(&save).expect("hash").to_hex();
    let report = ReportNumbers {
        hash,
        wallet_start,
        wallet_end: wallet(&save),
        income_collected,
        spent_total,
        spent_bribes,
        spent_lawyers,
        spent_jail,
        arrests: save.arrests,
        jail_days: 0,
        crimes_done,
        crimes_failed,
        notoriety: save.notoriety,
        district_heat_end: save
            .district_heat
            .get("lantern_quarter")
            .copied()
            .unwrap_or(0),
        investigations: save.investigations.len(),
        raids,
        raid_shutdowns,
        raid_cash,
        raid_guards,
        raid_arrests,
        shutdown_days,
        raid_loss_cents,
        bribe_count,
        lay_low_count,
        lawyer_count,
        business_still_owned,
        active_businesses,
        pending_end: balance(&save, &business_pending_account("biz-corner-bar")),
    };
    print_report("CAREFUL", &report);
    report
}

#[test]
fn sixty_day_reckless_and_careful_reports_are_deterministic_and_bounded() {
    let first = tempfile::tempdir().expect("temp dir");
    let reckless_a = run_reckless(first.path());
    assert_eq!(
        reckless_a.hash, "a84714b35fc71bd9ab30175bcaac8799be8bc05f288a7995393ba9c733c1aa15",
        "seed 7 reckless report stays deterministic"
    );
    let save_a = save_of(first.path());
    assert_eq!(save_a.ledger.total_balance_cents(), 0);
    assert!(reckless_a.arrests >= 1, "reckless is caught");
    assert!(reckless_a.jail_days >= 1, "reckless is jailed");
    assert!(
        reckless_a.raid_shutdowns + reckless_a.raid_cash + reckless_a.raid_guards >= 1,
        "reckless loses income or cash to raids: {:?}",
        reckless_a
    );
    assert!(reckless_a.wallet_end > 0, "reckless is not wiped out");
    assert!(reckless_a.business_still_owned, "reckless keeps a business");
    assert!(reckless_a.raids >= 1, "heat leads to at least one raid");

    let third = tempfile::tempdir().expect("temp dir");
    let careful_a = run_careful(third.path());
    assert_eq!(
        careful_a.hash, "32faf1d68005f0a5b6c611e4ad21192ae19a44001be223bfe74ec1a2300a56c1",
        "seed 7 careful report stays deterministic"
    );
    let save_b = save_of(third.path());
    assert_eq!(save_b.ledger.total_balance_cents(), 0);
    assert_eq!(careful_a.arrests, 0, "careful stays out of jail");
    assert_eq!(careful_a.raids, 0, "careful answers every investigation");
    assert!(careful_a.spent_total > 0, "careful stays clean by spending");
    assert!(
        careful_a.spent_bribes + careful_a.spent_lawyers > 0,
        "careful spends on lawyers or bribes"
    );
    assert!(careful_a.wallet_end > 0, "careful is not wiped out");
    assert!(careful_a.business_still_owned);
    assert!(
        careful_a.wallet_end < careful_a.wallet_start + careful_a.income_collected,
        "careful pays for its cover"
    );
}
