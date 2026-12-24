//! Headless balance simulation for the 1.0.0 game loop.
//!
//! Two runs start from a fresh solo world and drive the real engine tick by
//! tick, choosing jobs and free actions the way an active player would:
//!   * the first 10 real minutes of play;
//!   * 3 full days of play.
//!
//! It reports actions taken, the longest gap where the player had no available
//! move, cash earned, and for 3 days the per-day returns and idle time.

use std::path::{Path, PathBuf};

use me_content::seed_pack;
use me_core::time::TICK_MS;
use serde::{Deserialize, Serialize};

use crate::businesses::{
    CollectIncomeRequest, buy_inner as buy_business_inner, collect_inner, upgrade_inner,
};
use crate::campaign::{PERK_DEFS, buy_inner as buy_perk_inner, owns};
use crate::crew::{HELPER_DEFS, hire_inner};
use crate::jobs::{build_jobs_view, run_job};
use crate::ledger_ops::{
    balance_or_zero, business_pending_account, persist_world, property_pending_account,
};
use crate::police::{
    bribe_inner, district_heat, jail_lawyer_inner, order_crew_inner, pay_fixer_inner,
};
use crate::proof::AppError;
use crate::territory::claim_inner;
use crate::tick::advance_world;
use crate::world::{
    AttributeValue, CreateWorldRequest, LoadedWorld, WorldSave, create_solo_world_with_seed,
    format_cents, load_world,
};

const MINUTES_IN_FIRST_SESSION: u64 = 10; // ticks, one tick = 60 seconds
const TICKS_PER_DAY: u64 = 1_440;
const BALANCE_DAYS: u64 = 3;

/// Result of the first-10-minutes run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstSessionReport {
    pub minutes: u32,
    pub actions_taken: u32,
    pub jobs_taken: u32,
    pub free_actions: u32,
    /// Longest stretch of real time where no move was available at all.
    pub longest_gap_no_move_seconds: u64,
    /// Longest stretch between two actions (the first action counts from tick 0).
    pub longest_gap_between_actions_seconds: u64,
    pub cash_earned_cents: i64,
    pub cash_earned_display: String,
    pub wallet_delta_cents: i64,
    pub wallet_end_cents: i64,
    pub wallet_end_display: String,
    pub energy_spent: u32,
    pub energy_end: u32,
    pub unique_jobs: u32,
    pub pass_first_session: bool,
}

/// One day inside the 3-day run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayReport {
    pub day: u32,
    pub actions: u32,
    pub jobs: u32,
    pub free_actions: u32,
    pub returns: u32,
    pub idle_minutes: u32,
    pub cash_earned_cents: i64,
    pub cash_earned_display: String,
}

/// Result of the 3-day run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreeDayReport {
    pub days: u32,
    pub actions_total: u32,
    pub jobs_total: u32,
    pub free_actions_total: u32,
    pub returns_total: u32,
    pub returns_per_day: f64,
    pub idle_minutes_total: u32,
    pub idle_minutes_per_day: f64,
    pub idle_share_percent: f64,
    pub longest_gap_no_move_seconds: u64,
    pub cash_earned_cents: i64,
    pub cash_earned_display: String,
    pub cash_earned_per_day_cents: i64,
    pub cash_earned_per_day_display: String,
    pub wallet_end_cents: i64,
    pub wallet_end_display: String,
    pub per_day: Vec<DayReport>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceReport {
    pub seed: u64,
    pub first_ten_minutes: FirstSessionReport,
    pub three_days: ThreeDayReport,
}

#[derive(Default)]
struct Counters {
    actions: u32,
    jobs: u32,
    free_actions: u32,
    returns: u32,
    idle_minutes: u32,
    cash_earned_cents: i64,
    energy_spent: u32,
    longest_idle_run: u32,
    idle_run: u32,
    since_action_ticks: u64,
    longest_action_gap_ticks: u64,
    first_action_seen: bool,
    unique_jobs: std::collections::BTreeSet<String>,
}

impl Counters {
    fn note_action(&mut self, _tick: u64) {
        self.actions = self.actions.saturating_add(1);
        let gap = if self.first_action_seen {
            self.since_action_ticks
        } else {
            0
        };
        self.longest_action_gap_ticks = self.longest_action_gap_ticks.max(gap);
        self.first_action_seen = true;
        self.since_action_ticks = 0;
        self.idle_run = 0;
    }
}

fn balance_request() -> CreateWorldRequest {
    CreateWorldRequest {
        player_name: "Teck".to_owned(),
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
        .map(|(id, value)| AttributeValue {
            attribute: (*id).to_owned(),
            value: *value,
        })
        .collect(),
    }
}

fn sim_dir(seed: u64, label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "mafia-empire-balance-{seed}-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn open_fresh_world_with_seed(dir: &Path, seed: u64) -> Result<LoadedWorld, AppError> {
    create_solo_world_with_seed(dir, &balance_request(), Some(seed))?;
    let mut loaded = load_world(dir)?.ok_or_else(|| AppError::from(crate::WorldError::NoWorld))?;
    // Pin the wall clock to the exact start of the saved tick so every advance is
    // exactly one tick and the run is deterministic for a given seed.
    let base = loaded.save.tick;
    loaded.save.now_ms = base.saturating_mul(TICK_MS);
    loaded.save.max_seen_ms = base.saturating_mul(TICK_MS);
    Ok(loaded)
}

fn wallet_cents(save: &WorldSave) -> i64 {
    balance_or_zero(&save.ledger, &save.character.cash_account)
}

/// One minute of active play: advance the world one tick, then take every
/// sensible action the player can take right now.
fn play_tick(loaded: &mut LoadedWorld, counters: &mut Counters) -> Result<(), AppError> {
    if loaded.save.run_end.is_some() {
        return Ok(());
    }
    let tick = loaded.save.tick + 1;
    let target_ms = tick.saturating_mul(TICK_MS);
    let activity_before = loaded.save.next_activity_number;
    let contract_before = crate::jobs::daily_contract(&loaded.save).0;
    advance_world(&loaded.store, &mut loaded.save, target_ms)?;

    let pack = seed_pack();
    let mut did_any = false;
    let conn = loaded.store.connection()?;

    // 1. Free actions first: collect ready income and spend cash on growth.
    let mut pending_targets: Vec<(String, String)> = Vec::new();
    for business in &loaded.save.businesses {
        let key = business_pending_account(&business.id);
        if balance_or_zero(&loaded.save.ledger, &key) > 0 {
            pending_targets.push(("business".to_owned(), business.id.clone()));
        }
    }
    for property in &loaded.save.properties {
        let key = property_pending_account(&property.id);
        if balance_or_zero(&loaded.save.ledger, &key) > 0 {
            pending_targets.push(("property".to_owned(), property.id.clone()));
        }
    }
    // Return hooks are live reasons to reopen: income ready, day-boundary
    // crew/police/territory events and a fresh daily contract.
    if !pending_targets.is_empty() {
        counters.returns = counters.returns.saturating_add(1);
    }
    let boundary_events = loaded
        .save
        .activity
        .iter()
        .filter(|entry| entry.id >= activity_before && entry.kind != "crime")
        .count();
    counters.returns = counters.returns.saturating_add(boundary_events as u32);
    if crate::jobs::daily_contract(&loaded.save).0 != contract_before {
        counters.returns = counters.returns.saturating_add(1);
    }

    for (kind, id) in pending_targets {
        let request = CollectIncomeRequest {
            target_kind: kind,
            target_id: id,
        };
        if let Ok(notice) = collect_inner(conn, &mut loaded.save, &request) {
            counters.cash_earned_cents = counters
                .cash_earned_cents
                .saturating_add(notice.collected_cents);
            counters.free_actions = counters.free_actions.saturating_add(1);
            counters.note_action(tick);
            did_any = true;
        }
    }

    // Claim an affordable district when one is open.
    let cash = wallet_cents(&loaded.save);
    let claim_target = pack
        .districts
        .iter()
        .filter(|def| {
            loaded
                .save
                .districts
                .iter()
                .find(|d| d.district_id == def.id)
                .map(|d| d.controller_type != "org")
                .unwrap_or(false)
        })
        .filter(|def| def.claim_cost_cents + 1_500_000 <= cash)
        .min_by_key(|def| def.claim_cost_cents)
        .map(|def| def.id.clone());
    let claimed = claim_target
        .is_some_and(|district_id| claim_inner(conn, &mut loaded.save, &district_id).is_ok());
    if claimed {
        counters.free_actions = counters.free_actions.saturating_add(1);
        counters.note_action(tick);
        did_any = true;
    }

    // Upgrade an owned business when cash allows.
    let cash = wallet_cents(&loaded.save);
    let upgrade_id = loaded
        .save
        .businesses
        .iter()
        .find(|business| {
            (business.owner_type == "character" || business.owner_type == "org")
                && business.tier < 4
        })
        .map(|business| business.id.clone());
    let upgraded = upgrade_id.is_some_and(|id| {
        cash >= 2_000_000
            && upgrade_inner(conn, &mut loaded.save, &id).is_ok()
            && wallet_cents(&loaded.save) < cash
            && wallet_cents(&loaded.save) >= 750_000
    });
    if upgraded {
        counters.free_actions = counters.free_actions.saturating_add(1);
        counters.note_action(tick);
        did_any = true;
    }

    // Buy the cheapest affordable business once cash is comfortable.
    let cash = wallet_cents(&loaded.save);
    let bought_business = pack
        .businesses
        .iter()
        .filter(|def| def.purchase_cost_cents > 0 && def.purchase_cost_cents + 1_500_000 <= cash)
        .min_by_key(|def| def.purchase_cost_cents)
        .is_some_and(|def| buy_business_inner(conn, &mut loaded.save, &def.id, None).is_ok());
    if bought_business {
        counters.free_actions = counters.free_actions.saturating_add(1);
        counters.note_action(tick);
        did_any = true;
    }

    // Hire a helper while a crew slot is open and cash is comfortable.
    let cash = wallet_cents(&loaded.save);
    let hired = cash >= 1_500_000
        && (loaded.save.helpers.len() as u32) < crate::campaign::crew_slots(&loaded.save)
        && HELPER_DEFS
            .iter()
            .filter(|def| def.hire_cost_cents * 3 <= cash)
            .min_by_key(|def| def.hire_cost_cents)
            .is_some_and(|def| hire_inner(conn, &mut loaded.save, def.id).is_ok());
    if hired {
        counters.free_actions = counters.free_actions.saturating_add(1);
        counters.note_action(tick);
        did_any = true;
    }

    // Spend earned Empire Tokens on the next Campaign Track perk.
    let bought_perk = PERK_DEFS
        .iter()
        .find(|def| {
            !owns(&loaded.save, def.id)
                && def
                    .requires
                    .map(|req| owns(&loaded.save, req))
                    .unwrap_or(true)
                && loaded.save.character.tokens >= def.cost_tokens
        })
        .is_some_and(|def| buy_perk_inner(conn, &mut loaded.save, def.id).is_ok());
    if bought_perk {
        counters.free_actions = counters.free_actions.saturating_add(1);
        counters.note_action(tick);
        did_any = true;
    }

    // Police heat: bribe an active investigation before it becomes a raid.
    let investigation_district = loaded
        .save
        .investigations
        .first()
        .map(|inv| inv.district_id.clone());
    let bribed = investigation_district
        .is_some_and(|district_id| bribe_inner(conn, &mut loaded.save, &district_id).is_ok());
    if bribed {
        counters.free_actions = counters.free_actions.saturating_add(1);
        counters.note_action(tick);
        did_any = true;
    }

    // In jail, use the real jail actions that are off cooldown.
    if loaded.save.character.jail_until_tick > loaded.save.tick {
        let spent_before = wallet_cents(&loaded.save);
        let jail_result = jail_lawyer_inner(conn, &mut loaded.save)
            .or_else(|_| pay_fixer_inner(conn, &mut loaded.save))
            .or_else(|_| order_crew_inner(conn, &mut loaded.save));
        if jail_result.is_ok() && wallet_cents(&loaded.save) != spent_before {
            counters.free_actions = counters.free_actions.saturating_add(1);
            counters.note_action(loaded.save.tick);
            did_any = true;
        }
        // "Serve jail day" is a free click: it advances one day at once, the
        // same way the Police screen does, so jail is never a dead end.
        if loaded.save.character.jail_until_tick > loaded.save.tick {
            let target = loaded.save.tick.saturating_add(TICKS_PER_DAY).min(
                loaded
                    .save
                    .character
                    .jail_until_tick
                    .max(loaded.save.tick + 1),
            );
            while loaded.save.tick < target {
                let before = loaded.save.tick;
                let next = (loaded.save.tick + 400).min(target);
                let _ = advance_world(
                    &loaded.store,
                    &mut loaded.save,
                    next.saturating_mul(TICK_MS),
                );
                if loaded.save.tick == before {
                    break;
                }
            }
            counters.free_actions = counters.free_actions.saturating_add(1);
            counters.note_action(loaded.save.tick);
            did_any = true;
        }
    }

    // 2. Jobs: spend energy on the best available value per minute until the
    // pool is empty or no job is open. Rotate away from the last job when
    // another useful job is open.
    let mut last_job = String::new();
    for _ in 0..12 {
        let Ok(jobs) = build_jobs_view(&loaded.save) else {
            break;
        };
        let mut available: Vec<crate::jobs::JobView> = jobs
            .jobs
            .iter()
            .filter(|job| job.available && job.energy_cost <= loaded.save.energy)
            .cloned()
            .collect();
        if available.is_empty() {
            break;
        }
        available.sort_by(|a, b| {
            let score = |job: &crate::jobs::JobView| -> i64 {
                let bonus = if job.daily_contract { 125 } else { 100 };
                (job.payout_min_cents + job.payout_max_cents) * bonus
                    / (2 * i64::from(job.energy_cost.max(1)))
                    / i64::from(job.cooldown_ticks + 1).max(1)
            };
            score(b)
                .cmp(&score(a))
                .then_with(|| a.def_id.cmp(&b.def_id))
        });
        let pick_index = if available.len() > 1 && available[0].def_id == last_job {
            1
        } else {
            0
        };
        let job = available[pick_index].clone();
        let energy_before = loaded.save.energy;
        // Spread work across the districts this job allows, picking the
        // quietest one so heat does not stack into a raid.
        let chosen_district = job
            .districts
            .iter()
            .min_by_key(|option| (district_heat(&loaded.save, &option.id), option.id.clone()))
            .map(|option| option.id.clone());
        match run_job(
            conn,
            &mut loaded.save,
            &job.def_id,
            chosen_district.as_deref(),
            0,
        ) {
            Ok(outcome) => {
                counters.jobs = counters.jobs.saturating_add(1);
                counters.energy_spent = counters
                    .energy_spent
                    .saturating_add(energy_before.saturating_sub(loaded.save.energy));
                counters.unique_jobs.insert(job.def_id.clone());
                if outcome.success {
                    counters.cash_earned_cents = counters
                        .cash_earned_cents
                        .saturating_add(outcome.reward_cents);
                }
                counters.note_action(tick);
                did_any = true;
                last_job = job.def_id.clone();
            }
            Err(_) => break,
        }
    }

    if !did_any {
        counters.idle_run = counters.idle_run.saturating_add(1);
        counters.longest_idle_run = counters.longest_idle_run.max(counters.idle_run);
        counters.idle_minutes = counters.idle_minutes.saturating_add(1);
        counters.since_action_ticks = counters.since_action_ticks.saturating_add(1);
    }

    Ok(())
}

fn run_first_session(seed: u64) -> Result<FirstSessionReport, AppError> {
    let dir = sim_dir(seed, "first");
    let mut loaded = open_fresh_world_with_seed(&dir, seed)?;
    let start_wallet = wallet_cents(&loaded.save);
    let mut counters = Counters::default();
    let ticks = MINUTES_IN_FIRST_SESSION;
    let start_tick = loaded.save.tick;
    while loaded.save.tick.saturating_sub(start_tick) < ticks {
        play_tick(&mut loaded, &mut counters)?;
    }
    counters.longest_action_gap_ticks = counters
        .longest_action_gap_ticks
        .max(counters.since_action_ticks);
    persist_world(&mut loaded.store, &mut loaded.save, &dir)?;
    let end_wallet = wallet_cents(&loaded.save);
    let _ = std::fs::remove_dir_all(&dir);
    let longest_no_move = u64::from(counters.longest_idle_run) * 60;
    Ok(FirstSessionReport {
        minutes: MINUTES_IN_FIRST_SESSION as u32,
        actions_taken: counters.actions,
        jobs_taken: counters.jobs,
        free_actions: counters.free_actions,
        longest_gap_no_move_seconds: longest_no_move,
        longest_gap_between_actions_seconds: counters.longest_action_gap_ticks * 60,
        cash_earned_cents: counters.cash_earned_cents,
        cash_earned_display: format_cents(counters.cash_earned_cents),
        wallet_delta_cents: end_wallet - start_wallet,
        wallet_end_cents: end_wallet,
        wallet_end_display: format_cents(end_wallet),
        energy_spent: counters.energy_spent,
        energy_end: loaded.save.energy,
        unique_jobs: counters.unique_jobs.len() as u32,
        pass_first_session: longest_no_move <= 60,
    })
}

fn run_three_days(seed: u64) -> Result<ThreeDayReport, AppError> {
    let dir = sim_dir(seed, "days");
    let mut loaded = open_fresh_world_with_seed(&dir, seed)?;
    let mut per_day: Vec<DayReport> = Vec::new();
    let mut total = Counters::default();
    let start_tick = loaded.save.tick;
    for day in 0..BALANCE_DAYS {
        let mut day_counters = Counters::default();
        let day_end = start_tick.saturating_add((day + 1) * TICKS_PER_DAY);
        while loaded.save.tick < day_end {
            play_tick(&mut loaded, &mut day_counters)?;
        }
        total.actions = total.actions.saturating_add(day_counters.actions);
        total.jobs = total.jobs.saturating_add(day_counters.jobs);
        total.free_actions = total.free_actions.saturating_add(day_counters.free_actions);
        total.returns = total.returns.saturating_add(day_counters.returns);
        total.idle_minutes = total.idle_minutes.saturating_add(day_counters.idle_minutes);
        total.cash_earned_cents = total
            .cash_earned_cents
            .saturating_add(day_counters.cash_earned_cents);
        total.energy_spent = total.energy_spent.saturating_add(day_counters.energy_spent);
        total.longest_idle_run = total.longest_idle_run.max(day_counters.longest_idle_run);
        total.longest_action_gap_ticks = total
            .longest_action_gap_ticks
            .max(day_counters.longest_action_gap_ticks);
        total.unique_jobs.extend(day_counters.unique_jobs);
        per_day.push(DayReport {
            day: day as u32 + 1,
            actions: day_counters.actions,
            jobs: day_counters.jobs,
            free_actions: day_counters.free_actions,
            returns: day_counters.returns,
            idle_minutes: day_counters.idle_minutes,
            cash_earned_cents: day_counters.cash_earned_cents,
            cash_earned_display: format_cents(day_counters.cash_earned_cents),
        });
    }
    persist_world(&mut loaded.store, &mut loaded.save, &dir)?;
    let end_wallet = wallet_cents(&loaded.save);
    let _ = std::fs::remove_dir_all(&dir);
    let total_minutes = (BALANCE_DAYS * TICKS_PER_DAY) as f64;
    let days = BALANCE_DAYS as f64;
    let idle_minutes_total = total.idle_minutes;
    let cash_earned_cents = total.cash_earned_cents;
    Ok(ThreeDayReport {
        days: BALANCE_DAYS as u32,
        actions_total: total.actions,
        jobs_total: total.jobs,
        free_actions_total: total.free_actions,
        returns_total: total.returns,
        returns_per_day: (total.returns as f64 / days * 10.0).round() / 10.0,
        idle_minutes_total,
        idle_minutes_per_day: (idle_minutes_total as f64 / days * 10.0).round() / 10.0,
        idle_share_percent: (idle_minutes_total as f64 / total_minutes * 1000.0).round() / 10.0,
        longest_gap_no_move_seconds: u64::from(total.longest_idle_run) * 60,
        cash_earned_cents,
        cash_earned_display: format_cents(cash_earned_cents),
        cash_earned_per_day_cents: cash_earned_cents / BALANCE_DAYS as i64,
        cash_earned_per_day_display: format_cents(cash_earned_cents / BALANCE_DAYS as i64),
        wallet_end_cents: end_wallet,
        wallet_end_display: format_cents(end_wallet),
        per_day,
    })
}

/// Run both balance runs from fresh worlds and return the report.
pub fn run_balance_report(seed: u64) -> Result<BalanceReport, AppError> {
    Ok(BalanceReport {
        seed,
        first_ten_minutes: run_first_session(seed)?,
        three_days: run_three_days(seed)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_ten_minutes_never_has_a_gap_over_sixty_seconds() {
        let report = run_balance_report(1).expect("balance report");
        assert!(
            report.first_ten_minutes.pass_first_session,
            "first session gap: {:?}",
            report.first_ten_minutes
        );
        assert!(report.first_ten_minutes.actions_taken >= 10);
        assert!(report.three_days.returns_per_day > 0.0);
    }
}
