//! Scripted world builder for the MAFIA EMPIRE promo film.
//!
//! Uses only the public me-app engine API (the same calls the game UI makes)
//! plus a controllable engine clock, so every captured screen is real game
//! state. Raw save edits are limited to the same helpers the project's own
//! run_lifecycle tests use (ledger grant, player district count, rival
//! disarm) for the late-game Boss of the City state.
//!
//! Usage: world-seed <data-dir> <fresh|city|empire|war|police|boss> [base-tick]

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use me_app::ledger_ops::{
    balance_or_zero, ensure_income_source, post_transfer, TransferRequest, INCOME_SOURCE,
};
use me_app::*;
use me_core::time::{TICKS_PER_DAY, TICK_MS};

fn now_tick() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_millis() as u64
        / TICK_MS
}

struct Seed {
    dir: PathBuf,
    tick: u64,
    grant_seq: u64,
}

impl Seed {
    fn at(&mut self, tick: u64) {
        set_engine_clock_ms(Some(tick * TICK_MS));
        self.tick = tick;
    }

    fn save_tick(&self) -> u64 {
        load_world(&self.dir)
            .expect("load")
            .expect("world")
            .save
            .tick
    }

    fn dash(&self) -> DashboardView {
        match get_dashboard(&self.dir).expect("dashboard") {
            DashboardState::Ready { dashboard, .. } => *dashboard,
            DashboardState::NeedsWorld { .. } => panic!("world missing"),
        }
    }

    fn advance_days(&mut self, days: u64) {
        let mut loaded = load_world(&self.dir).expect("load").expect("world");
        let target = loaded.save.tick + days * TICKS_PER_DAY;
        while loaded.save.tick < target {
            let before = loaded.save.tick;
            let next = (loaded.save.tick + 400).min(target);
            advance_world(&loaded.store, &mut loaded.save, next * TICK_MS).expect("advance");
            if loaded.save.tick == before {
                break;
            }
        }
        let reached = loaded.save.tick;
        persist_world(&mut loaded.store, &mut loaded.save, &self.dir).expect("persist");
        self.at(reached);
        println!("  advanced to tick {reached} (day {})", reached / TICKS_PER_DAY);
    }

    fn grant(&mut self, cents: i64) {
        let mut loaded = load_world(&self.dir).expect("load").expect("world");
        let tick = loaded.save.tick;
        self.grant_seq += 1;
        let wallet = loaded.save.character.cash_account.clone();
        let actor = loaded.save.character.id.clone();
        {
            let conn = loaded.store.connection().expect("conn");
            ensure_income_source(&mut loaded.save.ledger, conn).expect("income source");
            let tx_id = format!("promo-grant-{}-{}", tick, self.grant_seq);
            post_transfer(
                &mut loaded.save.ledger,
                conn,
                &TransferRequest {
                    tx_id: &tx_id,
                    key: &tx_id,
                    from: INCOME_SOURCE,
                    to: &wallet,
                    cents,
                    kind: "promo_grant",
                    memo: "promo seed grant",
                    tick,
                    created_utc_ms: tick * TICK_MS,
                    actor_id: &actor,
                },
            )
            .expect("grant");
        }
        persist_world(&mut loaded.store, &mut loaded.save, &self.dir).expect("persist grant");
        self.at(tick);
    }

    fn run_job(&mut self) -> bool {
        let JobsScreen::Ready { jobs: view, .. } = get_jobs_screen(&self.dir).expect("jobs") else {
            panic!("world missing");
        };
        let jobs = &view.jobs;
        let mut pick: Option<(String, Option<String>)> = None;
        for job in jobs.iter().filter(|j| j.available) {
            if job.daily_contract {
                let d = job.districts.iter().find(|d| d.selected).map(|d| d.id.clone());
                pick = Some((job.def_id.clone(), d));
                break;
            }
        }
        if pick.is_none() {
            let mut best: Option<&me_app::jobs::JobView> = None;
            for job in jobs.iter().filter(|j| j.available) {
                if best.map(|b| job.payout_max_cents > b.payout_max_cents).unwrap_or(true) {
                    best = Some(job);
                }
            }
            if let Some(job) = best {
                let d = job.districts.iter().find(|d| d.selected).map(|d| d.id.clone());
                pick = Some((job.def_id.clone(), d));
            }
        }
        let Some((crime_id, district_id)) = pick else {
            return false;
        };
        match start_job(
            &self.dir,
            &StartJobRequest {
                crime_id: crime_id.clone(),
                district_id,
            },
        ) {
            Ok(run) => {
                println!(
                    "  job {crime_id}: {} ({}), cash {} -> {}, heat {}, energy {}",
                    run.outcome.result,
                    run.outcome.headline,
                    run.outcome.cash_before_display,
                    run.outcome.cash_after_display,
                    run.outcome.heat_after,
                    run.outcome.energy_after
                );
                true
            }
            Err(e) => {
                println!("  job {crime_id}: failed: {e}");
                false
            }
        }
    }

    fn run_jobs(&mut self, max: usize) {
        for _ in 0..max {
            if !self.run_job() {
                break;
            }
        }
    }

    /// Runs crimes in one district until heat is at least `target`.
    fn heat_up(&mut self, district_id: &str, target: u32, max_jobs: usize) {
        for _ in 0..max_jobs {
            let dash = self.dash();
            let heat = dash
                .police
                .districts
                .iter()
                .find(|d| d.district_id == district_id)
                .map(|d| d.heat)
                .unwrap_or(0);
            if heat >= target {
                println!("  heat in {district_id}: {heat}");
                return;
            }
            let JobsScreen::Ready { jobs: view, .. } = get_jobs_screen(&self.dir).expect("jobs") else {
                panic!("world missing");
            };
            let pick = view
                .jobs
                .iter()
                .filter(|j| j.available && j.districts.iter().any(|d| d.id == district_id))
                .max_by_key(|j| j.heat_gain as i64 * 100 + j.payout_max_cents);
            let Some(job) = pick else {
                // Out of energy or all on cooldown: let an hour pass.
                self.advance_days(0);
                let t = self.save_tick() + 30;
                self.at(t);
                get_dashboard(&self.dir).expect("catch up");
                continue;
            };
            let def_id = job.def_id.clone();
            match start_job(
                &self.dir,
                &StartJobRequest {
                    crime_id: def_id.clone(),
                    district_id: Some(district_id.to_owned()),
                },
            ) {
                Ok(run) => println!(
                    "  heat job {def_id}: {} heat -> {}",
                    run.outcome.result, run.outcome.heat_after
                ),
                Err(e) => {
                    println!("  heat job {def_id}: {e}");
                    self.advance_ticks(15);
                }
            }
        }
    }

    fn advance_ticks(&mut self, ticks: u64) {
        let target = self.save_tick() + ticks;
        self.at(target);
        get_dashboard(&self.dir).expect("catch up");
    }

    fn collect_all(&mut self) {
        let BusinessesScreen::Ready { businesses, .. } =
            get_businesses_screen(&self.dir).expect("businesses")
        else {
            panic!("world missing");
        };
        for b in businesses.iter() {
            if b.can_collect {
                match collect_income(
                    &self.dir,
                    &CollectIncomeRequest {
                        target_kind: "business".to_owned(),
                        target_id: b.id.clone(),
                    },
                ) {
                    Ok(res) => println!("  collected: {}", res.notice.message),
                    Err(e) => println!("  collect failed: {e}"),
                }
            }
        }
    }

    fn claim(&mut self, district_id: &str) -> bool {
        match claim_district(
            &self.dir,
            &ClaimDistrictRequest {
                district_id: district_id.to_owned(),
            },
        ) {
            Ok(res) => {
                println!("  claim {district_id}: {}", res.notice.message);
                true
            }
            Err(e) => {
                println!("  claim {district_id}: {e}");
                false
            }
        }
    }

    fn buy_biz(&mut self, def_id: &str) -> bool {
        match buy_business(
            &self.dir,
            &BuyBusinessRequest {
                business_def_id: def_id.to_owned(),
                district_id: None,
            },
        ) {
            Ok(res) => {
                println!("  bought business {def_id}: {}", res.notice.message);
                true
            }
            Err(e) => {
                println!("  buy business {def_id}: {e}");
                false
            }
        }
    }

    fn hire_guard(&mut self, district_id: &str, tier: u8) -> bool {
        match hire_guard(
            &self.dir,
            &HireGuardRequest {
                district_id: district_id.to_owned(),
                tier: Some(tier),
            },
        ) {
            Ok(res) => {
                println!("  guard: {}", res.notice.message);
                true
            }
            Err(e) => {
                println!("  guard: {e}");
                false
            }
        }
    }

    fn declare_war(&mut self, rival_id: &str) -> bool {
        match declare_war(
            &self.dir,
            &DeclareWarRequest {
                rival_id: rival_id.to_owned(),
            },
        ) {
            Ok(res) => {
                println!("  war: {}", res.notice.message);
                true
            }
            Err(e) => {
                println!("  war: {e}");
                false
            }
        }
    }

    fn attack(&mut self, district_id: &str) -> Option<String> {
        match attack_district(
            &self.dir,
            &AttackDistrictRequest {
                district_id: district_id.to_owned(),
            },
        ) {
            Ok(res) => {
                println!("  attack {district_id}: {}", res.notice.message);
                Some(res.notice.outcome)
            }
            Err(e) => {
                println!("  attack {district_id}: {e}");
                None
            }
        }
    }
}


fn pin_player_districts(s: &mut Seed, count: usize, disarm: bool) {
    let mut loaded = load_world(&s.dir).expect("load").expect("world");
    let tick = loaded.save.tick;
    set_player_districts(&mut loaded.save, count);
    if disarm {
        let rivals: Vec<String> = loaded
            .save
            .ai_organizations
            .iter()
            .map(|ai| ai.id.clone())
            .collect();
        for rival_id in rivals {
            let account = format!("org:{rival_id}");
            let have = balance_or_zero(&loaded.save.ledger, &account);
            if have > 0 {
                loaded
                    .save
                    .ledger
                    .transfer(
                        format!("promo-disarm-{rival_id}-{tick}"),
                        format!("promo-disarm-key-{rival_id}-{tick}"),
                        account.as_str(),
                        INCOME_SOURCE,
                        me_core::MoneyCents::from_cents(have),
                    )
                    .expect("disarm rival");
            }
        }
    }
    loaded.save.player_hold_days = 0;
    persist_world(&mut loaded.store, &mut loaded.save, &s.dir).expect("persist pin");
    s.at(tick);
    println!("  pinned {count} player districts (disarm rivals: {disarm})");
}

fn hire_helper_noted(s: &mut Seed, helper_def_id: &str) {
    match hire_helper(
        &s.dir,
        &HireHelperRequest {
            helper_def_id: helper_def_id.to_owned(),
        },
    ) {
        Ok(res) => println!("  helper: {}", res.notice.message),
        Err(e) => println!("  helper {helper_def_id}: {e}"),
    }
}

fn print_police(s: &Seed) {
    let d = s.dash();
    println!(
        "  police: wanted {} heat {} investigations {} log {}",
        d.police.wanted_label,
        d.police.heat,
        d.police
            .investigations
            .iter()
            .map(|i| format!("{}:{}", i.district_name, i.stage_label))
            .collect::<Vec<_>>()
            .join(", "),
        d.police.log.len()
    );
    for r in d.police.log.iter().take(4) {
        println!("    log: [{}] {}", r.kind, r.message.chars().take(140).collect::<String>());
    }
}

fn create(dir: &Path, seed: u64, base_tick: u64) -> Seed {
    set_engine_clock_ms(Some(base_tick * TICK_MS));
    let request = CreateWorldRequest {
        player_name: "Teck".to_owned(),
        character_name: "Vito Moretti".to_owned(),
        background: "street_kid".to_owned(),
        portrait_id: "boss".to_owned(),
        attributes: [
            ("strength", 6),
            ("agility", 6),
            ("endurance", 6),
            ("intellect", 3),
            ("cunning", 5),
            ("charisma", 3),
            ("connections", 2),
            ("nerve", 6),
            ("streetwise", 8),
        ]
        .iter()
        .map(|(id, value)| AttributeValue {
            attribute: (*id).to_owned(),
            value: *value,
        })
        .collect(),
    };
    let state = create_solo_world(dir, &request).expect("create world");
    assert!(matches!(state, DashboardState::Ready { .. }));
    let mut loaded = load_world(dir).expect("load").expect("world");
    loaded.save.seed = seed;
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist seed");
    set_engine_clock_ms(Some(base_tick * TICK_MS));
    Seed {
        dir: dir.to_path_buf(),
        tick: base_tick,
        grant_seq: 0,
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: world-seed <data-dir> <scenario> [base-tick]");
        std::process::exit(2);
    }
    let dir = PathBuf::from(&args[0]);
    let scenario = args[1].clone();
    let base_tick = args
        .get(2)
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or_else(now_tick);
    let existing = scenario.starts_with("continue-");
    let name = scenario.trim_start_matches("continue-").to_owned();
    let mut s = if existing {
        let t = load_world(&dir).expect("load").expect("world").save.tick;
        println!("continue {name} at tick {t} -> {}", dir.display());
        Seed { dir: dir.clone(), tick: t, grant_seq: 100 }
    } else {
        if dir.exists() {
            std::fs::remove_dir_all(&dir).expect("clean data dir");
        }
        std::fs::create_dir_all(&dir).expect("create data dir");
        println!("scenario {scenario} at base tick {base_tick} -> {}", dir.display());
        create(&dir, 7, base_tick)
    };

    match scenario.as_str() {
        "fresh" => {
            println!("  fresh world ready");
        }
        "city" => {
            // Early game: first jobs, first district claim, a second front.
            s.run_jobs(8);
            s.claim("undercity");
            s.advance_days(1);
            s.collect_all();
            s.run_jobs(8);
            s.grant(60_000);
            s.buy_biz("sunset_laundromat");
            s.advance_days(1);
            s.collect_all();
            s.run_jobs(6);
            s.grant(22_000);
            s.buy_biz("maple_corner_store");
            s.advance_days(1);
            s.collect_all();
            s.run_jobs(6);
        }
        "empire" => {
            // Mid game: five districts, a business portfolio, a crew.
            s.grant(40_000_000);
            s.run_jobs(8);
            for def in [
                "sunset_laundromat",
                "maple_corner_store",
                "harbor_watch",
                "dockside_diner",
                "neon_arcade",
                "dockside_cartage",
                "corner_contractors",
            ] {
                s.buy_biz(def);
            }
            hire_helper_noted(&mut s, "muscle");
            hire_helper_noted(&mut s, "lookout");
            s.grant(2_000_000);
            s.buy_biz("lantern_pawn");
            pin_player_districts(&mut s, 5, true);
            s.advance_days(1);
            s.collect_all();
            s.run_jobs(5);
            s.advance_days(1);
            s.collect_all();
            s.run_jobs(4);
        }
        "war" => {
            // War stage: declare on the holder of Old Town Row, hire guards, take it.
            s.grant(40_000_000);
            s.run_jobs(8);
            for def in ["sunset_laundromat", "harbor_watch", "dockside_diner", "neon_arcade"] {
                s.buy_biz(def);
            }
            hire_helper_noted(&mut s, "muscle");
            hire_helper_noted(&mut s, "lookout");
            pin_player_districts(&mut s, 4, true);
            s.advance_days(1);
            s.collect_all();
            s.run_jobs(4);
            let dash = s.dash();
            let holder = dash
                .territory
                .rivals
                .iter()
                .find(|r| r.owned_district_ids.iter().any(|d| d == "old_town_row"))
                .map(|r| (r.id.clone(), r.name.clone()));
            println!("  old_town_row holder: {holder:?}");
            if let Some((rival_id, _)) = holder {
                s.declare_war(&rival_id);
            }
            for _ in 0..3 {
                s.hire_guard("lantern_quarter", 3);
            }
            let mut taken = false;
            for _ in 0..8 {
                match s.attack("old_town_row").as_deref() {
                    Some("taken") => {
                        taken = true;
                        break;
                    }
                    Some(_) | None => {
                        s.run_jobs(4);
                        s.advance_days(1);
                        s.collect_all();
                    }
                }
            }
            println!("  old_town_row taken: {taken}");
            s.run_jobs(4);
            s.advance_days(1);
            s.collect_all();
        }
        "police" => {
            // Police stage: heat in Lantern Quarter, investigation to warrant.
            s.grant(40_000_000);
            s.run_jobs(8);
            hire_helper_noted(&mut s, "muscle");
            pin_player_districts(&mut s, 3, true);
            s.advance_days(1);
            s.collect_all();
            s.heat_up("lantern_quarter", 320, 60);
            print_police(&s);
            s.advance_ticks(30);
            s.advance_days(3);
            s.collect_all();
            print_police(&s);
        }
        "continue-police2" => {
            s.advance_days(2);
            s.collect_all();
            print_police(&s);
        }
        "continue-police3" => {
            s.advance_days(1);
            s.collect_all();
            print_police(&s);
        }
        "boss" => {
            // Late game: nine districts held, hold streak to Boss of the City.
            s.grant(80_000_000);
            s.run_jobs(8);
            for def in [
                "sunset_laundromat",
                "maple_corner_store",
                "harbor_watch",
                "dockside_diner",
                "neon_arcade",
                "dockside_cartage",
                "corner_contractors",
                "lantern_jazz_club",
                "backroom_card_room",
            ] {
                s.buy_biz(def);
            }
            hire_helper_noted(&mut s, "muscle");
            hire_helper_noted(&mut s, "lookout");
            s.grant(5_000_000);
            pin_player_districts(&mut s, 9, true);
            s.advance_days(1);
            s.collect_all();
            s.run_jobs(4);
            for day in 2..=12 {
                s.advance_days(1);
                s.collect_all();
                s.run_jobs(2);
                let dash = s.dash();
                println!(
                    "  hold day {day}: {} | boss_done {} | celebration {}",
                    dash.run.progress_line,
                    dash.run.boss_city_done,
                    dash.run
                        .celebration
                        .as_ref()
                        .map(|c| c.id.clone())
                        .unwrap_or_else(|| "-".to_owned())
                );
                if dash.run.celebration.as_ref().map(|c| c.id.as_str()) == Some("boss_city") {
                    break;
                }
            }
        }
        "continue-collect" => {
            // One day passes so every owned front holds pending income to collect.
            s.advance_days(1);
            let d = s.dash();
            println!("  pending to collect: {}", d.counts.businesses);
        }
        "continue-claim" => {
            // Top up the wallet so the city map can claim a district in front of the camera.
            s.grant(60_000_000);
        }
        "continue-boss" => {
            // Acknowledge the card, keep playing: the run goes on.
            match acknowledge_celebration(
                &dir,
                &CelebrationRequest {
                    milestone_id: Some("boss_city".to_owned()),
                },
            ) {
                Ok(state) => {
                    let d = match state {
                        DashboardState::Ready { dashboard, .. } => *dashboard,
                        _ => panic!("world missing"),
                    };
                    println!(
                        "  acknowledged: boss_done {} federal {} celebration {}",
                        d.run.boss_city_done,
                        d.run.federal_task_force,
                        d.run.celebration.is_some()
                    );
                }
                Err(e) => println!("  acknowledge: {e}"),
            }
            s.advance_days(1);
            s.collect_all();
            s.run_jobs(4);
            s.advance_days(1);
            s.collect_all();
            s.run_jobs(4);
        }
        other => {
            eprintln!("unknown scenario: {other}");
            std::process::exit(2);
        }
    }
    let dash = s.dash();
    println!(
        "done: cash {} | districts {}/{} | control {} | boss_done {} | celebration {:?} | wanted {} | helpers {}",
        dash.resources.cash_display,
        dash.territory.controlled_districts,
        dash.territory.total_districts,
        dash.run.city_control_display,
        dash.run.boss_city_done,
        dash.run.celebration.as_ref().map(|c| c.id.clone()),
        dash.police.wanted_label,
        dash.organization.as_ref().map(|o| o.member_count).unwrap_or(0)
    );
}
