//! Integration tests for the crew helpers and skills, and for property buying,
//! property income through the tick pipeline and property collection.

use std::path::Path;

use me_app::{
    AssignHelperRequest, BusinessesScreen, BuyPropertyRequest, CollectIncomeRequest,
    CreateWorldRequest, CrewScreen, DashboardState, HireHelperRequest, JobsScreen,
    PropertiesScreen, StartJobRequest, TrainHelperRequest, TrainSkillRequest, WorldSave,
    assign_helper, buy_property, collect_income, create_solo_world, get_businesses_screen,
    get_crew_screen, get_dashboard, get_jobs_screen, get_properties_screen, hire_helper,
    load_world, persist_world, start_job, train_helper, train_skill,
};
use me_content::seed_pack;
use me_core::AccountId;
use me_core::time::{TICK_MS, TICKS_PER_DAY};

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

/// Fixed engine clock used by every test in this file: midday on day 20,000.
/// It never crosses a day boundary, so tests are deterministic.
const FIXED_TICK: u64 = 20_000 * TICKS_PER_DAY + 360;

fn new_world(dir: &Path) {
    me_app::set_engine_clock_ms(Some(FIXED_TICK * TICK_MS));
    let state = create_solo_world(dir, &valid_request()).expect("create world");
    assert!(matches!(state, DashboardState::Ready { .. }));
}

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

fn wallet(dir: &Path) -> i64 {
    let save = load_world(dir).expect("load").expect("world").save;
    save.ledger
        .balance(&AccountId::from("wallet:char-1"))
        .expect("wallet")
        .cents()
}

fn assert_ledger_balanced(dir: &Path) {
    let save = load_world(dir).expect("load").expect("world").save;
    assert_eq!(save.ledger.total_balance_cents(), 0, "ledger total is zero");
}

#[test]
fn fresh_world_locked_jobs_say_what_is_missing_and_how_to_get_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let JobsScreen::Ready { jobs, .. } = get_jobs_screen(dir.path()).expect("jobs screen") else {
        panic!("expected ready jobs screen");
    };
    assert_eq!(jobs.available_count, 19);

    let shakedown = jobs
        .jobs
        .iter()
        .find(|job| job.def_id == "dock_shakedown")
        .expect("dock shakedown");
    assert!(!shakedown.available);
    let skill = shakedown
        .requirements
        .iter()
        .find(|r| r.key == "skill")
        .expect("skill requirement");
    assert!(!skill.met);
    assert!(skill.label.contains("Intimidation"), "{}", skill.label);
    assert!(skill.label.contains("rank 1"), "{}", skill.label);
    assert!(skill.label.contains("Crew screen"), "{}", skill.label);
    let crew = shakedown
        .requirements
        .iter()
        .find(|r| r.key == "crew")
        .expect("crew requirement");
    assert!(!crew.met);
    assert!(crew.label.contains("Dock Shakedown"), "{}", crew.label);
    assert!(crew.label.contains("Crew screen"), "{}", crew.label);
    // The reason names the first missing thing and tells the player where to go.
    let reason = shakedown.unavailable_reason.as_deref().unwrap_or("");
    assert!(reason.contains("Intimidation"), "{reason}");
    assert!(reason.contains("Crew screen"), "{reason}");

    let scam = jobs
        .jobs
        .iter()
        .find(|job| job.def_id == "wire_transfer_scam")
        .expect("wire transfer scam");
    assert!(!scam.available);
    let rank = scam
        .requirements
        .iter()
        .find(|r| r.key == "rank")
        .expect("rank requirement");
    assert!(!rank.met);
    assert!(rank.label.contains("Runner"), "{}", rank.label);
    assert!(rank.label.contains("XP"), "{}", rank.label);
    assert!(rank.label.contains("Start a Job"), "{}", rank.label);
    // The only other unmet requirement is the upfront cost (the wallet is short
    // only after spending; at the start the wallet holds $25,000).
    let cost = scam
        .requirements
        .iter()
        .find(|r| r.key == "cost")
        .expect("cost requirement");
    assert!(cost.met, "{}", cost.label);
    let reason = scam.unavailable_reason.as_deref().unwrap_or("");
    assert!(reason.contains("Runner"), "{reason}");
}

#[test]
fn train_skill_hire_helper_and_assign_open_dock_shakedown() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    assert_eq!(wallet(dir.path()), 2_500_000);

    // Train Intimidation to rank 1: $250 leaves the wallet through the ledger.
    let trained = train_skill(
        dir.path(),
        &TrainSkillRequest {
            skill_id: "intimidation".to_owned(),
        },
    )
    .expect("train skill");
    assert_eq!(trained.notice.action, "skill");
    assert_eq!(trained.notice.amount_display.as_deref(), Some("$250.00"));
    assert_eq!(
        trained.notice.ledger_tx_id.as_deref(),
        Some("skill-intimidation-1")
    );
    assert_eq!(trained.notice.state_hash.len(), 64);
    assert_eq!(wallet(dir.path()), 2_500_000 - 25_000);
    let CrewScreen::Ready { crew, .. } = get_crew_screen(dir.path()).expect("crew screen") else {
        panic!("expected ready crew screen");
    };
    let intimidation = crew
        .skills
        .iter()
        .find(|skill| skill.id == "intimidation")
        .expect("intimidation");
    assert_eq!(intimidation.rank, 1);
    assert_eq!(intimidation.max_rank, 5);
    assert_eq!(intimidation.next_rank, Some(2));
    assert!(intimidation.can_train, "wallet still covers rank 2");
    assert_eq!(crew.helpers.len(), 0);
    assert_eq!(crew.recruit.len(), 2);

    // Dock Shakedown now only needs a helper assigned.
    let JobsScreen::Ready { jobs, .. } = get_jobs_screen(dir.path()).expect("jobs screen") else {
        panic!("expected jobs");
    };
    let shakedown = jobs
        .jobs
        .iter()
        .find(|job| job.def_id == "dock_shakedown")
        .expect("shakedown");
    assert!(!shakedown.available);
    assert!(
        shakedown
            .requirements
            .iter()
            .all(|r| r.met || r.key == "crew")
    );
    assert_eq!(
        shakedown.success_chance_bps, 2_750,
        "base 5500 + (charisma 5 - difficulty 35) * 100 + skill rank 1 * 250"
    );

    // Hire a Muscle helper: $1,500 leaves the wallet through the ledger.
    let hired = hire_helper(
        dir.path(),
        &HireHelperRequest {
            helper_def_id: "muscle".to_owned(),
        },
    )
    .expect("hire helper");
    assert_eq!(hired.notice.action, "hire");
    assert_eq!(hired.notice.amount_display.as_deref(), Some("$1,500.00"));
    assert_eq!(hired.notice.ledger_tx_id.as_deref(), Some("hire-helper-1"));
    assert_eq!(wallet(dir.path()), 2_475_000 - 150_000);
    let CrewScreen::Ready { dashboard, .. } = &hired.screen else {
        panic!("expected ready crew screen");
    };
    assert_eq!(dashboard.organization.as_ref().unwrap().member_count, 2);
    let CrewScreen::Ready { crew, .. } = get_crew_screen(dir.path()).expect("crew screen") else {
        panic!("expected crew");
    };
    assert_eq!(crew.helpers.len(), 1);
    assert_eq!(crew.assigned_count, 0);
    let helper = &crew.helpers[0];
    assert_eq!(helper.id, "helper-1");
    assert_eq!(helper.name, "Nico Falco");
    assert_eq!(helper.role, "Muscle");
    assert_eq!(helper.skill_id, "intimidation");
    assert_eq!(helper.skill_rank, 1);
    assert_eq!(helper.training_ticks, 0);
    assert_eq!(helper.training_needed, 360);
    assert!(helper.assigned_crime.is_none());
    assert!(!crew.assignments.is_empty());
    let shakedown_slot = crew
        .assignments
        .iter()
        .find(|slot| slot.crime_id == "dock_shakedown")
        .expect("dock shakedown assignment slot");
    assert_eq!(shakedown_slot.assigned_count, 0);
    assert_ledger_balanced(dir.path());

    // Assign the helper to Dock Shakedown: the job opens.
    let assigned = assign_helper(
        dir.path(),
        &AssignHelperRequest {
            helper_id: "helper-1".to_owned(),
            crime_id: Some("dock_shakedown".to_owned()),
        },
    )
    .expect("assign helper");
    assert_eq!(assigned.notice.action, "assign");
    assert!(assigned.notice.message.contains("Dock Shakedown"));
    let CrewScreen::Ready { crew, .. } = get_crew_screen(dir.path()).expect("crew screen") else {
        panic!("expected crew");
    };
    assert_eq!(crew.assigned_count, 1);
    assert_eq!(
        crew.helpers[0].assigned_label.as_deref(),
        Some("Dock Shakedown")
    );
    let shakedown_slot = crew
        .assignments
        .iter()
        .find(|slot| slot.crime_id == "dock_shakedown")
        .expect("dock shakedown assignment slot");
    assert_eq!(shakedown_slot.assigned_count, 1);
    assert_eq!(shakedown_slot.open_slots, 2);

    let JobsScreen::Ready { jobs, .. } = get_jobs_screen(dir.path()).expect("jobs screen") else {
        panic!("expected jobs");
    };
    let shakedown = jobs
        .jobs
        .iter()
        .find(|job| job.def_id == "dock_shakedown")
        .expect("shakedown");
    assert!(
        shakedown.available,
        "rank, skill, crew and district are met"
    );
    assert_eq!(jobs.available_count, 20);
    let crew_req = shakedown
        .requirements
        .iter()
        .find(|r| r.key == "crew")
        .expect("crew requirement");
    assert!(crew_req.met);
    assert!(
        crew_req.label.contains("1 helper(s) assigned"),
        "{}",
        crew_req.label
    );
    assert_eq!(
        shakedown.success_chance_bps, 2_900,
        "trained skill +250 and the assigned helper +150 crew bonus"
    );

    // The two-man job really runs and posts money through the ledger.
    let tick = FIXED_TICK + 5_000_000;
    pin_clock(dir.path(), tick, |save| {
        save.character.jail_until_tick = 0;
    });
    let run = start_job(
        dir.path(),
        &StartJobRequest {
            crime_id: "dock_shakedown".to_owned(),
            district_id: Some("harbor_row".to_owned()),
        },
    )
    .expect("start shakedown");
    assert_eq!(run.outcome.chance_bps, 2_900);
    assert_eq!(run.outcome.district_name, "Harbor Row");
    assert_ledger_balanced(dir.path());

    // Taking the helper off the job locks it again with the same clear reason.
    assign_helper(
        dir.path(),
        &AssignHelperRequest {
            helper_id: "helper-1".to_owned(),
            crime_id: None,
        },
    )
    .expect("unassign");
    let JobsScreen::Ready { jobs, .. } = get_jobs_screen(dir.path()).expect("jobs screen") else {
        panic!("expected jobs");
    };
    let shakedown = jobs
        .jobs
        .iter()
        .find(|job| job.def_id == "dock_shakedown")
        .expect("shakedown");
    assert!(!shakedown.available);
    assert!(
        shakedown
            .unavailable_reason
            .as_deref()
            .unwrap_or("")
            .contains("Crew screen")
    );
}

#[test]
fn helper_trains_over_time_and_with_pay() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    hire_helper(
        dir.path(),
        &HireHelperRequest {
            helper_def_id: "lookout".to_owned(),
        },
    )
    .expect("hire helper");
    assert_eq!(wallet(dir.path()), 2_500_000 - 120_000);

    let t0 = FIXED_TICK + 6_000_000;
    pin_clock(dir.path(), t0, |_| {});

    // Over time: 360 ticks of work give one skill rank.
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    let info = me_app::advance_world(&loaded.store, &mut loaded.save, (t0 + 360) * TICK_MS)
        .expect("advance");
    assert_eq!(info.helpers_trained, 1);
    let helper = &loaded.save.helpers[0];
    assert_eq!(helper.skill_rank, 2);
    assert_eq!(helper.training_ticks, 0);
    assert!(
        loaded
            .save
            .activity
            .iter()
            .any(|a| a.title.contains("trained on the job"))
    );
    let info = me_app::advance_world(&loaded.store, &mut loaded.save, (t0 + 720) * TICK_MS)
        .expect("advance");
    assert_eq!(info.helpers_trained, 1);
    assert_eq!(loaded.save.helpers[0].skill_rank, 3);
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist");

    // With pay: rank 4 costs 25,000 * 4 = $1,000 through the ledger.
    let before = wallet(dir.path());
    let paid = train_helper(
        dir.path(),
        &TrainHelperRequest {
            helper_id: "helper-1".to_owned(),
        },
    )
    .expect("train helper");
    assert_eq!(paid.notice.action, "train");
    assert_eq!(paid.notice.amount_display.as_deref(), Some("$1,000.00"));
    assert_eq!(
        paid.notice.ledger_tx_id.as_deref(),
        Some("helper-train-helper-1-4")
    );
    assert_eq!(wallet(dir.path()), before - 100_000);
    let CrewScreen::Ready { crew, .. } = get_crew_screen(dir.path()).expect("crew screen") else {
        panic!("expected crew");
    };
    assert_eq!(crew.helpers[0].skill_rank, 4);
    assert_eq!(crew.helpers[0].training_ticks, 0);

    // One more paid rank reaches the cap; then both training paths stop.
    train_helper(
        dir.path(),
        &TrainHelperRequest {
            helper_id: "helper-1".to_owned(),
        },
    )
    .expect("train to max");
    let loaded = load_world(dir.path()).expect("load").expect("world");
    assert_eq!(loaded.save.helpers[0].skill_rank, 5);
    let error = train_helper(
        dir.path(),
        &TrainHelperRequest {
            helper_id: "helper-1".to_owned(),
        },
    )
    .expect_err("max rank");
    assert!(error.to_string().contains("highest skill rank"), "{error}");

    let t1 = loaded.save.tick;
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    let info = me_app::advance_world(&loaded.store, &mut loaded.save, (t1 + 400) * TICK_MS)
        .expect("advance at max rank");
    assert_eq!(info.helpers_trained, 0);
    assert_eq!(loaded.save.helpers[0].skill_rank, 5);
    assert_eq!(loaded.save.helpers[0].training_ticks, 0);
    assert_ledger_balanced(dir.path());
}

#[test]
fn wire_transfer_scam_opens_after_rank_and_cash_are_reached() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let mut tick = FIXED_TICK + 7_000_000;
    let mut attempts = 0;
    loop {
        let save = load_world(dir.path()).expect("load").expect("world").save;
        if save.character.xp >= 900 {
            break;
        }
        assert!(
            attempts < 500,
            "pickpocket reaches Runner rank in real play"
        );
        tick += 400;
        pin_clock(dir.path(), tick, |save| {
            save.character.jail_until_tick = 0;
            save.character.heat = 0;
            save.notoriety = save.notoriety.max(8);
            save.crime_cooldowns.clear();
            save.energy = 100;
        });
        start_job(
            dir.path(),
            &StartJobRequest {
                crime_id: "pickpocket".to_owned(),
                district_id: None,
            },
        )
        .expect("pickpocket");
        attempts += 1;
    }
    let loaded = load_world(dir.path()).expect("load").expect("world");
    assert!(loaded.save.character.xp >= 900);
    assert!(loaded.save.crimes_done > 0);
    let dashboard = match get_dashboard(dir.path()).expect("dashboard") {
        DashboardState::Ready { dashboard, .. } => dashboard,
        DashboardState::NeedsWorld { .. } => panic!("world exists"),
    };
    assert_eq!(dashboard.character.rank_name, "Runner");

    // With Runner rank the scam is open: rank and cash requirements are met.
    let JobsScreen::Ready { jobs, .. } = get_jobs_screen(dir.path()).expect("jobs screen") else {
        panic!("expected jobs");
    };
    let scam = jobs
        .jobs
        .iter()
        .find(|job| job.def_id == "wire_transfer_scam")
        .expect("scam");
    assert!(scam.available, "reason: {:?}", scam.unavailable_reason);
    let rank = scam.requirements.iter().find(|r| r.key == "rank").unwrap();
    assert!(rank.met);
    assert_eq!(rank.label, "Rank: Runner or higher");
    assert_eq!(
        scam.requirements
            .iter()
            .find(|r| r.key == "cost")
            .unwrap()
            .label,
        "Upfront cost: $500.00"
    );

    // The scam runs; the $500 upfront cost leaves the wallet through the ledger.
    tick += 1_000;
    pin_clock(dir.path(), tick, |save| {
        save.character.jail_until_tick = 0;
        save.character.heat = 0;
    });
    let before = wallet(dir.path());
    let run = start_job(
        dir.path(),
        &StartJobRequest {
            crime_id: "wire_transfer_scam".to_owned(),
            district_id: None,
        },
    )
    .expect("start scam");
    assert_eq!(run.outcome.cost_cents, 50_000);
    assert_eq!(
        run.outcome.ledger_memo.as_deref(),
        Some(if run.outcome.success {
            "Job reward: Wire Transfer Scam"
        } else {
            "Job cost: Wire Transfer Scam"
        })
    );
    assert_eq!(
        run.outcome.cash_delta_cents,
        run.outcome.reward_cents - 50_000
    );
    assert_eq!(wallet(dir.path()), before + run.outcome.cash_delta_cents);
    assert_ledger_balanced(dir.path());
}

#[test]
fn property_market_buy_posts_ledger_and_income_collects() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());

    // Fresh world, pinned two ticks before midnight so the purchase and the
    // catch-up are deterministic.
    let created = load_world(dir.path())
        .expect("load")
        .expect("world")
        .save
        .tick;
    let midnight_base = (created / TICKS_PER_DAY) * TICKS_PER_DAY;
    let t0 = midnight_base + TICKS_PER_DAY - 2;
    pin_clock(dir.path(), t0, |_| {});

    let PropertiesScreen::Ready {
        dashboard,
        market,
        owned,
        summary,
        market_summary,
        ..
    } = get_properties_screen(dir.path()).expect("properties screen")
    else {
        panic!("expected ready properties screen");
    };
    assert_eq!(dashboard.counts.properties, 0);
    assert!(owned.is_empty());
    assert!(summary.contains("do not own a property"));
    assert_eq!(market.len(), seed_pack().properties.len());
    assert_eq!(market.len(), 12);
    assert!(
        market_summary.contains("5 of 12 properties are open"),
        "{market_summary}"
    );

    let rentals = market
        .iter()
        .find(|listing| listing.def_id == "lantern_rentals")
        .expect("lantern rentals");
    assert!(rentals.available, "{:?}", rentals.unavailable_reason);
    assert_eq!(rentals.price_cents, 1_200_000);
    assert_eq!(rentals.price_display, "$12,000.00");
    assert_eq!(rentals.income_per_day_cents, 18_000);
    assert_eq!(rentals.income_per_day_display, "$180.00/day");
    assert!(rentals.pays_income);
    assert_eq!(
        rentals
            .districts
            .iter()
            .filter(|d| d.selected)
            .map(|d| d.id.as_str())
            .collect::<Vec<_>>(),
        vec!["lantern_quarter"]
    );
    assert_eq!(rentals.requirements.iter().filter(|r| r.met).count(), 3);
    assert_eq!(rentals.buy_label, "Buy for $12,000.00");

    // The new Residential and Suburb districts make Walk-up reachable.
    let walkup = market
        .iter()
        .find(|listing| listing.def_id == "walkup_apartment")
        .expect("walkup");
    assert!(walkup.available, "{:?}", walkup.unavailable_reason);
    assert!(!walkup.pays_income);
    let walkup_districts: Vec<&str> = walkup.districts.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(walkup_districts, vec!["maple_heights", "cedar_grove"]);
    assert_eq!(
        walkup
            .districts
            .iter()
            .filter(|d| d.selected)
            .map(|d| d.id.as_str())
            .collect::<Vec<_>>(),
        vec!["maple_heights"]
    );

    // The new income house and the new safehouse are open in a fresh world.
    let duplex = market
        .iter()
        .find(|listing| listing.def_id == "maple_heights_duplex")
        .expect("duplex");
    assert!(duplex.available, "{:?}", duplex.unavailable_reason);
    assert_eq!(duplex.price_cents, 1_800_000);
    assert_eq!(duplex.income_per_day_cents, 9_000);
    let lockup = market
        .iter()
        .find(|listing| listing.def_id == "old_town_lockup")
        .expect("lockup");
    assert!(lockup.available, "{:?}", lockup.unavailable_reason);
    assert_eq!(lockup.class_label, "Safehouse");
    assert_eq!(lockup.price_cents, 900_000);

    let safehouse = market
        .iter()
        .find(|listing| listing.def_id == "waterfront_safehouse")
        .expect("safehouse");
    assert!(!safehouse.available);
    let reason = safehouse.unavailable_reason.as_deref().unwrap_or("");
    assert!(reason.contains("Rank"), "{reason}");
    assert!(reason.contains("Runner"), "{reason}");
    assert!(reason.contains("Start a Job"), "{reason}");

    // Buying is refused for locked properties with the same plain reason.
    let locked = buy_property(
        dir.path(),
        &BuyPropertyRequest {
            property_def_id: "waterfront_safehouse".to_owned(),
            district_id: None,
        },
    )
    .expect_err("rank locked");
    assert!(locked.to_string().contains("Runner"), "{locked}");
    let locked = buy_property(
        dir.path(),
        &BuyPropertyRequest {
            property_def_id: "maple_heights_duplex".to_owned(),
            district_id: Some("lantern_quarter".to_owned()),
        },
    )
    .expect_err("district not valid for this property");
    assert!(locked.to_string().contains("not valid"), "{locked}");

    // Buy Lantern Rentals: the price leaves the wallet through the ledger.
    let city_before = load_world(dir.path())
        .expect("load")
        .expect("world")
        .save
        .ledger
        .balance(&AccountId::from("city:vesper_bay"))
        .expect("city")
        .cents();
    let bought = buy_property(
        dir.path(),
        &BuyPropertyRequest {
            property_def_id: "lantern_rentals".to_owned(),
            district_id: None,
        },
    )
    .expect("buy property");
    assert_eq!(bought.notice.title, "Bought Lantern Rentals");
    assert_eq!(bought.notice.property_id, "prop-1");
    assert_eq!(bought.notice.district_name, "Lantern Quarter");
    assert_eq!(bought.notice.price_cents, 1_200_000);
    assert_eq!(bought.notice.ledger_tx_id, "property-1-buy");
    assert_eq!(
        bought.notice.ledger_memo,
        "Property purchase: Lantern Rentals"
    );
    assert_eq!(bought.notice.state_hash.len(), 64);
    assert_eq!(wallet(dir.path()), 2_500_000 - 1_200_000);
    let save = load_world(dir.path()).expect("load").expect("world").save;
    assert_eq!(
        save.ledger
            .balance(&AccountId::from("city:vesper_bay"))
            .expect("city")
            .cents(),
        city_before + 1_200_000
    );
    assert_eq!(save.properties.len(), 1);
    assert_eq!(save.properties[0].id, "prop-1");
    assert_eq!(save.properties[0].def_id, "lantern_rentals");
    assert_eq!(save.properties[0].owner_type, "character");
    assert_eq!(save.properties[0].district_id, "lantern_quarter");
    assert_ledger_balanced(dir.path());

    let PropertiesScreen::Ready {
        dashboard,
        owned,
        market,
        ..
    } = bought.screen
    else {
        panic!("expected ready screen");
    };
    assert_eq!(
        dashboard.counts.properties, 1,
        "dashboard shows the real count"
    );
    assert_eq!(owned.len(), 1);
    assert_eq!(owned[0].name, "Lantern Rentals");
    assert_eq!(owned[0].income_per_day_cents, 18_000);
    assert_eq!(owned[0].destination_label, "Wallet");
    assert!(!owned[0].can_collect, "no income has posted yet");
    assert_eq!(
        market
            .iter()
            .find(|listing| listing.def_id == "lantern_rentals")
            .unwrap()
            .owned_count,
        1
    );

    // Manage Business lists the same owned property.
    let BusinessesScreen::Ready {
        businesses,
        properties,
        ..
    } = get_businesses_screen(dir.path()).expect("businesses screen")
    else {
        panic!("expected ready businesses screen");
    };
    assert_eq!(businesses.len(), 2);
    assert_eq!(properties.len(), 1);
    assert_eq!(properties[0].name, "Lantern Rentals");
    assert_eq!(properties[0].income_per_day_display, "$180.00/day");

    // The tick pipeline posts the property's daily income at midnight.
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    let info = me_app::advance_world(&loaded.store, &mut loaded.save, (t0 + 5) * TICK_MS)
        .expect("advance past midnight");
    assert!(info.income_posted_cents >= 18_000);
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist");
    assert_eq!(
        me_app::tick::property_pending_cents(&loaded.save, "prop-1"),
        18_000
    );

    let PropertiesScreen::Ready { owned, .. } =
        get_properties_screen(dir.path()).expect("properties after midnight")
    else {
        panic!("expected ready");
    };
    assert_eq!(owned[0].pending_cents, 18_000);
    assert_eq!(owned[0].pending_display, "$180.00");
    assert!(owned[0].can_collect);

    // Collect moves the property income to the wallet through the ledger.
    let before = wallet(dir.path());
    let collected = collect_income(
        dir.path(),
        &CollectIncomeRequest {
            target_kind: "property".to_owned(),
            target_id: "prop-1".to_owned(),
        },
    )
    .expect("collect property income");
    assert_eq!(collected.notice.collected_cents, 18_000);
    assert_eq!(collected.notice.destination_label, "Wallet");
    assert_eq!(collected.notice.title, "Collected $180.00");
    assert!(collected.notice.ledger_tx_id.starts_with("collect-"));
    assert_eq!(wallet(dir.path()), before + 18_000);
    let BusinessesScreen::Ready { properties, .. } = collected.screen else {
        panic!("expected ready businesses screen");
    };
    assert_eq!(properties[0].pending_cents, 0);
    assert!(!properties[0].can_collect);
    assert_ledger_balanced(dir.path());

    let again = collect_income(
        dir.path(),
        &CollectIncomeRequest {
            target_kind: "property".to_owned(),
            target_id: "prop-1".to_owned(),
        },
    )
    .expect_err("nothing left");
    assert!(
        again.to_string().contains("no income to collect"),
        "{again}"
    );

    // A second home can be bought; a third is refused for lack of cash.
    buy_property(
        dir.path(),
        &BuyPropertyRequest {
            property_def_id: "lantern_rentals".to_owned(),
            district_id: Some("lantern_quarter".to_owned()),
        },
    )
    .expect("buy second");
    // Wallet: 2,500,000 - 2,400,000 (two Lantern Rentals) - 7,200 (Corner
    // Bar payroll) + 18,000 collected rent = 110,800.
    assert_eq!(
        wallet(dir.path()) - (2_500_000 - 2_400_000 - 7_200 + 18_000),
        0
    );
    let poor = buy_property(
        dir.path(),
        &BuyPropertyRequest {
            property_def_id: "lantern_rentals".to_owned(),
            district_id: None,
        },
    )
    .expect_err("not enough cash");
    assert!(poor.to_string().contains("Price: $12,000.00"), "{poor}");
    assert!(poor.to_string().contains("you have $1,108.00"), "{poor}");
    assert!(
        poor.to_string().contains("Collect income or do jobs first"),
        "{poor}"
    );
    let dashboard = match get_dashboard(dir.path()).expect("dashboard") {
        DashboardState::Ready { dashboard, .. } => dashboard,
        DashboardState::NeedsWorld { .. } => panic!("world exists"),
    };
    assert_eq!(dashboard.counts.properties, 2);
    assert_eq!(dashboard.properties.len(), 2);
    assert_ledger_balanced(dir.path());
}
