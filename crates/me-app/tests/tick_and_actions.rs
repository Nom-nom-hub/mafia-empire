//! Integration tests for the tick pipeline, the Start a Job screen and the
//! Manage Business screen.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use me_app::{
    BusinessesScreen, CollectIncomeRequest, CreateWorldRequest, DashboardState, JobsScreen,
    StartJobRequest, WorldSave, advance_world, collect_income, create_solo_world, format_cents,
    get_businesses_screen, get_dashboard, get_jobs_screen, load_world, persist_world, start_job,
};
use me_content::seed_pack;
use me_core::crime::{CrimeCheck, CrimeTier, can_attempt_crime, resolve_crime};
use me_core::ranks::CriminalRank;
use me_core::rng::{RngDomain, RngStream};
use me_core::time::{TICK_MS, TICKS_PER_DAY};
use me_core::{AccountId, BasisPoints, Tick};

fn valid_request() -> CreateWorldRequest {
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
    let state = create_solo_world(dir, &valid_request()).expect("create world");
    assert!(matches!(state, DashboardState::Ready { .. }));
}

/// Pin the saved world clock to an exact tick (with matching wall time) and
/// persist it, so catch-up tests are deterministic.
fn pin_clock(dir: &Path, tick: u64, setup: impl FnOnce(&mut WorldSave)) -> WorldSave {
    let mut loaded = load_world(dir).expect("load").expect("world exists");
    let mut save = loaded.save;
    save.tick = tick;
    save.now_ms = tick * TICK_MS;
    save.max_seen_ms = tick * TICK_MS;
    setup(&mut save);
    persist_world(&mut loaded.store, &mut save, dir).expect("persist pinned world");
    save
}

fn real_tick() -> u64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_millis() as u64;
    now / TICK_MS
}

fn copy_world(from: &Path, to: &Path) {
    std::fs::create_dir_all(to.join("worlds")).expect("worlds dir");
    std::fs::copy(me_app::world_path(from), me_app::world_path(to)).expect("copy world file");
}

#[test]
fn offline_three_hours_equals_three_hours_of_live_ticks() {
    let live_dir = tempfile::tempdir().expect("temp dir");
    let offline_dir = tempfile::tempdir().expect("temp dir");
    new_world(live_dir.path());

    // 30 ticks before a day boundary, so three hours crosses midnight once.
    let created = load_world(live_dir.path())
        .expect("load")
        .expect("world")
        .save
        .tick;
    let midnight_base = (created / TICKS_PER_DAY) * TICKS_PER_DAY;
    let t0 = midnight_base + TICKS_PER_DAY - 30;

    let pinned = pin_clock(live_dir.path(), t0, |save| {
        save.events[0].ends_tick = t0 + 100;
        save.events[1].ends_tick = t0 + 150;
        save.crime_cooldowns
            .insert("pickpocket".to_owned(), t0 + 50);
        save.character.heat = 200;
        save.character.jail_until_tick = t0 + 20;
    });
    // Same starting state in the second folder: copy the world file.
    copy_world(live_dir.path(), offline_dir.path());

    // Offline: one catch-up of 180 ticks in one go.
    let target = (t0 + 180) * TICK_MS;
    let mut offline_loaded = load_world(offline_dir.path())
        .expect("load")
        .expect("world");
    let offline_info = advance_world(&offline_loaded.store, &mut offline_loaded.save, target)
        .expect("offline catch-up");
    assert_eq!(offline_info.advanced_ticks, 180);
    assert!(!offline_info.offline_capped);
    assert_eq!(offline_info.skipped_ticks, 0);
    assert_eq!(offline_info.events_ended, 2);
    assert_eq!(offline_info.cooldowns_expired, 1);
    assert!(offline_info.jail_released);
    assert!(offline_info.heat_decayed > 0);
    let offline_hash = persist_world(
        &mut offline_loaded.store,
        &mut offline_loaded.save,
        offline_dir.path(),
    )
    .expect("persist offline");

    // Live: the same 180 ticks, one tick per call.
    let mut live_loaded = load_world(live_dir.path()).expect("load").expect("world");
    for step in 1..=180u64 {
        let info = advance_world(
            &live_loaded.store,
            &mut live_loaded.save,
            (t0 + step) * TICK_MS,
        )
        .expect("live tick");
        assert_eq!(info.advanced_ticks, 1);
    }
    let live_hash = persist_world(
        &mut live_loaded.store,
        &mut live_loaded.save,
        live_dir.path(),
    )
    .expect("persist live");

    assert_eq!(live_hash, offline_hash, "same state hash for both paths");
    assert_eq!(
        offline_loaded.save, live_loaded.save,
        "3 hours offline must equal 3 hours of live ticks"
    );

    // Effects that must have happened in both worlds.
    let save = &live_loaded.save;
    assert_eq!(save.tick, t0 + 180);
    assert!(save.events.is_empty(), "both events ended");
    assert!(save.crime_cooldowns.is_empty(), "cooldown expired");
    assert_eq!(save.character.jail_until_tick, 0, "jail term ended");
    assert_eq!(
        save.character.heat,
        pinned.character.heat - 120,
        "daily decay"
    );
    // Daily income for both owned businesses is waiting in holding accounts.
    let corner = save
        .businesses
        .iter()
        .find(|b| b.id == "biz-corner-bar")
        .expect("corner bar")
        .net_cents_per_day;
    let chop = save
        .businesses
        .iter()
        .find(|b| b.id == "biz-chop-shop")
        .expect("chop shop")
        .net_cents_per_day;
    assert_eq!(
        save.ledger
            .balance(&AccountId::from("biz-corner-bar:pending"))
            .expect("pending")
            .cents(),
        corner + 7_200,
        "pending is posted income before the $72 role payroll"
    );
    assert_eq!(
        save.ledger
            .balance(&AccountId::from("biz-chop-shop:pending"))
            .expect("pending")
            .cents(),
        chop + 6_000,
        "pending is posted income before the $60 role payroll"
    );
    assert_eq!(
        save.ledger.total_balance_cents(),
        0,
        "ledger stays balanced"
    );
    let titles: Vec<&str> = save.activity.iter().map(|a| a.title.as_str()).collect();
    assert!(titles.iter().any(|t| t.contains("Daily income posted")));
    assert!(titles.iter().any(|t| t.contains("Released from jail")));
    assert!(titles.iter().any(|t| t.ends_with("ended")));
}

#[test]
fn offline_cap_stops_at_eight_hours_and_says_so() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());

    // Pin the world to 20 hours behind the real clock.
    let now_tick = real_tick();
    let t0 = now_tick.saturating_sub(20 * 60);
    pin_clock(dir.path(), t0, |_| {});

    let DashboardState::Ready { dashboard, load } =
        get_dashboard(dir.path()).expect("dashboard call")
    else {
        panic!("expected a ready dashboard");
    };
    assert_eq!(load.advanced_ticks, 480, "capped at 8 hours");
    assert!(load.offline_capped);
    assert_eq!(load.skipped_ticks, 1200 - 480);
    let label = load.catch_up_label.as_deref().unwrap_or("");
    assert!(
        label.contains("8 hour offline cap"),
        "label says so: {label}"
    );
    assert!(
        label.contains("720 ticks"),
        "label counts skipped ticks: {label}"
    );
    assert_eq!(dashboard.world.tick, t0 + 480);

    // The new time and hash are saved: a second call does not credit more.
    let DashboardState::Ready {
        dashboard: again,
        load: second,
    } = get_dashboard(dir.path()).expect("second dashboard call")
    else {
        panic!("expected a ready dashboard");
    };
    assert_eq!(second.advanced_ticks, 0);
    assert!(!second.offline_capped);
    assert_eq!(again.world.tick, t0 + 480);
    assert_eq!(second.state_hash, load.state_hash);
}

#[test]
fn clock_rollback_moves_nothing() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    // Pin the world 10,000 ticks ahead of the real clock.
    let future = real_tick() + 10_000;
    let pinned = pin_clock(dir.path(), future, |_| {});
    let DashboardState::Ready { dashboard, load } =
        get_dashboard(dir.path()).expect("dashboard call")
    else {
        panic!("expected a ready dashboard");
    };
    assert_eq!(load.advanced_ticks, 0);
    assert!(!load.offline_capped);
    assert_eq!(dashboard.world.tick, pinned.tick);
}

#[test]
fn daily_income_posts_through_ledger_and_collect_moves_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let created = load_world(dir.path())
        .expect("load")
        .expect("world")
        .save
        .tick;
    let midnight_base = (created / TICKS_PER_DAY) * TICKS_PER_DAY;
    let t0 = midnight_base + TICKS_PER_DAY - 2;
    pin_clock(dir.path(), t0, |_| {});

    // Advance past midnight: one day of income is posted.
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    let info = advance_world(&loaded.store, &mut loaded.save, (t0 + 5) * TICK_MS).expect("advance");
    assert!(info.income_posted_cents > 0);
    let wallet_before = loaded
        .save
        .ledger
        .balance(&AccountId::from("wallet:char-1"))
        .expect("wallet")
        .cents();
    let treasury_before = loaded
        .save
        .ledger
        .balance(&AccountId::from("org:org-player"))
        .expect("treasury")
        .cents();
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist");

    let BusinessesScreen::Ready {
        businesses,
        properties,
        summary,
        total_pending_display,
        ..
    } = get_businesses_screen(dir.path()).expect("businesses screen")
    else {
        panic!("expected ready businesses screen");
    };
    assert_eq!(businesses.len(), 2);
    assert!(properties.is_empty(), "starter world owns no property");
    assert!(summary.contains("2 businesses"));
    let bar = businesses
        .iter()
        .find(|b| b.id == "biz-corner-bar")
        .expect("bar");
    let shop = businesses
        .iter()
        .find(|b| b.id == "biz-chop-shop")
        .expect("shop");
    let bar_posted = bar.income_per_day_cents + 7_200;
    let shop_posted = shop.income_per_day_cents + 6_000;
    assert_eq!(bar.pending_cents, bar_posted, "posted before role payroll");
    assert!(bar.can_collect);
    assert_eq!(
        shop.pending_cents, shop_posted,
        "posted before role payroll"
    );
    assert_eq!(bar.destination_label, "Wallet");
    assert_eq!(shop.destination_label, "Crew treasury");
    assert_eq!(
        total_pending_display,
        format_cents(bar.pending_cents + shop.pending_cents)
    );
    assert!(bar.collect_label.starts_with("Collect $"));

    // Collect the bar's income: it moves to the wallet through the ledger.
    let result = collect_income(
        dir.path(),
        &CollectIncomeRequest {
            target_kind: "business".to_owned(),
            target_id: "biz-corner-bar".to_owned(),
        },
    )
    .expect("collect bar");
    assert_eq!(result.notice.collected_cents, bar_posted);
    assert!(result.notice.ledger_tx_id.starts_with("collect-"));
    assert_eq!(result.notice.destination_label, "Wallet");
    let BusinessesScreen::Ready {
        businesses: after, ..
    } = result.screen
    else {
        panic!("expected ready screen after collect");
    };
    let bar_after = after
        .iter()
        .find(|b| b.id == "biz-corner-bar")
        .expect("bar");
    assert_eq!(bar_after.pending_cents, 0);
    assert!(!bar_after.can_collect);

    let reloaded = load_world(dir.path()).expect("load").expect("world").save;
    assert_eq!(
        reloaded
            .ledger
            .balance(&AccountId::from("wallet:char-1"))
            .expect("wallet")
            .cents(),
        wallet_before + bar_posted
    );
    assert_eq!(reloaded.ledger.total_balance_cents(), 0);

    // A second collect has nothing to move and says so in plain words.
    let error = collect_income(
        dir.path(),
        &CollectIncomeRequest {
            target_kind: "business".to_owned(),
            target_id: "biz-corner-bar".to_owned(),
        },
    )
    .expect_err("nothing left to collect");
    assert!(error.to_string().contains("no income to collect"));

    // Collect the crew shop: its income goes to the crew treasury.
    let shop_result = collect_income(
        dir.path(),
        &CollectIncomeRequest {
            target_kind: "business".to_owned(),
            target_id: "biz-chop-shop".to_owned(),
        },
    )
    .expect("collect shop");
    assert_eq!(shop_result.notice.collected_cents, shop_posted);
    assert_eq!(shop_result.notice.destination_label, "Crew treasury");
    let reloaded = load_world(dir.path()).expect("load").expect("world").save;
    assert_eq!(
        reloaded
            .ledger
            .balance(&AccountId::from("org:org-player"))
            .expect("treasury")
            .cents(),
        treasury_before + shop_posted
    );
    assert_eq!(
        reloaded
            .ledger
            .balance(&AccountId::from("wallet:char-1"))
            .expect("wallet")
            .cents(),
        wallet_before + bar_posted,
        "crew income does not go to the wallet"
    );
    assert_eq!(reloaded.ledger.total_balance_cents(), 0);
    assert_eq!(
        result.notice.state_hash.len(),
        64,
        "state hash is saved and returned"
    );
}

#[test]
fn jobs_screen_shows_real_catalogue_filtered_by_what_the_player_can_do() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let JobsScreen::Ready { jobs, .. } = get_jobs_screen(dir.path()).expect("jobs screen") else {
        panic!("expected ready jobs screen");
    };
    let pack = seed_pack();
    assert_eq!(jobs.jobs.len(), pack.crimes.len());
    assert_eq!(jobs.available_count, 19, "street jobs are open at start");
    assert_eq!(jobs.locked_count, 22);
    assert!(
        jobs.summary.contains("19 jobs are open"),
        "{}",
        jobs.summary
    );
    assert!(jobs.recent.is_empty());
    assert!(jobs.jail_notice.is_none());

    for view in &jobs.jobs {
        let def = pack
            .crimes
            .iter()
            .find(|c| c.id == view.def_id)
            .expect("crime def exists");
        let rank = CriminalRank::from_xp(250);
        let tier = CrimeTier::from_number(def.tier).expect("tier");
        assert_eq!(
            view.available,
            view.requirements.iter().all(|r| r.met),
            "{}",
            def.id
        );
        let rank_ok = can_attempt_crime(rank, tier);
        assert_eq!(view.requirements[0].key, "rank");
        assert_eq!(view.requirements[0].met, rank_ok, "{}", def.id);
        assert_eq!(
            view.payout_min_display,
            format_cents(def.reward_cash_min_cents)
        );
        assert_eq!(
            view.payout_max_display,
            format_cents(def.reward_cash_max_cents)
        );
        assert_eq!(view.heat_gain, def.heat_gain);
        assert_eq!(view.xp_reward, def.reward_xp);
        assert!(view.success_chance_bps >= 500 && view.success_chance_bps <= 9_500);
        assert!(view.success_display.ends_with("% success"));
        assert!(view.risk_label.ends_with("% arrest risk"));
        assert!(!view.districts.is_empty());
        assert_eq!(view.districts.iter().filter(|d| d.selected).count(), 1);
        if !view.available {
            assert!(view.unavailable_reason.is_some(), "{}", def.id);
            assert!(view.requirements.iter().any(|r| !r.met));
        }
    }
    let pickpocket = jobs
        .jobs
        .iter()
        .find(|j| j.def_id == "pickpocket")
        .expect("pickpocket");
    assert!(pickpocket.available);
    assert_eq!(pickpocket.tier, 1);
    assert_eq!(pickpocket.cooldown_display, "Ready");
    let scam = jobs
        .jobs
        .iter()
        .find(|j| j.def_id == "wire_transfer_scam")
        .expect("scam");
    assert!(!scam.available);
    assert!(
        scam.unavailable_reason
            .as_deref()
            .unwrap_or("")
            .contains("Rank")
    );
    let shakedown = jobs
        .jobs
        .iter()
        .find(|j| j.def_id == "dock_shakedown")
        .expect("shakedown");
    assert!(!shakedown.available);
    assert!(
        shakedown
            .unavailable_reason
            .as_deref()
            .unwrap_or("")
            .contains("Intimidation")
    );
    let crew_req = shakedown
        .requirements
        .iter()
        .find(|r| r.key == "crew")
        .expect("crew requirement");
    assert!(!crew_req.met);
    assert!(crew_req.label.contains("Crew screen"));
}

#[test]
fn start_job_resolves_through_rules_and_posts_real_money() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let pack = seed_pack();
    let def = pack
        .crimes
        .iter()
        .find(|c| c.id == "pickpocket")
        .expect("pickpocket");
    let mut tick = real_tick() + 100_000;

    let mut saw_success = false;
    let mut saw_failure = false;
    for _ in 0..80 {
        if saw_success && saw_failure {
            break;
        }
        // Clear any jail from an earlier arrest so one failed roll does not stop
        // the remaining rolls in this loop. The outcome assertions still run.
        pin_clock(dir.path(), tick, |save| {
            save.character.jail_until_tick = 0;
            save.energy = 100;
        });
        let JobsScreen::Ready { dashboard, .. } = get_jobs_screen(dir.path()).expect("jobs screen")
        else {
            panic!("expected ready jobs screen");
        };
        let before_cash = dashboard.resources.cash_cents;
        let before_heat = dashboard.character.heat;
        let before_xp = dashboard.character.xp;
        let outcome = start_job(
            dir.path(),
            &StartJobRequest {
                crime_id: "pickpocket".to_owned(),
                district_id: None,
            },
        )
        .expect("start job")
        .outcome;

        // The roll decides the outcome; nothing is faked.
        assert_eq!(outcome.success, outcome.roll < outcome.chance_bps);
        assert_eq!(
            outcome.cash_delta_cents,
            outcome.reward_cents - def.cash_cost_cents
        );
        assert_eq!(
            outcome.cash_after_display,
            format_cents(before_cash + outcome.cash_delta_cents)
        );
        assert_eq!(outcome.heat_after, before_heat + outcome.heat_added);
        assert_eq!(
            outcome.heat_added,
            if outcome.success {
                def.heat_gain
            } else {
                def.heat_gain / 2
            }
        );
        if outcome.success {
            saw_success = true;
            assert!(outcome.reward_cents >= def.reward_cash_min_cents);
            assert!(outcome.reward_cents <= def.reward_cash_max_cents);
            assert_eq!(outcome.xp_after, before_xp + u64::from(def.reward_xp));
            assert_eq!(outcome.xp_gained, u64::from(def.reward_xp));
            assert!(outcome.ledger_tx_id.is_some());
            assert_eq!(
                outcome.ledger_memo.as_deref(),
                Some("Job reward: Pickpocket")
            );
        } else {
            saw_failure = true;
            assert_eq!(outcome.reward_cents, 0);
            assert_eq!(outcome.xp_gained, 0);
            assert_eq!(outcome.xp_after, before_xp);
            if def.cash_cost_cents > 0 {
                assert_eq!(outcome.ledger_memo.as_deref(), Some("Job cost: Pickpocket"));
            } else {
                assert!(outcome.ledger_tx_id.is_none());
            }
        }
        assert!(outcome.notification_title.is_some());
        assert_eq!(
            outcome.notification_title.as_deref(),
            Some(if outcome.success {
                "Job complete: Pickpocket"
            } else if outcome.arrested {
                "Arrested: Pickpocket"
            } else {
                "Job failed: Pickpocket"
            })
        );
        let loaded = load_world(dir.path()).expect("load").expect("world");
        assert_eq!(loaded.save.ledger.total_balance_cents(), 0);
        assert_eq!(outcome.state_hash, loaded.load.state_hash);
        assert!(
            loaded
                .save
                .notifications
                .iter()
                .any(|n| Some(&n.title) == outcome.notification_title.as_ref())
        );
        assert!(
            loaded.save.crime_cooldowns.is_empty(),
            "pickpocket has no cooldown"
        );
        tick += 1_000;
    }
    assert!(
        saw_success,
        "pickpocket must succeed at least once in 80 tries"
    );
    assert!(
        saw_failure,
        "pickpocket must fail at least once in 80 tries"
    );
}

#[test]
fn failed_job_can_end_in_arrest_and_block_work_until_release() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let pack = seed_pack();
    let def = pack
        .crimes
        .iter()
        .find(|c| c.id == "pickpocket")
        .expect("pickpocket");
    let seed = load_world(dir.path())
        .expect("load")
        .expect("world")
        .save
        .seed;

    // Find a tick where the rules roll fails and the arrest roll hits.
    let start = real_tick() + 1_000_000;
    let mut found = None;
    for candidate in start..start + 20_000 {
        let entity = format!("pickpocket:{candidate}:1");
        let check = CrimeCheck {
            base_bps: def.base_success_bps,
            attribute_value: 4, // streetwise from the test request
            difficulty: def.difficulty,
            skill_rank: 0,
            item_bonus_bps: 0,
            crew_bonus_bps: 0,
            heat_penalty_bps: 0,
        };
        let mut rng =
            RngStream::keyed(seed, Tick::from_ticks(candidate), RngDomain::Crime, &entity);
        let resolution = resolve_crime(&check, &mut rng).expect("resolve");
        if resolution.success {
            continue;
        }
        let mut arrest_rng = RngStream::keyed(
            seed,
            Tick::from_ticks(candidate),
            RngDomain::Crime,
            &format!("{entity}:arrest"),
        );
        if arrest_rng.chance(BasisPoints::from_bps(def.arrest_chance_bps)) {
            found = Some(candidate);
            break;
        }
    }
    let tick = found.expect("a failing tick with an arrest exists in 20,000 tries");
    pin_clock(dir.path(), tick, |save| {
        save.job_counter = 0;
        save.crime_cooldowns.clear();
        save.energy = 100;
    });

    let run = start_job(
        dir.path(),
        &StartJobRequest {
            crime_id: "pickpocket".to_owned(),
            district_id: None,
        },
    )
    .expect("start job");
    let outcome = &run.outcome;
    assert!(!outcome.success);
    assert!(outcome.arrested);
    assert_eq!(outcome.result, "arrested");
    assert_eq!(outcome.headline, "Arrested");
    assert!(run.dashboard.character.jailed);
    assert!(run.dashboard.character.jail_remaining_display.is_some());
    assert!(run.jobs.jail_notice.is_some());
    assert_eq!(run.jobs.available_count, 0);
    let until = outcome.jailed_until_tick.expect("jail release tick");
    assert_eq!(
        until,
        tick + 1440,
        "one day for 0 evidence and wanted level 0"
    );
    assert!(outcome.jail_display.is_some());
    assert_eq!(run.dashboard.counts.arrests, 1);

    let blocked = start_job(
        dir.path(),
        &StartJobRequest {
            crime_id: "pickpocket".to_owned(),
            district_id: None,
        },
    )
    .expect_err("jail blocks work");
    assert!(blocked.to_string().contains("jail"));

    // Once the release tick arrives, the tick pipeline frees the character.
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    let mut released = false;
    for step in 1..=4u64 {
        let info = advance_world(
            &loaded.store,
            &mut loaded.save,
            (tick + 361 * step) * TICK_MS,
        )
        .expect("catch up toward release");
        released |= info.jail_released;
    }
    assert!(released);
    assert_eq!(loaded.save.character.jail_until_tick, 0);
}

#[test]
fn job_cooldown_blocks_repeat_and_expires_with_the_tick_pipeline() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let pack = seed_pack();
    let def = pack
        .crimes
        .iter()
        .find(|c| c.id == "dock_shakedown")
        .expect("dock shakedown");
    // A fixed future tick keeps the outcome deterministic on every machine.
    let tick = 100_000_000;
    pin_clock(dir.path(), tick, |save| {
        // A fixed seed makes the job outcome (and any arrest roll) stable.
        save.seed = 1;
        save.skills.insert("intimidation".to_owned(), 1);
        save.helpers.push(me_app::HelperSave {
            id: "helper-1".to_owned(),
            def_id: "muscle".to_owned(),
            name: "Nico Falco".to_owned(),
            role: "Muscle".to_owned(),
            skill_id: "intimidation".to_owned(),
            skill_rank: 1,
            training_ticks: 0,
            assigned_crime: Some("dock_shakedown".to_owned()),
            hired_tick: tick,
        });
    });

    let JobsScreen::Ready { jobs, .. } = get_jobs_screen(dir.path()).expect("jobs screen") else {
        panic!("expected ready jobs screen");
    };
    let shakedown = jobs
        .jobs
        .iter()
        .find(|j| j.def_id == "dock_shakedown")
        .expect("shakedown");
    assert!(shakedown.available, "one helper opens the two-man job");
    assert_eq!(
        shakedown
            .districts
            .iter()
            .find(|d| d.selected)
            .map(|d| d.id.as_str()),
        Some("harbor_row")
    );

    let outcome = start_job(
        dir.path(),
        &StartJobRequest {
            crime_id: "dock_shakedown".to_owned(),
            district_id: Some("harbor_row".to_owned()),
        },
    )
    .expect("start shakedown")
    .outcome;
    let cooldown = if outcome.success {
        u64::from(def.cooldown_ticks)
    } else {
        u64::from(def.cooldown_ticks / 2)
    };
    let loaded = load_world(dir.path()).expect("load").expect("world");
    assert_eq!(
        loaded.save.crime_cooldowns.get("dock_shakedown"),
        Some(&(tick + cooldown))
    );
    let blocked = start_job(
        dir.path(),
        &StartJobRequest {
            crime_id: "dock_shakedown".to_owned(),
            district_id: Some("harbor_row".to_owned()),
        },
    )
    .expect_err("cooldown blocks a repeat");
    assert!(blocked.to_string().contains("on cooldown"), "{blocked}");

    // The tick pipeline clears the cooldown when the ready tick arrives.
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    let info = advance_world(&loaded.store, &mut loaded.save, (tick + cooldown) * TICK_MS)
        .expect("advance past cooldown");
    assert_eq!(info.cooldowns_expired, 1);
    assert!(loaded.save.crime_cooldowns.is_empty());
}
