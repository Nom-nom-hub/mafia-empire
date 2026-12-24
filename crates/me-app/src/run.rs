//! Phase 14 run lifecycle: Boss of the City and stretch milestones, rival
//! victory race, collapse, jail loss, score, end screen data, legacy records
//! and starting a new game. Only a real loss ends a run.

use std::path::Path;

use me_content::catalogue::{
    CITY_CONTROL_WIN_BPS, COLLAPSE_CASH_CENTS, COLLAPSE_DAYS, HOLD_DAYS_TO_WIN, JAIL_LOSS_DAYS,
    MILESTONE_DEFS, RIVAL_WARNING_BPS, STRETCH_CONTROL_BPS, STRETCH_HOLD_DAYS,
};
use me_core::time::{TICK_MS, Tick, day_of};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::ledger_ops::{
    INCOME_SOURCE, TransferRequest, balance_or_zero, ensure_income_source, push_activity,
    push_notification,
};
use crate::proof::AppError;
use crate::world::{DashboardState, WorldSave, create_solo_world_with_seed, format_cents};
use crate::{WorldError, get_dashboard, load_world};

/// One finished run kept on the profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyRunSave {
    pub seed: u64,
    /// `victory` or `loss`.
    pub result: String,
    pub days: u64,
    pub score: u32,
    pub rank: String,
    pub date_label: String,
    pub ended_day: u64,
}

/// One completed campaign milestone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MilestoneSave {
    pub id: String,
    pub completed_tick: u64,
    pub reward_cents: i64,
    pub reward_reputation: i32,
}

/// The end state of the current run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunEndSave {
    /// `loss` for every finished run (only losses end a run).
    pub result: String,
    /// `rival_victory`, `collapse` or `jail`.
    pub reason: String,
    pub title: String,
    pub narrative: String,
    pub ended_tick: u64,
    pub days_taken: u64,
    pub score: u32,
    pub rank: String,
}

/// One component of the run score, for the end screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScorePartView {
    pub label: String,
    pub points: i32,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyNumberView {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyRunView {
    pub seed: u64,
    pub result: String,
    pub result_label: String,
    pub days: u64,
    pub score: u32,
    pub rank: String,
    pub date_label: String,
    pub ended_day: u64,
}

/// Full-screen milestone card shown when Boss of the City or the stretch
/// goal is earned. Play continues after it is acknowledged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CelebrationView {
    pub id: String,
    pub eyebrow: String,
    pub title: String,
    pub narrative: String,
    pub reward_label: String,
    pub federal_line: Option<String>,
}

/// End screen payload. Present when a loss has ended the run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndView {
    pub title: String,
    pub narrative: String,
    pub score: u32,
    pub rank: String,
    pub score_parts: Vec<ScorePartView>,
    pub key_numbers: Vec<KeyNumberView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MilestoneView {
    pub id: String,
    pub order: u32,
    pub title: String,
    pub detail: String,
    pub reward_label: String,
    pub completed: bool,
    pub completed_day: Option<u64>,
    pub reward_cents: i64,
    pub reward_reputation: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RivalRaceEntryView {
    pub rival_id: String,
    pub rival_name: String,
    pub share_bps: i32,
    pub share_display: String,
    pub hold_days: u32,
    pub days_left: u32,
    pub close: bool,
    pub status_label: String,
}

/// Live "what decides the run" data for the Empire and Wars screens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunView {
    pub ended: bool,
    pub result: Option<String>,
    pub result_label: String,
    pub reason: Option<String>,
    pub end: Option<EndView>,
    pub city_control: i32,
    pub city_control_display: String,
    pub city_target_bps: i32,
    pub city_target_display: String,
    pub hold_days: u32,
    pub hold_days_needed: u32,
    pub hold_days_left: u32,
    pub progress_line: String,
    pub stretch_control: i32,
    pub stretch_display: String,
    pub stretch_target_bps: i32,
    pub stretch_target_display: String,
    pub stretch_hold_days: u32,
    pub stretch_hold_days_needed: u32,
    pub stretch_days_left: u32,
    pub stretch_progress_line: String,
    pub boss_city_done: bool,
    pub stretch_done: bool,
    pub celebration: Option<CelebrationView>,
    pub federal_task_force: bool,
    pub federal_task_force_line: String,
    pub rival_leader_id: Option<String>,
    pub rival_leader_name: String,
    pub rival_leader_bps: i32,
    pub rival_leader_display: String,
    pub rival_leader_hold_days: u32,
    pub rival_leader_days_left: u32,
    pub rival_race_line: String,
    pub rival_near_finish: bool,
    pub rivals: Vec<RivalRaceEntryView>,
    pub collapse_active: bool,
    pub collapse_line: String,
    pub collapse_days: u32,
    pub collapse_days_needed: u32,
    pub jail_days_served: u32,
    pub jail_days_needed: u32,
    pub clean_days: u32,
    pub milestones: Vec<MilestoneView>,
    pub next_milestones: Vec<MilestoneView>,
    pub legacy_runs: Vec<LegacyRunView>,
    pub best_legacy: Option<LegacyRunView>,
    pub days_taken: u64,
}

/// Request body for starting a fresh run after the current one ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewGameRequest {
    /// Reuse the current run seed instead of moving to the next seed.
    #[serde(default)]
    pub same_seed: bool,
    /// Explicit seed override when set.
    #[serde(default)]
    pub seed: Option<u64>,
}

/// Request body for closing a full-screen milestone celebration card.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CelebrationRequest {
    /// Specific milestone id to clear; the first pending card when omitted.
    #[serde(default)]
    pub milestone_id: Option<String>,
}

/// True once Boss of the City is earned; rivals then come back for districts.
pub(crate) fn boss_city_done(save: &WorldSave) -> bool {
    save.milestones.iter().any(|m| m.id == "boss_city")
}

/// True once Boss of the City is earned; the federal task force is open.
pub(crate) fn federal_task_force_active(save: &WorldSave) -> bool {
    boss_city_done(save)
}

/// Migration hook for version 11 saves: keep values inside their ranges.
pub(crate) fn upgrade_run(save: &mut WorldSave) {
    save.player_hold_days = save
        .player_hold_days
        .min(u32::try_from(HOLD_DAYS_TO_WIN).unwrap_or(10));
    save.stretch_hold_days = save
        .stretch_hold_days
        .min(u32::try_from(STRETCH_HOLD_DAYS).unwrap_or(20));
    for value in save.rival_hold_days.values_mut() {
        *value = (*value).min(u32::try_from(HOLD_DAYS_TO_WIN).unwrap_or(10));
    }
    save.collapse_days = save
        .collapse_days
        .min(u32::try_from(COLLAPSE_DAYS).unwrap_or(10));
    save.peak_city_control_bps = save.peak_city_control_bps.clamp(0, 10_000);
    let known: Vec<&str> = MILESTONE_DEFS
        .iter()
        .filter(|def| is_celebration(def.id))
        .map(|def| def.id)
        .collect();
    save.pending_celebrations
        .retain(|id| known.contains(&id.as_str()));
}

fn is_celebration(id: &str) -> bool {
    id == "boss_city" || id == "city_sovereign"
}

fn player_share_bps(save: &WorldSave) -> i32 {
    let total = save.districts.len().max(1);
    let player: i64 = save
        .districts
        .iter()
        .filter(|d| d.controller_type == "org")
        .map(|d| i64::from(d.control_bps))
        .sum();
    i32::try_from(player * 10_000 / (i64::from(total as u32) * 10_000)).unwrap_or(0)
}

fn rival_share_bps(save: &WorldSave, rival_id: &str) -> i32 {
    let total = save.districts.len().max(1);
    let held: i64 = save
        .districts
        .iter()
        .filter(|d| d.controller_type == "ai" && d.controller_org_id.as_deref() == Some(rival_id))
        .map(|d| i64::from(d.control_bps))
        .sum();
    i32::try_from(held * 10_000 / (i64::from(total as u32) * 10_000)).unwrap_or(0)
}

fn percent_display(bps: i32) -> String {
    format!("{}.{}%", bps / 100, (bps % 100) / 10)
}

fn owned_businesses(save: &WorldSave) -> u32 {
    let org_id = save.organization.as_ref().map(|o| o.id.as_str());
    u32::try_from(
        save.businesses
            .iter()
            .filter(|b| {
                (b.owner_type == "character" && b.owner_id == save.character.id)
                    || (b.owner_type == "org" && Some(b.owner_id.as_str()) == org_id)
            })
            .count(),
    )
    .unwrap_or(0)
}

fn owned_districts(save: &WorldSave) -> u32 {
    u32::try_from(
        save.districts
            .iter()
            .filter(|d| d.controller_type == "org")
            .count(),
    )
    .unwrap_or(0)
}

fn wallet_cents(save: &WorldSave) -> i64 {
    balance_or_zero(&save.ledger, &save.character.cash_account)
}

fn wars_won(save: &WorldSave) -> u32 {
    let mut rivals: Vec<&str> = save
        .war_history
        .iter()
        .filter(|r| r.attacker == "player" && r.outcome == "taken" && !r.rival_id.is_empty())
        .map(|r| r.rival_id.as_str())
        .collect();
    rivals.sort_unstable();
    rivals.dedup();
    u32::try_from(rivals.len()).unwrap_or(0)
}

fn days_taken(save: &WorldSave, day: u64) -> u64 {
    day.saturating_sub(day_of(Tick::from_ticks(save.character.created_tick)))
}

fn score_parts(save: &WorldSave, days_override: Option<u64>) -> Vec<ScorePartView> {
    let cash = wallet_cents(save).max(0);
    let cash_points = i32::try_from(cash / 10_000).unwrap_or(i32::MAX);
    let districts = i32::try_from(owned_districts(save)).unwrap_or(0);
    let businesses = i32::try_from(owned_businesses(save)).unwrap_or(0);
    let notoriety = i32::try_from(save.notoriety.min(100)).unwrap_or(0);
    let arrests = i32::try_from(save.arrests).unwrap_or(0);
    let wars = i32::try_from(wars_won(save)).unwrap_or(0);
    let day = day_of(Tick::from_ticks(save.tick));
    let days = days_override.unwrap_or_else(|| days_taken(save, day));
    let time_bonus = i32::try_from(days)
        .unwrap_or(i32::MAX / 10)
        .saturating_mul(10);
    vec![
        ScorePartView {
            label: "Cash".to_owned(),
            points: cash_points,
            detail: format!("{} held ($100 = 1 point)", format_cents(cash)),
        },
        ScorePartView {
            label: "Districts".to_owned(),
            points: districts * 400,
            detail: format!("{} x 400", count_word(districts, "district", "districts")),
        },
        ScorePartView {
            label: "Businesses".to_owned(),
            points: businesses * 150,
            detail: format!("{} x 150", count_word(businesses, "business", "businesses")),
        },
        ScorePartView {
            label: "Notoriety".to_owned(),
            points: notoriety * 15,
            detail: format!("notoriety {notoriety} x 15"),
        },
        ScorePartView {
            label: "Days taken".to_owned(),
            points: time_bonus,
            detail: format!(
                "{} survived x 10",
                count_word(i64::try_from(days).unwrap_or(i64::MAX), "day", "days")
            ),
        },
        ScorePartView {
            label: "Arrests".to_owned(),
            points: -(arrests * 40),
            detail: format!("{} x -40", count_word(arrests, "arrest", "arrests")),
        },
        ScorePartView {
            label: "Wars won".to_owned(),
            points: wars * 300,
            detail: if wars == 0 {
                "No rival districts taken in war".to_owned()
            } else {
                format!(
                    "{} lost a district in war x 300",
                    if wars == 1 {
                        "1 rival".to_owned()
                    } else {
                        format!("{wars} rivals")
                    }
                )
            },
        },
    ]
}

fn count_word(count: impl Into<i64>, one: &str, many: &str) -> String {
    let count = count.into();
    format!("{count} {}", if count == 1 { one } else { many })
}

fn score_and_rank(parts: &[ScorePartView]) -> (u32, String) {
    let total: i32 = parts.iter().map(|p| p.points).sum::<i32>().max(0);
    let rank = match total {
        8000.. => "City Legend",
        5000..=7999 => "Crime Lord",
        3000..=4999 => "Boss",
        1500..=2999 => "Made Man",
        _ => "Street Runner",
    };
    (u32::try_from(total).unwrap_or(u32::MAX), rank.to_owned())
}

fn date_label(save: &WorldSave, tick: u64) -> String {
    let created_tick = save.character.created_tick;
    let ended_ms = save
        .created_utc_ms
        .saturating_add(tick.saturating_sub(created_tick).saturating_mul(TICK_MS));
    let days = i64::try_from(ended_ms / 86_400_000).unwrap_or(0);
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Howard Hinnant's civil-from-days conversion (UTC date from unix days).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

fn narrative(save: &WorldSave, reason: &str, days: u64, winner_rival: Option<&str>) -> String {
    let districts = owned_districts(save);
    let businesses = owned_businesses(save);
    let wars = wars_won(save);
    let war_phrase = if wars == 0 {
        "no war wins".to_owned()
    } else {
        format!("{wars} war {}", if wars == 1 { "win" } else { "wins" })
    };
    match reason {
        "rival_victory" => {
            let rival = winner_rival.unwrap_or("A rival crew");
            format!(
                "On day {days}, {rival} held {} of Vesper Bay for {} days in a row. Your crew still held {} and {}, but the city's power shifted before you could break their run. This rival victory ends the run with {war_phrase}, {} and {}.",
                percent_display(CITY_CONTROL_WIN_BPS),
                HOLD_DAYS_TO_WIN,
                count_word(districts, "district", "districts"),
                count_word(businesses, "business", "businesses"),
                count_word(save.arrests, "arrest", "arrests"),
                format_cents(wallet_cents(save))
            )
        }
        "collapse" => format!(
            "On day {days}, your crew had no businesses, no districts and less than {} in cash for {} days in a row. The bank and the street both closed in, and the run ends as a loss with {boards} and {wars} war {wins} on record.",
            format_cents(COLLAPSE_CASH_CENTS),
            COLLAPSE_DAYS,
            boards = count_word(save.arrests, "arrest", "arrests"),
            wars = wars,
            wins = if wars == 1 { "win" } else { "wins" }
        ),
        _ => format!(
            "On day {days}, you had served {} days in jail in this run. The crew could not hold the city without you, and the run ends as a loss with {} and {} left behind.",
            JAIL_LOSS_DAYS,
            count_word(districts, "district", "districts"),
            count_word(businesses, "business", "businesses")
        ),
    }
}

fn finalize_run(
    conn: &Connection,
    save: &mut WorldSave,
    tick: u64,
    result: &str,
    reason: &str,
    winner_rival: Option<&str>,
) -> Result<(), AppError> {
    if save.run_end.is_some() {
        return Ok(());
    }
    let day = day_of(Tick::from_ticks(tick));
    let days = days_taken(save, day);
    let parts = score_parts(save, Some(days));
    let (score, rank) = score_and_rank(&parts);
    let title = match reason {
        "rival_victory" => format!("{} takes the city", winner_rival.unwrap_or("A rival crew")),
        "collapse" => "The crew collapsed".to_owned(),
        _ => "The crew fell apart".to_owned(),
    };
    let narrative = narrative(save, reason, days, winner_rival);
    let legacy = LegacyRunSave {
        seed: save.seed,
        result: result.to_owned(),
        days,
        score,
        rank: rank.clone(),
        date_label: date_label(save, tick),
        ended_day: day + 1,
    };
    save.legacy_runs.push(legacy);
    if save.legacy_runs.len() > 20 {
        let drop = save.legacy_runs.len() - 20;
        save.legacy_runs.drain(0..drop);
    }
    save.run_end = Some(RunEndSave {
        result: result.to_owned(),
        reason: reason.to_owned(),
        title,
        narrative,
        ended_tick: tick,
        days_taken: days,
        score,
        rank,
    });
    let label = "Run lost";
    push_activity(
        save,
        tick,
        "world",
        "trophy",
        "crimson",
        label,
        &save
            .run_end
            .as_ref()
            .map(|e| e.narrative.clone())
            .unwrap_or_default(),
    );
    let notif_id = format!("run-end-{tick}");
    let notif_title = save
        .run_end
        .as_ref()
        .map(|e| e.title.clone())
        .unwrap_or_else(|| label.to_owned());
    push_notification(save, conn, tick, &notif_id, "world", &notif_title)?;
    Ok(())
}

/// Called once per day at the day boundary after rival and police work.
pub(crate) fn run_end_day(
    conn: &Connection,
    save: &mut WorldSave,
    tick: u64,
    served_jail_day: bool,
) -> Result<(), AppError> {
    if save.run_end.is_some() {
        return Ok(());
    }
    let day = day_of(Tick::from_ticks(tick));
    let _ = day;
    let share = player_share_bps(save);
    save.peak_city_control_bps = save.peak_city_control_bps.max(share);
    // Hold streak for Boss of the City (70% for 10 days).
    if share >= CITY_CONTROL_WIN_BPS {
        save.player_hold_days = save.player_hold_days.saturating_add(1);
    } else {
        save.player_hold_days = 0;
    }
    // Hold streak for the City Sovereign stretch goal (90% for 20 days).
    if share >= STRETCH_CONTROL_BPS {
        save.stretch_hold_days = save.stretch_hold_days.saturating_add(1);
    } else {
        save.stretch_hold_days = 0;
    }
    // Hold streak for each rival.
    let rival_ids: Vec<String> = save
        .ai_organizations
        .iter()
        .map(|ai| ai.id.clone())
        .collect();
    for rival_id in &rival_ids {
        let held = rival_share_bps(save, rival_id);
        let entry = save.rival_hold_days.entry(rival_id.clone()).or_insert(0);
        if held >= CITY_CONTROL_WIN_BPS {
            *entry = entry.saturating_add(1);
        } else {
            *entry = 0;
        }
    }
    // Clean days and jail days served.
    if served_jail_day {
        save.jail_days_served = save.jail_days_served.saturating_add(1);
        save.clean_days = 0;
    } else {
        save.clean_days = save.clean_days.saturating_add(1);
    }
    // Collapse streak.
    let collapse_now = owned_businesses(save) == 0
        && owned_districts(save) == 0
        && wallet_cents(save) < COLLAPSE_CASH_CENTS;
    if collapse_now {
        save.collapse_days = save.collapse_days.saturating_add(1);
    } else {
        save.collapse_days = 0;
    }
    // Only real losses end a run. Boss of the City is a milestone handled
    // below and play continues.
    if save.jail_days_served >= u32::try_from(JAIL_LOSS_DAYS).unwrap_or(30) {
        finalize_run(conn, save, tick, "loss", "jail", None)?;
        return Ok(());
    }
    if save.collapse_days >= u32::try_from(COLLAPSE_DAYS).unwrap_or(10) {
        finalize_run(conn, save, tick, "loss", "collapse", None)?;
        return Ok(());
    }
    if let Some(winner) = rival_ids.iter().find(|id| {
        save.rival_hold_days.get(*id).copied().unwrap_or(0)
            >= u32::try_from(HOLD_DAYS_TO_WIN).unwrap_or(10)
    }) {
        let name = save
            .ai_organizations
            .iter()
            .find(|ai| &ai.id == winner)
            .map(|ai| ai.name.clone());
        finalize_run(conn, save, tick, "loss", "rival_victory", name.as_deref())?;
        return Ok(());
    }
    evaluate_milestones(conn, save, tick)?;
    Ok(())
}

fn milestone_condition(save: &WorldSave, id: &str) -> bool {
    match id {
        "first_business" => owned_businesses(save) >= 1,
        "first_district" => owned_districts(save) >= 1,
        "first_million" => wallet_cents(save) >= 100_000_000,
        "war_take" => save
            .war_history
            .iter()
            .any(|r| r.attacker == "player" && r.outcome == "taken"),
        "clean_30" => save.clean_days >= 30,
        "survive_crackdown" => save
            .police_log
            .iter()
            .any(|r| r.kind == "raid" && r.outcome != "player_arrested"),
        "truce" => save
            .war_history
            .iter()
            .any(|r| r.kind == "truce" && r.outcome == "accepted"),
        "control_40" => player_share_bps(save) >= 4_000,
        "boss_city" => save.player_hold_days >= u32::try_from(HOLD_DAYS_TO_WIN).unwrap_or(10),
        "city_sovereign" => {
            save.stretch_hold_days >= u32::try_from(STRETCH_HOLD_DAYS).unwrap_or(20)
        }
        _ => false,
    }
}

pub(crate) fn evaluate_milestones(
    conn: &Connection,
    save: &mut WorldSave,
    tick: u64,
) -> Result<(), AppError> {
    if save.run_end.is_some() {
        return Ok(());
    }
    for def in MILESTONE_DEFS {
        if save.milestones.iter().any(|m| m.id == def.id) {
            continue;
        }
        if !milestone_condition(save, def.id) {
            continue;
        }
        if def.reward_cents > 0 {
            ensure_income_source(&mut save.ledger, conn)?;
            let tx_id = format!("milestone-{}-{tick}", def.id);
            let memo = format!("Campaign milestone: {}", def.title);
            let wallet = save.character.cash_account.clone();
            crate::ledger_ops::post_transfer(
                &mut save.ledger,
                conn,
                &TransferRequest {
                    tx_id: &tx_id,
                    key: &tx_id,
                    from: INCOME_SOURCE,
                    to: &wallet,
                    cents: def.reward_cents,
                    kind: "milestone_reward",
                    memo: &memo,
                    tick,
                    created_utc_ms: tick.saturating_mul(TICK_MS),
                    actor_id: &save.character.id,
                },
            )?;
        }
        if def.reward_reputation > 0 {
            save.character.reputation = save
                .character
                .reputation
                .saturating_add(def.reward_reputation);
        }
        let reward_tokens = if def.id == "first_district" {
            0
        } else if def.id == "boss_city" {
            15
        } else if def.id == "city_sovereign" {
            20
        } else {
            2
        };
        if reward_tokens > 0 {
            crate::world::award_tokens(save, reward_tokens);
        }
        save.milestones.push(MilestoneSave {
            id: def.id.to_owned(),
            completed_tick: tick,
            reward_cents: def.reward_cents,
            reward_reputation: def.reward_reputation,
        });
        if is_celebration(def.id) && !save.pending_celebrations.iter().any(|id| id == def.id) {
            save.pending_celebrations.push(def.id.to_owned());
        }
        let reward_label = milestone_reward_label(def.reward_cents, def.reward_reputation);
        let token_note = if reward_tokens > 0 {
            format!(" +{reward_tokens} Empire Tokens")
        } else {
            String::new()
        };
        let message = format!(
            "{} ticked off. Reward: {}{token_note}.",
            def.title, reward_label
        );
        push_activity(
            save,
            tick,
            "world",
            "trophy",
            "gold",
            "Campaign milestone",
            &message,
        );
        push_notification(
            save,
            conn,
            tick,
            &format!("milestone-{}-{tick}", def.id),
            "world",
            "Campaign milestone",
        )?;
    }
    Ok(())
}

fn milestone_reward_label(cents: i64, reputation: i32) -> String {
    match (cents > 0, reputation > 0) {
        (true, true) => format!("{} and +{} reputation", format_cents(cents), reputation),
        (true, false) => format_cents(cents),
        (false, true) => format!("+{} reputation", reputation),
        (false, false) => "No reward".to_owned(),
    }
}

fn legacy_view(run: &LegacyRunSave) -> LegacyRunView {
    LegacyRunView {
        seed: run.seed,
        result: run.result.clone(),
        result_label: "Loss".to_owned(),
        days: run.days,
        score: run.score,
        rank: run.rank.clone(),
        date_label: run.date_label.clone(),
        ended_day: run.ended_day,
    }
}

fn best_legacy(save: &WorldSave) -> Option<LegacyRunView> {
    save.legacy_runs
        .iter()
        .max_by(|a, b| {
            a.score
                .cmp(&b.score)
                .then_with(|| b.days.cmp(&a.days))
                .then_with(|| a.seed.cmp(&b.seed))
        })
        .map(legacy_view)
}

fn celebration_view(save: &WorldSave, id: &str) -> Option<CelebrationView> {
    let def = MILESTONE_DEFS.iter().find(|def| def.id == id)?;
    let milestone = save.milestones.iter().find(|m| m.id == id)?;
    let day = day_of(Tick::from_ticks(milestone.completed_tick)) + 1;
    let reward_label = format!(
        "Reward: {}.",
        milestone_reward_label(def.reward_cents, def.reward_reputation)
    );
    let federal_line = if id == "boss_city" {
        Some(
            "Federal task force open: raids seize more cash, shut businesses longer, add jail days and open cases on quieter districts."
                .to_owned(),
        )
    } else {
        Some("Federal task force remains open. Rivals still contest every district.".to_owned())
    };
    match id {
        "boss_city" => Some(CelebrationView {
            id: id.to_owned(),
            eyebrow: "Boss of the City · campaign milestone".to_owned(),
            title: "The city answers to you".to_owned(),
            narrative: format!(
                "On day {day} your crew held {} of Vesper Bay for {} days in a row. The Boss of the City milestone is yours, and the run goes on. Rivals are coming back for their districts, and the federal task force is now watching your crew.",
                percent_display(CITY_CONTROL_WIN_BPS),
                HOLD_DAYS_TO_WIN
            ),
            reward_label,
            federal_line,
        }),
        "city_sovereign" => Some(CelebrationView {
            id: id.to_owned(),
            eyebrow: "City Sovereign · stretch goal".to_owned(),
            title: "Nothing moves without you".to_owned(),
            narrative: format!(
                "On day {day} your crew held {} of Vesper Bay for {} days in a row. The City Sovereign stretch goal is yours, and the run goes on. The whole city is yours to hold, and every rival still wants it back.",
                percent_display(STRETCH_CONTROL_BPS),
                STRETCH_HOLD_DAYS
            ),
            reward_label,
            federal_line,
        }),
        _ => None,
    }
}

/// Build the read model for the Empire / Wars screens and the end overlay.
pub(crate) fn build_run_view(save: &WorldSave) -> RunView {
    let share = player_share_bps(save);
    let day = day_of(Tick::from_ticks(save.tick));
    let days = days_taken(save, day);
    let hold_days = save
        .player_hold_days
        .min(u32::try_from(HOLD_DAYS_TO_WIN).unwrap_or(10));
    let hold_needed = u32::try_from(HOLD_DAYS_TO_WIN).unwrap_or(10);
    let stretch_needed = u32::try_from(STRETCH_HOLD_DAYS).unwrap_or(20);
    let stretch_hold_days = save.stretch_hold_days.min(stretch_needed);
    let progress_line = format!(
        "City control {} / {}, hold {}/{} days",
        percent_display(share),
        percent_display(CITY_CONTROL_WIN_BPS),
        hold_days,
        hold_needed
    );
    let stretch_progress_line = format!(
        "City control {} / {}, hold {}/{} days",
        percent_display(share),
        percent_display(STRETCH_CONTROL_BPS),
        stretch_hold_days,
        stretch_needed
    );
    let boss_city_done = boss_city_done(save);
    let stretch_done = save.milestones.iter().any(|m| m.id == "city_sovereign");
    let federal_open = federal_task_force_active(save);
    let celebration = save
        .pending_celebrations
        .first()
        .and_then(|id| celebration_view(save, id));
    let mut rivals: Vec<RivalRaceEntryView> = save
        .ai_organizations
        .iter()
        .map(|ai| {
            let bps = rival_share_bps(save, &ai.id);
            let held = save.rival_hold_days.get(&ai.id).copied().unwrap_or(0);
            let close = bps >= RIVAL_WARNING_BPS || held > 0;
            RivalRaceEntryView {
                rival_id: ai.id.clone(),
                rival_name: ai.name.clone(),
                share_bps: bps,
                share_display: percent_display(bps),
                hold_days: held,
                days_left: hold_needed.saturating_sub(held),
                close,
                status_label: if held > 0 {
                    format!(
                        "Hold {}/{hold_needed} days, {} left to act",
                        held,
                        hold_needed.saturating_sub(held)
                    )
                } else if close {
                    format!("{} — one push from a hold", percent_display(bps))
                } else {
                    percent_display(bps)
                },
            }
        })
        .collect();
    rivals.sort_by(|a, b| {
        b.share_bps
            .cmp(&a.share_bps)
            .then_with(|| a.rival_id.cmp(&b.rival_id))
    });
    let leader = rivals.first().cloned();
    let (leader_id, leader_name, leader_bps, leader_display, leader_hold, leader_left, near) =
        match leader {
            Some(entry) => (
                Some(entry.rival_id.clone()),
                entry.rival_name.clone(),
                entry.share_bps,
                entry.share_display.clone(),
                entry.hold_days,
                entry.days_left,
                entry.close,
            ),
            None => (
                None,
                "No rival crews".to_owned(),
                0,
                "0.0%".to_owned(),
                0,
                hold_needed,
                false,
            ),
        };
    let rival_race_line = if near && leader_hold > 0 {
        format!(
            "{} leads the rival race at {} and holds {}/{}. {} more {} and the run is lost. Act now.",
            leader_name,
            leader_display,
            leader_hold,
            hold_needed,
            leader_left,
            if leader_left == 1 { "day" } else { "days" }
        )
    } else if near {
        format!(
            "{} is closest at {} / {} — one push from a hold that could win in {} days.",
            leader_name,
            leader_display,
            percent_display(CITY_CONTROL_WIN_BPS),
            hold_needed
        )
    } else {
        format!(
            "Closest rival: {} at {}. A rival needs {} for {} days in a row to win.",
            leader_name,
            leader_display,
            percent_display(CITY_CONTROL_WIN_BPS),
            hold_needed
        )
    };
    let businesses = owned_businesses(save);
    let districts = owned_districts(save);
    let wallet = wallet_cents(save);
    let collapse_now = businesses == 0 && districts == 0 && wallet < COLLAPSE_CASH_CENTS;
    let collapse_line = if collapse_now {
        format!(
            "Collapse warning: no businesses, no districts and {} cash (under {}). {}/{} days to a loss.",
            format_cents(wallet),
            format_cents(COLLAPSE_CASH_CENTS),
            save.collapse_days,
            COLLAPSE_DAYS
        )
    } else if businesses == 0 || districts == 0 {
        format!(
            "Collapse check: {} businesses, {} districts, {} cash. You lose if you have none of either and under {} for {} days.",
            businesses,
            districts,
            format_cents(wallet),
            format_cents(COLLAPSE_CASH_CENTS),
            COLLAPSE_DAYS
        )
    } else {
        format!(
            "Collapse check safe: {} businesses, {} districts, {} cash.",
            businesses,
            districts,
            format_cents(wallet)
        )
    };
    let completed_ids: Vec<&str> = save.milestones.iter().map(|m| m.id.as_str()).collect();
    let milestones: Vec<MilestoneView> = MILESTONE_DEFS
        .iter()
        .enumerate()
        .map(|(index, def)| {
            let done = save.milestones.iter().find(|m| m.id == def.id);
            MilestoneView {
                id: def.id.to_owned(),
                order: u32::try_from(index + 1).unwrap_or(1),
                title: def.title.to_owned(),
                detail: def.detail.to_owned(),
                reward_label: milestone_reward_label(def.reward_cents, def.reward_reputation),
                completed: done.is_some(),
                completed_day: done.map(|m| day_of(Tick::from_ticks(m.completed_tick)) + 1),
                reward_cents: def.reward_cents,
                reward_reputation: def.reward_reputation,
            }
        })
        .collect();
    let next_milestones: Vec<MilestoneView> = milestones
        .iter()
        .filter(|m| !m.completed && !completed_ids.contains(&m.id.as_str()))
        .take(2)
        .cloned()
        .collect();
    let end = save.run_end.as_ref().map(|run| {
        let parts = score_parts(save, Some(run.days_taken));
        EndView {
            title: run.title.clone(),
            narrative: run.narrative.clone(),
            score: run.score,
            rank: run.rank.clone(),
            score_parts: parts,
            key_numbers: vec![
                KeyNumberView {
                    label: "Days taken".to_owned(),
                    value: run.days_taken.to_string(),
                },
                KeyNumberView {
                    label: "Cash".to_owned(),
                    value: format_cents(wallet),
                },
                KeyNumberView {
                    label: "Districts".to_owned(),
                    value: districts.to_string(),
                },
                KeyNumberView {
                    label: "Businesses".to_owned(),
                    value: businesses.to_string(),
                },
                KeyNumberView {
                    label: "Notoriety".to_owned(),
                    value: save.notoriety.to_string(),
                },
                KeyNumberView {
                    label: "Arrests".to_owned(),
                    value: save.arrests.to_string(),
                },
                KeyNumberView {
                    label: "Wars won".to_owned(),
                    value: wars_won(save).to_string(),
                },
            ],
        }
    });
    let legacy_runs: Vec<LegacyRunView> = save.legacy_runs.iter().rev().map(legacy_view).collect();
    RunView {
        ended: save.run_end.is_some(),
        result: save.run_end.as_ref().map(|r| r.result.clone()),
        result_label: if save.run_end.is_some() {
            "Loss".to_owned()
        } else {
            "In progress".to_owned()
        },
        reason: save.run_end.as_ref().map(|r| r.reason.clone()),
        end,
        city_control: share,
        city_control_display: percent_display(share),
        city_target_bps: CITY_CONTROL_WIN_BPS,
        city_target_display: percent_display(CITY_CONTROL_WIN_BPS),
        hold_days,
        hold_days_needed: hold_needed,
        hold_days_left: hold_needed.saturating_sub(hold_days),
        progress_line,
        stretch_control: share,
        stretch_display: percent_display(share),
        stretch_target_bps: STRETCH_CONTROL_BPS,
        stretch_target_display: percent_display(STRETCH_CONTROL_BPS),
        stretch_hold_days,
        stretch_hold_days_needed: stretch_needed,
        stretch_days_left: stretch_needed.saturating_sub(stretch_hold_days),
        stretch_progress_line,
        boss_city_done,
        stretch_done,
        celebration,
        federal_task_force: federal_open,
        federal_task_force_line: if federal_open {
            "Federal task force open: raids seize more cash, shut businesses longer, add jail days and open cases on quieter districts.".to_owned()
        } else {
            "Federal task force closed. Earn Boss of the City to open it.".to_owned()
        },
        rival_leader_id: leader_id,
        rival_leader_name: leader_name,
        rival_leader_bps: leader_bps,
        rival_leader_display: leader_display,
        rival_leader_hold_days: leader_hold,
        rival_leader_days_left: leader_left,
        rival_race_line,
        rival_near_finish: near,
        rivals,
        collapse_active: collapse_now || save.collapse_days > 0,
        collapse_line,
        collapse_days: save.collapse_days,
        collapse_days_needed: u32::try_from(COLLAPSE_DAYS).unwrap_or(10),
        jail_days_served: save.jail_days_served,
        jail_days_needed: u32::try_from(JAIL_LOSS_DAYS).unwrap_or(30),
        clean_days: save.clean_days,
        milestones: milestones.clone(),
        next_milestones,
        legacy_runs,
        best_legacy: best_legacy(save),
        days_taken: days,
    }
}

/// Close a full-screen milestone celebration card. Play continues.
pub fn acknowledge_celebration(
    data_dir: &Path,
    request: &CelebrationRequest,
) -> Result<DashboardState, AppError> {
    let mut loaded = load_world(data_dir)?.ok_or(WorldError::NoWorld)?;
    let index = match request.milestone_id.as_deref() {
        Some(id) => loaded
            .save
            .pending_celebrations
            .iter()
            .position(|pending| pending == id),
        None => (!loaded.save.pending_celebrations.is_empty()).then_some(0),
    };
    let Some(index) = index else {
        return Ok(DashboardState::Ready {
            dashboard: Box::new(crate::world::build_dashboard(&loaded)),
            load: loaded.load,
        });
    };
    loaded.save.pending_celebrations.remove(index);
    crate::ledger_ops::persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    get_dashboard(data_dir)
}

/// Start a fresh run from an ended one. The legacy record carries over.
pub fn new_game(data_dir: &Path, request: &NewGameRequest) -> Result<DashboardState, AppError> {
    let Some(old) = load_world(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let old_save = old.save.clone();
    let Some(end) = old_save.run_end.as_ref() else {
        return Err(WorldError::Plain(
            "Finish the current run before starting a new game.".to_owned(),
        )
        .into());
    };
    let _ = end;
    drop(old);
    let seed = request.seed.unwrap_or(if request.same_seed {
        old_save.seed
    } else {
        old_save.seed.wrapping_add(1).max(1)
    });
    let attributes: Vec<crate::AttributeValue> = old_save
        .character
        .attributes
        .iter()
        .map(|(attribute, value)| crate::AttributeValue {
            attribute: attribute.clone(),
            value: *value,
        })
        .collect();
    let create = crate::CreateWorldRequest {
        player_name: old_save.player.display_name.clone(),
        character_name: old_save.character.name.clone(),
        background: old_save.character.background.clone(),
        portrait_id: old_save.character.portrait_id.clone(),
        attributes,
    };
    let legacy = old_save.legacy_runs.clone();
    let path = crate::world_path(data_dir);
    let old_path = path.with_extension("db.old");
    let had_world = path.exists();
    if had_world {
        let _ = std::fs::remove_file(&old_path);
        std::fs::rename(&path, &old_path).map_err(|error| {
            WorldError::Plain(format!("could not set the old run aside: {error}"))
        })?;
        for suffix in ["-wal", "-shm"] {
            let side = std::path::PathBuf::from(format!("{}{suffix}", path.display()));
            let _ = std::fs::remove_file(side);
        }
    }
    let created = create_solo_world_with_seed(data_dir, &create, Some(seed));
    match created {
        Ok(_) => {
            let _ = std::fs::remove_file(&old_path);
            let _ = std::fs::remove_dir_all(crate::backup_dir(data_dir));
            let mut loaded = load_world(data_dir)?.ok_or(WorldError::NoWorld)?;
            loaded.save.seed = seed;
            loaded.save.legacy_runs = legacy;
            crate::ledger_ops::persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
            get_dashboard(data_dir)
        }
        Err(error) => {
            if had_world {
                let _ = std::fs::rename(&old_path, &path);
            }
            Err(error)
        }
    }
}
