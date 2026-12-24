//! Phase 13 police loop: district heat, investigations, raids, jail actions,
//! legal cover, lay-low orders and notoriety.

use std::path::Path;

use me_content::catalogue::{
    BRIBE_COOLDOWN_DAYS, BRIBE_HEAT_CENTS, BRIBE_NOTORIETY_CENTS, BRIBE_RANK_CENTS,
    BRIBE_STAGE_BASE_CENTS, BRIBE_STAGE_MIN_RANK_INDEX, DISTRICT_HEAT_CRACKDOWN_AT,
    DISTRICT_HEAT_DECAY_PER_DAY, DISTRICT_HEAT_GUARD_SHOOTOUT, DISTRICT_HEAT_HOT_AT,
    DISTRICT_HEAT_LAY_LOW_DECAY_PER_DAY, DISTRICT_HEAT_MAX, DISTRICT_HEAT_RIVAL_RAID,
    DISTRICT_HEAT_WAR_ATTACK, DISTRICT_HEAT_WAR_DECLARE, DISTRICT_HEAT_WAR_TAKEN,
    DISTRICT_HEAT_WATCHED_AT, FEDERAL_RAID_JAIL_BONUS_DAYS, FEDERAL_SHUTDOWN_BONUS_DAYS,
    GUARD_TIER_HIRE_COST_CENTS, GUARD_TIER_LABELS, INVESTIGATION_PATROL_DAYS,
    INVESTIGATION_RAID_SQUAD_DAYS, INVESTIGATION_START_HEAT, INVESTIGATION_WARRANT_DAYS,
    JAIL_CREW_COST_CENTS, JAIL_FIXER_BASE_CENTS, JAIL_FIXER_COOLDOWN_DAYS, JAIL_FIXER_DAY_CENTS,
    JAIL_FIXER_NOTORIETY_CENTS, JAIL_LAWYER_BASE_CENTS, JAIL_LAWYER_COOLDOWN_DAYS,
    JAIL_LAWYER_DAY_CENTS, JAIL_LAWYER_NOTORIETY_CENTS, JAIL_LAWYER_RANK_CENTS,
    LAWYER_COOLDOWN_DAYS, LAWYER_RETAINER_BASE_CENTS, LAWYER_RETAINER_DAYS,
    LAWYER_RETAINER_NOTORIETY_CENTS, LAWYER_RETAINER_RANK_CENTS, LAY_LOW_COOLDOWN_DAYS,
    LAY_LOW_DAYS, LAY_LOW_HEAT_CUT, NOTORIETY_ARREST_GAIN, NOTORIETY_DISTRICT_LOST_GAIN,
    NOTORIETY_MAX, NOTORIETY_WAR_ATTACK_GAIN, NOTORIETY_WAR_DECLARE_GAIN, NOTORIETY_WAR_TAKEN_GAIN,
    POLICE_LOG_CAP,
};
use me_core::police::wanted_level;
use me_core::ranks::{ALL_RANKS, CriminalRank};
use me_core::rng::{RngDomain, RngStream};
use me_core::time::{TICK_MS, TICKS_PER_DAY, Tick, day_of};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::ledger_ops::{
    SINK_ACCOUNT, TransferRequest, balance_or_zero, persist_world, post_transfer, push_activity,
    push_notification,
};
use crate::proof::AppError;
use crate::world::{
    CITY_ACCOUNT, DashboardView, InvestigationSave, PoliceRecordSave, WorldError, WorldSave,
    build_dashboard, format_ago, format_cents, format_duration, load_and_advance, rank_display,
};

const STAGE_IDS: [&str; 3] = ["patrols", "warrant", "raid_squad"];
const STAGE_LABELS: [&str; 3] = ["Patrols", "Warrants", "Raid Squad"];
const OFFICIAL_IDS: [&str; 3] = ["patrol_captain", "duty_magistrate", "precinct_chief"];
const OFFICIAL_NAMES: [&str; 3] = ["Mara Voss", "Ellis Crane", "Anton Rourke"];
const OFFICIAL_TITLES: [&str; 3] = ["Patrol Captain", "Duty Magistrate", "Precinct Chief"];
const STAGE_DAYS: [u64; 3] = [
    INVESTIGATION_PATROL_DAYS,
    INVESTIGATION_WARRANT_DAYS,
    INVESTIGATION_RAID_SQUAD_DAYS,
];
const RAID_OUTCOME_LABELS: [(&str, &str); 4] = [
    ("business_shutdown", "Business shut down"),
    ("cash_seized", "Cash seized"),
    ("guard_arrested", "Guard officer arrested"),
    ("player_arrested", "Player arrested"),
];

// ---------------------------------------------------------------------------
// View DTOs
// ---------------------------------------------------------------------------

/// Police read model for the Police screen and the Empire stats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoliceView {
    pub heat: u32,
    pub wanted_level: u8,
    pub wanted_label: String,
    pub notoriety: u32,
    pub notoriety_label: String,
    pub rank_name: String,
    pub rank_index: u8,
    pub reputation: i32,
    pub jailed: bool,
    pub release_tick: Option<u64>,
    pub release_day_label: Option<String>,
    pub jail_remaining_days: u32,
    pub jail_remaining_display: Option<String>,
    pub crew_running_active: bool,
    pub crew_running_until_label: Option<String>,
    pub crew_income_share_label: String,
    pub lay_low_active: bool,
    pub lay_low_days_left: u32,
    pub lay_low_until_label: Option<String>,
    pub lay_low_days: u32,
    pub lay_low_cooldown_days_left: u32,
    pub lay_low_cost_label: String,
    pub can_lay_low: bool,
    pub lay_low_block_reason: Option<String>,
    pub lawyer_active: bool,
    pub lawyer_days_left: u32,
    pub lawyer_until_label: Option<String>,
    pub lawyer_cost_cents: i64,
    pub lawyer_cost_display: String,
    pub lawyer_effect_label: String,
    pub can_hire_lawyer: bool,
    pub hire_lawyer_block_reason: Option<String>,
    pub bribe_cooldown_days_left: u32,
    pub lawyer_cooldown_days_left: u32,
    pub next_action: String,
    pub districts: Vec<DistrictHeatView>,
    pub investigations: Vec<InvestigationView>,
    pub log: Vec<PoliceRecordView>,
    // Jail actions.
    pub jail_lawyer_cost_cents: i64,
    pub jail_lawyer_cost_display: String,
    pub can_jail_lawyer: bool,
    pub jail_lawyer_block_reason: Option<String>,
    pub jail_lawyer_cooldown_days_left: u32,
    pub fixer_cost_cents: i64,
    pub fixer_cost_display: String,
    pub can_pay_fixer: bool,
    pub fixer_block_reason: Option<String>,
    pub fixer_cooldown_days_left: u32,
    pub order_crew_cost_cents: i64,
    pub order_crew_cost_display: String,
    pub can_order_crew: bool,
    pub order_crew_block_reason: Option<String>,
    pub can_serve_time: bool,
    pub serve_time_block_reason: Option<String>,
    pub serve_time_label: String,
}

/// Heat of one district and any investigation on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictHeatView {
    pub district_id: String,
    pub district_name: String,
    pub holder_name: String,
    pub controlled_by_player: bool,
    pub heat: u32,
    pub level: String,
    pub label: String,
    pub heat_label: String,
    pub cooling_label: String,
    pub investigation_stage: Option<String>,
    pub investigation_stage_label: Option<String>,
    pub investigation_countdown_label: Option<String>,
    pub next_action: String,
}

/// One live investigation as shown on the Police screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvestigationView {
    pub id: String,
    pub district_id: String,
    pub district_name: String,
    pub stage: String,
    pub stage_label: String,
    pub stage_index: u8,
    pub stages: Vec<String>,
    pub stage_ends_tick: u64,
    pub countdown_label: String,
    pub stage_ends_day_label: String,
    pub started_time_label: String,
    pub heat: u32,
    pub heat_label: String,
    pub official_id: String,
    pub official_name: String,
    pub official_title: String,
    pub wanted_level: u8,
    pub bribe_cost_cents: i64,
    pub bribe_cost_display: String,
    pub can_bribe: bool,
    pub bribe_block_reason: Option<String>,
    pub bribe_cooldown_days_left: u32,
    pub next_action: String,
    pub story: String,
}

/// One readable police log entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoliceRecordView {
    pub at_tick: u64,
    pub time_label: String,
    pub day_label: String,
    pub district_id: String,
    pub district_name: String,
    pub kind: String,
    pub kind_label: String,
    pub title: String,
    pub message: String,
    pub outcome: String,
    pub outcome_label: String,
    pub cost_cents: i64,
    pub cost_display: String,
}

// ---------------------------------------------------------------------------
// Requests, notices and result
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoliceDistrictRequest {
    pub district_id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoliceEmptyRequest {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoliceNotice {
    pub action: String,
    pub title: String,
    pub message: String,
    pub district_id: Option<String>,
    pub cost_cents: i64,
    pub cost_display: String,
    pub cooldown_days_left: u32,
    pub state_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoliceActionResult {
    pub notice: PoliceNotice,
    pub dashboard: Box<DashboardView>,
}

// ---------------------------------------------------------------------------
// Pure helpers and read model
// ---------------------------------------------------------------------------

/// District heat, zero when missing.
pub(crate) fn district_heat(save: &WorldSave, district_id: &str) -> u32 {
    save.district_heat
        .get(district_id)
        .copied()
        .unwrap_or(0)
        .min(DISTRICT_HEAT_MAX)
}

/// Heat level id for a heat value.
pub(crate) fn heat_level(heat: u32) -> &'static str {
    if heat >= DISTRICT_HEAT_CRACKDOWN_AT {
        "crackdown"
    } else if heat >= DISTRICT_HEAT_HOT_AT {
        "hot"
    } else if heat >= DISTRICT_HEAT_WATCHED_AT {
        "watched"
    } else {
        "quiet"
    }
}

/// Plain heat label for a heat value.
pub(crate) fn heat_level_label(heat: u32) -> &'static str {
    match heat_level(heat) {
        "crackdown" => "Crackdown",
        "hot" => "Hot",
        "watched" => "Watched",
        _ => "Quiet",
    }
}

/// Label with the plain integer heat value, for example `Watched · 180`.
pub(crate) fn heat_label(heat: u32) -> String {
    format!("{} · {}", heat_level_label(heat), heat)
}

/// Notoriety band label.
pub(crate) fn notoriety_label(notoriety: u32) -> &'static str {
    match notoriety {
        0..=9 => "Unknown",
        10..=24 => "Known face",
        25..=49 => "Rising name",
        50..=79 => "Feared operator",
        _ => "City legend",
    }
}

fn stage_index(stage: &str) -> usize {
    STAGE_IDS.iter().position(|id| *id == stage).unwrap_or(0)
}

fn days_left(last_tick: Option<u64>, tick: u64, cooldown_days: u64) -> u32 {
    let Some(last) = last_tick else {
        return 0;
    };
    let ready = last.saturating_add(cooldown_days.saturating_mul(TICKS_PER_DAY));
    if tick >= ready {
        0
    } else {
        u32::try_from((ready - tick).div_ceil(TICKS_PER_DAY)).unwrap_or(u32::MAX)
    }
}

fn remaining_days(until: u64, tick: u64) -> u32 {
    if until <= tick {
        0
    } else {
        u32::try_from((until - tick).div_ceil(TICKS_PER_DAY)).unwrap_or(u32::MAX)
    }
}

fn day_label(tick: u64) -> String {
    format!("Day {}", day_of(Tick::from_ticks(tick)) + 1)
}

pub(crate) fn bribe_cost(save: &WorldSave, stage: usize, heat: u32) -> i64 {
    let rank_index = i64::from(CriminalRank::from_xp(save.character.xp).index());
    BRIBE_STAGE_BASE_CENTS[stage.min(2)]
        + i64::from(heat.min(1_000)) * BRIBE_HEAT_CENTS
        + rank_index * BRIBE_RANK_CENTS
        + i64::from(save.notoriety.min(NOTORIETY_MAX)) * BRIBE_NOTORIETY_CENTS
}

pub(crate) fn lawyer_retainer_cost(save: &WorldSave) -> i64 {
    let rank_index = i64::from(CriminalRank::from_xp(save.character.xp).index());
    LAWYER_RETAINER_BASE_CENTS
        + rank_index * LAWYER_RETAINER_RANK_CENTS
        + i64::from(save.notoriety.min(NOTORIETY_MAX)) * LAWYER_RETAINER_NOTORIETY_CENTS
}

fn jail_lawyer_cost(save: &WorldSave, remaining: u32) -> i64 {
    let rank_index = i64::from(CriminalRank::from_xp(save.character.xp).index());
    JAIL_LAWYER_BASE_CENTS
        + i64::from(remaining) * JAIL_LAWYER_DAY_CENTS
        + rank_index * JAIL_LAWYER_RANK_CENTS
        + i64::from(save.notoriety.min(NOTORIETY_MAX)) * JAIL_LAWYER_NOTORIETY_CENTS
}

fn fixer_cost(save: &WorldSave, remaining: u32) -> i64 {
    JAIL_FIXER_BASE_CENTS
        + i64::from(remaining) * JAIL_FIXER_DAY_CENTS
        + i64::from(save.notoriety.min(NOTORIETY_MAX)) * JAIL_FIXER_NOTORIETY_CENTS
}

fn outcome_label(outcome: &str) -> String {
    match outcome {
        "business_shutdown" => "Business shut down".to_owned(),
        "cash_seized" => "Cash seized".to_owned(),
        "guard_arrested" => "Guard officer arrested".to_owned(),
        "player_arrested" => "Player arrested".to_owned(),
        "opened" => "Investigation opened".to_owned(),
        "warrant" => "Warrant issued".to_owned(),
        "raid_squad" => "Raid squad assigned".to_owned(),
        "bribe" => "Bribe accepted".to_owned(),
        "lay_low" => "Laying low".to_owned(),
        "lawyer" => "Lawyer retained".to_owned(),
        "case_work" => "Case worked down".to_owned(),
        "fixer" => "Fixer paid".to_owned(),
        "crew_order" => "Crew ordered".to_owned(),
        "release" => "Released".to_owned(),
        "serve" => "Time served".to_owned(),
        _ => "Recorded".to_owned(),
    }
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "investigation" => "Investigation",
        "raid" => "Raid",
        "bribe" => "Bribe",
        "lay_low" => "Lay low",
        "lawyer" => "Lawyer",
        "arrest" => "Arrest",
        "case_work" => "Case work",
        "fixer" => "Fixer",
        "crew_order" => "Crew order",
        "release" => "Release",
        "serve" => "Serve time",
        _ => "Police",
    }
}

/// The whole police read model. It only reads the save and never moves money.
pub(crate) fn build_police_view(save: &WorldSave) -> PoliceView {
    let tick = save.tick;
    let rank = CriminalRank::from_xp(save.character.xp);
    let wallet = balance_or_zero(&save.ledger, &save.character.cash_account);
    let wanted = wanted_level(save.character.heat);
    let jailed = save.character.jail_until_tick > tick;
    let release_tick = if jailed {
        Some(save.character.jail_until_tick)
    } else {
        None
    };
    let jail_days = remaining_days(save.character.jail_until_tick, tick);
    let crew_running_active = jailed && save.crew_running_until_tick > tick;
    let crew_running_until_label = if crew_running_active {
        Some(day_label(save.crew_running_until_tick))
    } else {
        None
    };
    let lay_low_active = save.lay_low_until_tick > tick;
    let lay_low_days_left = remaining_days(save.lay_low_until_tick, tick);
    let lay_low_until_label = if lay_low_active {
        Some(day_label(save.lay_low_until_tick))
    } else {
        None
    };
    let lay_low_cooldown_days_left = days_left(save.last_lay_low_tick, tick, LAY_LOW_COOLDOWN_DAYS);
    let lawyer_active = save.lawyer_until_tick > tick;
    let lawyer_days_left = remaining_days(save.lawyer_until_tick, tick);
    let lawyer_until_label = if lawyer_active {
        Some(day_label(save.lawyer_until_tick))
    } else {
        None
    };
    let bribe_cooldown_days_left = days_left(save.last_bribe_tick, tick, BRIBE_COOLDOWN_DAYS);
    let lawyer_cooldown_days_left = days_left(save.last_lawyer_tick, tick, LAWYER_COOLDOWN_DAYS);
    let lawyer_cost = lawyer_retainer_cost(save);

    let lay_low_block_reason = if jailed {
        Some("You are in jail. Use the jail actions until you are released.".to_owned())
    } else if lay_low_active {
        Some(format!(
            "You are already laying low for {} more {}.",
            lay_low_days_left,
            plural_day(u64::from(lay_low_days_left))
        ))
    } else if lay_low_cooldown_days_left > 0 {
        Some(format!(
            "You laid low recently. You can lay low again in {} {}.",
            lay_low_cooldown_days_left,
            plural_day(u64::from(lay_low_cooldown_days_left))
        ))
    } else {
        None
    };
    let lay_low_cost_label = format!(
        "{} days without crimes or attacks; cools every district by {} now and {} extra per day",
        LAY_LOW_DAYS, LAY_LOW_HEAT_CUT, DISTRICT_HEAT_LAY_LOW_DECAY_PER_DAY
    );

    let mut hire_lawyer_block_reason = if jailed {
        Some("You are in jail. Use the jail lawyer action instead.".to_owned())
    } else if lawyer_active {
        Some(format!(
            "Your lawyer retainer is active for {} more {}.",
            lawyer_days_left,
            plural_day(u64::from(lawyer_days_left))
        ))
    } else if lawyer_cooldown_days_left > 0 {
        Some(format!(
            "You paid a retainer recently. You can hire again in {} {}.",
            lawyer_cooldown_days_left,
            plural_day(u64::from(lawyer_cooldown_days_left))
        ))
    } else {
        None
    };
    if hire_lawyer_block_reason.is_none() && wallet < lawyer_cost {
        hire_lawyer_block_reason = Some(format!(
            "A lawyer retainer costs {}. You have {}.",
            format_cents(lawyer_cost),
            format_cents(wallet)
        ));
    }
    let can_hire_lawyer = hire_lawyer_block_reason.is_none();

    // Jail actions.
    let jail_lawyer_cost = if jailed {
        jail_lawyer_cost(save, jail_days)
    } else {
        jail_lawyer_cost(save, 0)
    };
    let jail_lawyer_cooldown =
        days_left(save.last_case_lawyer_tick, tick, JAIL_LAWYER_COOLDOWN_DAYS);
    let fixer_cost_value = if jailed {
        fixer_cost(save, jail_days)
    } else {
        fixer_cost(save, 0)
    };
    let fixer_cooldown = days_left(save.last_fixer_tick, tick, JAIL_FIXER_COOLDOWN_DAYS);

    let jail_lawyer_block = if !jailed {
        Some("You are not in jail.".to_owned())
    } else if jail_lawyer_cooldown > 0 {
        Some(format!(
            "Your lawyer already filed today. Wait {} {}.",
            jail_lawyer_cooldown,
            plural_day(u64::from(jail_lawyer_cooldown))
        ))
    } else if wallet < jail_lawyer_cost {
        Some(format!(
            "A jail lawyer motion costs {}. You have {}.",
            format_cents(jail_lawyer_cost),
            format_cents(wallet)
        ))
    } else {
        None
    };
    let can_jail_lawyer = jail_lawyer_block.is_none();
    let fixer_block = if !jailed {
        Some("You are not in jail.".to_owned())
    } else if fixer_cooldown > 0 {
        Some(format!(
            "You already paid a fixer recently. Wait {} {}.",
            fixer_cooldown,
            plural_day(u64::from(fixer_cooldown))
        ))
    } else if wallet < fixer_cost_value {
        Some(format!(
            "A fixer costs {}. You have {}.",
            format_cents(fixer_cost_value),
            format_cents(wallet)
        ))
    } else {
        None
    };
    let can_pay_fixer = fixer_block.is_none();
    let order_crew_block = if !jailed {
        Some("You are not in jail.".to_owned())
    } else if crew_running_active {
        Some("Your crew is already keeping businesses running.".to_owned())
    } else if wallet < JAIL_CREW_COST_CENTS {
        Some(format!(
            "Ordering the crew costs {}. You have {}.",
            format_cents(JAIL_CREW_COST_CENTS),
            format_cents(wallet)
        ))
    } else {
        None
    };
    let can_order_crew = order_crew_block.is_none();
    let serve_time_block = if jailed {
        None
    } else {
        Some("You are not in jail.".to_owned())
    };
    let can_serve_time = jailed;

    // District heat list and investigations.
    let mut districts: Vec<DistrictHeatView> = Vec::new();
    for district in &save.districts {
        let heat = district_heat(save, &district.district_id);
        let inv = save
            .investigations
            .iter()
            .find(|inv| inv.district_id == district.district_id);
        let (inv_stage, inv_stage_label, inv_countdown) = match inv {
            Some(inv) => (
                Some(inv.stage.clone()),
                Some(STAGE_LABELS[stage_index(&inv.stage)].to_owned()),
                Some(format!(
                    "{} left",
                    format_duration(inv.stage_ends_tick.saturating_sub(tick) * 60)
                )),
            ),
            None => (None, None, None),
        };
        let next_action = if let Some(inv) = inv {
            format!(
                "{} stage ends in {}.",
                STAGE_LABELS[stage_index(&inv.stage)],
                format_duration(inv.stage_ends_tick.saturating_sub(tick) * 60)
            )
        } else if heat >= INVESTIGATION_START_HEAT {
            "High heat: lay low or a case opens.".to_owned()
        } else if heat >= DISTRICT_HEAT_WATCHED_AT {
            format!(
                "{} more heat opens a case.",
                INVESTIGATION_START_HEAT.saturating_sub(heat)
            )
        } else {
            format!("Quiet. Cools {DISTRICT_HEAT_DECAY_PER_DAY}/day.")
        };
        districts.push(DistrictHeatView {
            district_id: district.district_id.clone(),
            district_name: district.name.clone(),
            holder_name: district.controller_name.clone(),
            controlled_by_player: district.controller_type == "org",
            heat,
            level: heat_level(heat).to_owned(),
            label: heat_level_label(heat).to_owned(),
            heat_label: heat_label(heat),
            cooling_label: format!("Cools {DISTRICT_HEAT_DECAY_PER_DAY}/day"),
            investigation_stage: inv_stage,
            investigation_stage_label: inv_stage_label,
            investigation_countdown_label: inv_countdown,
            next_action,
        });
    }

    let mut investigations: Vec<InvestigationView> = Vec::new();
    for inv in &save.investigations {
        let idx = stage_index(&inv.stage);
        let heat = district_heat(save, &inv.district_id);
        let cost = bribe_cost(save, idx, heat);
        let cooldown = bribe_cooldown_days_left;
        let min_rank = BRIBE_STAGE_MIN_RANK_INDEX[idx];
        let official_name = OFFICIAL_NAMES[idx];
        let official_title = OFFICIAL_TITLES[idx];
        let block: Option<String> = if cooldown > 0 {
            Some(format!(
                "You bribed an official recently. Wait {} {}.",
                cooldown,
                plural_day(u64::from(cooldown))
            ))
        } else if rank.index() < min_rank {
            let required = rank_from_index(min_rank);
            Some(format!(
                "{official_title} {official_name} only takes calls from {} rank or higher. Your rank is {}.",
                rank_name(required),
                rank_name(rank)
            ))
        } else if wallet < cost {
            Some(format!(
                "Bribing {official_title} {official_name} costs {}. You have {}.",
                format_cents(cost),
                format_cents(wallet)
            ))
        } else {
            None
        };
        let can_bribe = block.is_none();
        let countdown = format_duration(inv.stage_ends_tick.saturating_sub(tick) * 60);
        let bribe_phrase = if can_bribe {
            format!(
                "Bribe {official_title} {official_name} for {}",
                format_cents(cost)
            )
        } else {
            format!(
                "Bribe locked: {}",
                block.clone().unwrap_or_else(|| "not available".to_owned())
            )
        };
        let story = match idx {
            0 => format!(
                "{} patrols are watching {} after heat reached {}. They are gathering evidence for a warrant.",
                official_title, inv.district_name, inv.heat_at_start
            ),
            1 => format!(
                "{} signed a warrant for {} after the patrol reports. A raid squad is next unless the case is answered.",
                official_title, inv.district_name
            ),
            _ => format!(
                "{} has a raid squad ready for {}. When the countdown ends, the raid hits.",
                official_title, inv.district_name
            ),
        };
        let next_action =
            format!("{bribe_phrase}, lay low for {LAY_LOW_DAYS} days, or let it run.");
        investigations.push(InvestigationView {
            id: inv.id.clone(),
            district_id: inv.district_id.clone(),
            district_name: inv.district_name.clone(),
            stage: inv.stage.clone(),
            stage_label: STAGE_LABELS[idx].to_owned(),
            stage_index: u8::try_from(idx).unwrap_or(0),
            stages: STAGE_LABELS.iter().map(|s| (*s).to_owned()).collect(),
            stage_ends_tick: inv.stage_ends_tick,
            countdown_label: countdown.clone(),
            stage_ends_day_label: day_label(inv.stage_ends_tick),
            started_time_label: format_ago(tick, inv.started_tick),
            heat,
            heat_label: heat_label(heat),
            official_id: inv.official_id.clone(),
            official_name: official_name.to_owned(),
            official_title: official_title.to_owned(),
            wanted_level: wanted,
            bribe_cost_cents: cost,
            bribe_cost_display: format_cents(cost),
            can_bribe,
            bribe_block_reason: block,
            bribe_cooldown_days_left: cooldown,
            next_action,
            story,
        });
    }

    let next_action = if jailed {
        "You are in jail. Work the case down with a lawyer, pay a fixer, order your crew or serve your time."
            .to_owned()
    } else if let Some(inv) = investigations.first() {
        format!("{}: {}", inv.district_name, inv.next_action)
    } else if let Some(hot) = districts
        .iter()
        .filter(|d| d.heat >= DISTRICT_HEAT_WATCHED_AT)
        .max_by_key(|d| d.heat)
    {
        format!(
            "{} ({}) is {} more heat from an investigation. Lay low or hire a lawyer.",
            hot.district_name,
            hot.heat_label,
            INVESTIGATION_START_HEAT.saturating_sub(hot.heat)
        )
    } else {
        "No investigation is active. Keep heat low and collect income.".to_owned()
    };

    let mut log: Vec<PoliceRecordView> = save
        .police_log
        .iter()
        .rev()
        .map(|record| PoliceRecordView {
            at_tick: record.at_tick,
            time_label: format_ago(tick, record.at_tick),
            day_label: day_label(record.at_tick),
            district_id: record.district_id.clone(),
            district_name: record.district_name.clone(),
            kind: record.kind.clone(),
            kind_label: kind_label(&record.kind).to_owned(),
            title: record.title.clone(),
            message: record.message.clone(),
            outcome: record.outcome.clone(),
            outcome_label: outcome_label(&record.outcome),
            cost_cents: record.cost_cents,
            cost_display: record.cost_label.clone(),
        })
        .collect();
    log.truncate(POLICE_LOG_CAP);

    PoliceView {
        heat: save.character.heat,
        wanted_level: wanted,
        wanted_label: if wanted == 0 {
            "Clean".to_owned()
        } else {
            format!("Wanted level {wanted}")
        },
        notoriety: save.notoriety,
        notoriety_label: notoriety_label(save.notoriety).to_owned(),
        rank_name: rank_name(rank),
        rank_index: rank.index(),
        reputation: save.character.reputation,
        jailed,
        release_tick,
        release_day_label: release_tick.map(day_label),
        jail_remaining_days: jail_days,
        jail_remaining_display: if jailed {
            Some(format_duration(
                save.character.jail_until_tick.saturating_sub(tick) * 60,
            ))
        } else {
            None
        },
        crew_running_active,
        crew_running_until_label,
        crew_income_share_label: if jailed && crew_running_active {
            "Businesses run at 50% income while your crew holds them.".to_owned()
        } else if jailed {
            "Businesses post no income while you are jailed unless you order the crew.".to_owned()
        } else {
            "Businesses post normal income while you are free.".to_owned()
        },
        lay_low_active,
        lay_low_days_left,
        lay_low_until_label,
        lay_low_days: u32::try_from(LAY_LOW_DAYS).unwrap_or(3),
        lay_low_cooldown_days_left,
        lay_low_cost_label,
        can_lay_low: lay_low_block_reason.is_none(),
        lay_low_block_reason,
        lawyer_active,
        lawyer_days_left,
        lawyer_until_label,
        lawyer_cost_cents: lawyer_cost,
        lawyer_cost_display: format_cents(lawyer_cost),
        lawyer_effect_label: format!(
            "Softens the next charge: half the jail days and half the cash seized, for {} days.",
            LAWYER_RETAINER_DAYS
        ),
        can_hire_lawyer,
        hire_lawyer_block_reason,
        bribe_cooldown_days_left,
        lawyer_cooldown_days_left,
        next_action,
        districts,
        investigations,
        log,
        jail_lawyer_cost_cents: jail_lawyer_cost,
        jail_lawyer_cost_display: format_cents(jail_lawyer_cost),
        can_jail_lawyer,
        jail_lawyer_block_reason: jail_lawyer_block,
        jail_lawyer_cooldown_days_left: jail_lawyer_cooldown,
        fixer_cost_cents: fixer_cost_value,
        fixer_cost_display: format_cents(fixer_cost_value),
        can_pay_fixer,
        fixer_block_reason: fixer_block,
        fixer_cooldown_days_left: fixer_cooldown,
        order_crew_cost_cents: JAIL_CREW_COST_CENTS,
        order_crew_cost_display: format_cents(JAIL_CREW_COST_CENTS),
        can_order_crew,
        order_crew_block_reason: order_crew_block,
        can_serve_time,
        serve_time_block_reason: serve_time_block,
        serve_time_label: "Serve one day in jail".to_owned(),
    }
}

fn rank_from_index(index: u8) -> CriminalRank {
    ALL_RANKS
        .get(usize::from(index))
        .copied()
        .unwrap_or(CriminalRank::Associate)
}

fn rank_name(rank: CriminalRank) -> String {
    match rank {
        CriminalRank::Civilian => "Civilian",
        CriminalRank::Associate => "Associate",
        CriminalRank::Runner => "Runner",
        CriminalRank::Enforcer => "Enforcer",
        CriminalRank::Collector => "Collector",
        CriminalRank::Capo => "Capo",
        CriminalRank::Lieutenant => "Lieutenant",
        CriminalRank::Underboss => "Underboss",
        CriminalRank::Consigliere => "Consigliere",
        CriminalRank::Boss => "Boss",
        CriminalRank::Don => "Don",
    }
    .to_owned()
}

fn plural_day(days: u64) -> &'static str {
    if days == 1 { "day" } else { "days" }
}

// ---------------------------------------------------------------------------
// Heat, notoriety and investigations
// ---------------------------------------------------------------------------

/// Add notoriety, clamped to 0..=NOTORIETY_MAX.
pub(crate) fn add_notoriety(save: &mut WorldSave, amount: u32) {
    save.notoriety = save.notoriety.saturating_add(amount).min(NOTORIETY_MAX);
}

/// Public hook for crimes, raids and wars: add district heat and possibly
/// open an investigation when heat reaches the hot threshold.
pub(crate) fn add_district_heat(save: &mut WorldSave, district_id: &str, amount: u32, tick: u64) {
    if amount == 0 || !save.districts.iter().any(|d| d.district_id == district_id) {
        return;
    }
    let current = district_heat(save, district_id);
    let next = current.saturating_add(amount).min(DISTRICT_HEAT_MAX);
    if next == 0 {
        save.district_heat.remove(district_id);
    } else {
        save.district_heat.insert(district_id.to_owned(), next);
    }
    maybe_start_investigation(save, district_id, tick);
}

pub(crate) fn maybe_start_investigation(save: &mut WorldSave, district_id: &str, tick: u64) {
    if save.lay_low_until_tick > tick {
        return;
    }
    let heat = district_heat(save, district_id);
    if heat < INVESTIGATION_START_HEAT {
        return;
    }
    if save
        .investigations
        .iter()
        .any(|inv| inv.district_id == district_id)
    {
        return;
    }
    let Some(district) = save
        .districts
        .iter()
        .find(|d| d.district_id == district_id)
        .cloned()
    else {
        return;
    };
    let stage_ends = tick.saturating_add(STAGE_DAYS[0].saturating_mul(TICKS_PER_DAY));
    let investigation = InvestigationSave {
        id: format!("inv-{district_id}-{tick}"),
        district_id: district_id.to_owned(),
        district_name: district.name.clone(),
        stage: STAGE_IDS[0].to_owned(),
        stage_started_tick: tick,
        stage_ends_tick: stage_ends,
        started_tick: tick,
        heat_at_start: heat,
        official_id: OFFICIAL_IDS[0].to_owned(),
    };
    save.investigations.push(investigation);
    let message = format!(
        "Police opened a patrol investigation in {} after district heat reached {} ({}). The Patrols stage ends on {} ({}). Answer it: bribe Patrol Captain {} or lay low for {} days.",
        district.name,
        heat,
        heat_label(heat),
        day_label(stage_ends),
        format_duration((stage_ends.saturating_sub(tick)) * 60),
        OFFICIAL_NAMES[0],
        LAY_LOW_DAYS
    );
    record_police(
        save,
        tick,
        &district.district_id,
        &district.name,
        "investigation",
        "Investigation opened",
        &message,
        "opened",
        0,
        "No cash cost",
    );
    push_activity(
        save,
        tick,
        "police",
        "shield",
        "police",
        "Investigation opened",
        &message,
    );
}

#[allow(clippy::too_many_arguments)]
fn record_police(
    save: &mut WorldSave,
    tick: u64,
    district_id: &str,
    district_name: &str,
    kind: &str,
    title: &str,
    message: &str,
    outcome: &str,
    cost_cents: i64,
    cost_label: &str,
) {
    save.police_log.push(PoliceRecordSave {
        at_tick: tick,
        district_id: district_id.to_owned(),
        district_name: district_name.to_owned(),
        kind: kind.to_owned(),
        title: title.to_owned(),
        message: message.to_owned(),
        outcome: outcome.to_owned(),
        cost_cents,
        cost_label: cost_label.to_owned(),
    });
    if save.police_log.len() > POLICE_LOG_CAP {
        let drop = save.police_log.len() - POLICE_LOG_CAP;
        save.police_log.drain(0..drop);
    }
}

/// Migration hook for version 10 saves: clamp heat and notoriety values.
pub(crate) fn upgrade_police(save: &mut WorldSave) {
    let heat: Vec<(String, u32)> = save
        .district_heat
        .iter()
        .map(|(id, value)| (id.clone(), (*value).min(DISTRICT_HEAT_MAX)))
        .filter(|(_, value)| *value > 0)
        .collect();
    save.district_heat = heat.into_iter().collect();
    save.notoriety = save.notoriety.min(NOTORIETY_MAX);
}

/// Deterministic raid roll 0..=99 keyed by seed, tick and district.
pub fn police_raid_roll(seed: u64, tick: u64, district_id: &str) -> u32 {
    let mut rng = RngStream::keyed(
        seed,
        Tick::from_ticks(tick),
        RngDomain::Police,
        &format!("police-raid:{district_id}"),
    );
    rng.below(100)
}

/// Choose the raid outcome id from a roll and what the district holds.
pub fn raid_outcome_kind(
    roll: u32,
    has_business: bool,
    has_cash: bool,
    has_guard: bool,
) -> &'static str {
    let roll = roll % 100;
    if roll < 30 {
        if has_business {
            return RAID_OUTCOME_LABELS[0].0;
        }
        if has_cash {
            return RAID_OUTCOME_LABELS[1].0;
        }
        if has_guard {
            return RAID_OUTCOME_LABELS[2].0;
        }
        return RAID_OUTCOME_LABELS[3].0;
    }
    if roll < 55 {
        if has_cash {
            return RAID_OUTCOME_LABELS[1].0;
        }
        if has_guard {
            return RAID_OUTCOME_LABELS[2].0;
        }
        if has_business {
            return RAID_OUTCOME_LABELS[0].0;
        }
        return RAID_OUTCOME_LABELS[3].0;
    }
    if roll < 75 {
        if has_guard {
            return RAID_OUTCOME_LABELS[2].0;
        }
        if has_business {
            return RAID_OUTCOME_LABELS[0].0;
        }
        if has_cash {
            return RAID_OUTCOME_LABELS[1].0;
        }
        return RAID_OUTCOME_LABELS[3].0;
    }
    RAID_OUTCOME_LABELS[3].0
}

fn raid_jail_days(heat: u32, notoriety: u32, lawyer_active: bool, federal: bool) -> (u64, bool) {
    let evidence = (heat / 50).max(1);
    let local = u64::from((2 + evidence / 4 + notoriety / 25).clamp(2, 12));
    let base = if federal {
        local.saturating_add(FEDERAL_RAID_JAIL_BONUS_DAYS).min(16)
    } else {
        local
    };
    if lawyer_active {
        (base.div_ceil(2).max(1), true)
    } else {
        (base, false)
    }
}

fn execute_police_raid(
    conn: &Connection,
    save: &mut WorldSave,
    tick: u64,
    inv: &InvestigationSave,
) -> Result<(), AppError> {
    let Some(heat_before) = save
        .districts
        .iter()
        .position(|d| d.district_id == inv.district_id)
    else {
        return Ok(());
    };
    let district_id = inv.district_id.clone();
    let district_name = inv.district_name.clone();
    let heat = district_heat(save, &district_id);
    let wallet_account = save.character.cash_account.clone();
    let wallet = balance_or_zero(&save.ledger, &wallet_account);
    let lawyer_active = save.lawyer_until_tick > tick;
    let notoriety = save.notoriety;
    let federal = crate::run::federal_task_force_active(save);
    let org_id = save.organization.as_ref().map(|org| org.id.clone());

    let business_ids: Vec<String> = save
        .businesses
        .iter()
        .filter(|b| {
            b.district_id == district_id
                && b.status == "operating"
                && ((b.owner_type == "character" && b.owner_id == save.character.id)
                    || (b.owner_type == "org" && Some(&b.owner_id) == org_id.as_ref()))
        })
        .map(|b| b.id.clone())
        .collect();
    let guard_ids: Vec<String> = save
        .guard_officers
        .iter()
        .filter(|officer| officer.district_id == district_id)
        .map(|officer| officer.id.clone())
        .collect();
    let roll = police_raid_roll(save.seed, tick, &district_id);
    let has_business = !business_ids.is_empty();
    let has_cash = wallet >= 10_000;
    let has_guard = !guard_ids.is_empty();
    let outcome = raid_outcome_kind(roll, has_business, has_cash, has_guard);
    let leader = if federal {
        "Federal Task Force".to_owned()
    } else {
        format!("{} {}", OFFICIAL_TITLES[2], OFFICIAL_NAMES[2])
    };
    let now_ms = save.now_ms;
    let mut story = String::new();
    let mut cost_cents = 0i64;
    let mut cost_label = "No cash moved".to_owned();
    let mut title = "Police raid".to_owned();

    match outcome {
        "business_shutdown" => {
            let business_id = business_ids
                .get(usize::try_from(roll).unwrap_or(0) % business_ids.len())
                .cloned()
                .unwrap_or_default();
            if let Some(business) = save.businesses.iter_mut().find(|b| b.id == business_id) {
                let days = u64::from((2 + heat / 334).clamp(2, 4))
                    + if federal {
                        FEDERAL_SHUTDOWN_BONUS_DAYS
                    } else {
                        0
                    };
                let until = tick.saturating_add(days * TICKS_PER_DAY);
                let net = business.net_cents_per_day.max(0);
                let name = business.name.clone();
                save.business_shutdowns.insert(business.id.clone(), until);
                cost_cents = net.saturating_mul(i64::try_from(days).unwrap_or(i64::MAX));
                cost_label = format!(
                    "{} lost over {} {}",
                    format_cents(cost_cents),
                    days,
                    plural_day(days)
                );
                title = format!("Police raid: {name} shut down");
                story = format!(
                    "{leader} led the raid squad into {district_name} at {}. They found {name} running with unpaid licences and unpaid protection books, and padlocked it for {days} {}. Lost income: {}/day for {days} {} ({}). District heat fell from {} to {}.",
                    day_label(tick),
                    plural_day(days),
                    format_cents(net),
                    plural_day(days),
                    format_cents(cost_cents),
                    heat,
                    heat.saturating_sub(250)
                );
            }
            add_notoriety(save, 2);
        }
        "cash_seized" => {
            let mut share_bps = if federal {
                (1_500 + i64::from(heat) / 4).min(5_000)
            } else {
                (1_000 + i64::from(heat) / 5).min(3_000)
            };
            if lawyer_active {
                share_bps /= 2;
            }
            let mut amount = wallet.saturating_mul(share_bps) / 10_000;
            if lawyer_active {
                amount = (amount + 1) / 2;
            }
            let amount = amount.min(wallet).max(0);
            if amount > 0 {
                let tx_id = format!("police-seizure-{tick}-{district_id}");
                let memo = format!("Police cash seizure: {district_name}");
                post_transfer(
                    &mut save.ledger,
                    conn,
                    &TransferRequest {
                        tx_id: &tx_id,
                        key: &tx_id,
                        from: &wallet_account,
                        to: CITY_ACCOUNT,
                        cents: amount,
                        kind: "police_seizure",
                        memo: &memo,
                        tick,
                        created_utc_ms: now_ms,
                        actor_id: &save.character.id,
                    },
                )?;
            }
            cost_cents = amount;
            cost_label = format!("{} seized", format_cents(amount));
            title = format!("Police raid: cash seized in {district_name}");
            let lawyer_note = if lawyer_active {
                " Your lawyer retainer cut the seizure in half."
            } else {
                ""
            };
            story = format!(
                "{leader} led the raid squad into {district_name} at {} and found {} in cash counted out on the table. They seized {} to the city account.{lawyer_note} District heat fell from {} to {}.",
                day_label(tick),
                format_cents(wallet),
                format_cents(amount),
                heat,
                heat.saturating_sub(250)
            );
            add_notoriety(save, 2);
        }
        "guard_arrested" => {
            let guard_id = guard_ids
                .get(usize::try_from(roll).unwrap_or(0) % guard_ids.len())
                .cloned()
                .unwrap_or_default();
            if let Some(index) = save.guard_officers.iter().position(|o| o.id == guard_id) {
                let officer = save.guard_officers.remove(index);
                let tier = usize::from(officer.tier.clamp(1, 3) - 1);
                let tier_label = GUARD_TIER_LABELS[tier];
                let hire = GUARD_TIER_HIRE_COST_CENTS[tier];
                crate::rivals::sync_guard_posts(save);
                cost_cents = hire;
                cost_label = format!("{} officer lost", tier_label);
                title = "Police raid: guard officer arrested".to_owned();
                story = format!(
                    "{leader} led the raid squad into {district_name} at {}. They found guard officer {} ({tier_label}) carrying an unlicensed pistol and arrested him at the door. Lost: one {tier_label} officer ({} hire cost). District heat fell from {} to {}.",
                    day_label(tick),
                    officer.name,
                    format_cents(hire),
                    heat,
                    heat.saturating_sub(250)
                );
            }
            add_notoriety(save, 3);
        }
        _ => {
            let (days, softened) = raid_jail_days(heat, notoriety, lawyer_active, federal);
            let until = tick.saturating_add(days.saturating_mul(TICKS_PER_DAY));
            save.character.jail_until_tick = until;
            save.crew_running_until_tick = 0;
            save.clean_days = 0;
            save.arrests = save.arrests.saturating_add(1);
            add_notoriety(save, NOTORIETY_ARREST_GAIN);
            cost_cents = 0;
            cost_label = format!("{days} {} in jail", plural_day(days));
            title = "Police raid: you were arrested".to_owned();
            let lawyer_note = if softened {
                " Your lawyer retainer cut the charge in half."
            } else {
                ""
            };
            story = format!(
                "{leader} led the raid squad into {district_name} at {}. They found the books, the cash and you in the back room, and arrested you. Charge: {days} {} in jail, release {}.{lawyer_note} District heat fell from {} to {}.",
                day_label(tick),
                plural_day(days),
                day_label(until),
                heat,
                heat.saturating_sub(250)
            );
        }
    }

    let new_heat = heat.saturating_sub(250);
    if new_heat == 0 {
        save.district_heat.remove(&district_id);
    } else {
        save.district_heat.insert(district_id.clone(), new_heat);
    }
    let adjusted = save
        .districts
        .get(heat_before)
        .map(|d| d.district_id.clone());
    let _ = adjusted;
    record_police(
        save,
        tick,
        &district_id,
        &district_name,
        "raid",
        &title,
        &story,
        outcome,
        cost_cents,
        &cost_label,
    );
    push_activity(save, tick, "police", "shield", "police", &title, &story);
    push_notification(
        save,
        conn,
        tick,
        &format!("police-raid-{tick}-{district_id}"),
        "police",
        &title,
    )?;
    Ok(())
}

/// Once the federal task force is open, keep a federal case running on one
/// player-owned district even when its heat is low.
fn start_federal_investigation(save: &mut WorldSave, tick: u64) {
    if !crate::run::federal_task_force_active(save) || save.lay_low_until_tick > tick {
        return;
    }
    let player_owned = |save: &WorldSave, district_id: &str| {
        save.districts
            .iter()
            .any(|d| d.district_id == district_id && d.controller_type == "org")
    };
    if save
        .investigations
        .iter()
        .any(|inv| player_owned(save, &inv.district_id))
    {
        return;
    }
    let mut target: Option<(String, String, u32)> = None;
    for district in &save.districts {
        if district.controller_type != "org" {
            continue;
        }
        let heat = district_heat(save, &district.district_id);
        if target.as_ref().is_none_or(|(_, _, best)| heat > *best) {
            target = Some((district.district_id.clone(), district.name.clone(), heat));
        }
    }
    let Some((district_id, district_name, heat)) = target else {
        return;
    };
    let stage_ends = tick.saturating_add(STAGE_DAYS[0].saturating_mul(TICKS_PER_DAY));
    save.investigations.push(InvestigationSave {
        id: format!("inv-federal-{district_id}-{tick}"),
        district_id: district_id.clone(),
        district_name: district_name.clone(),
        stage: STAGE_IDS[0].to_owned(),
        stage_started_tick: tick,
        stage_ends_tick: stage_ends,
        started_tick: tick,
        heat_at_start: heat,
        official_id: OFFICIAL_IDS[0].to_owned(),
    });
    let message = format!(
        "The federal task force opened a case on {} at {}. The Patrols stage ends on {} ({}). A federal raid brings longer shutdowns, bigger seizures and more jail days. Bribe or lay low before it hits.",
        district_name,
        day_label(tick),
        day_label(stage_ends),
        format_duration(stage_ends.saturating_sub(tick) * 60)
    );
    record_police(
        save,
        tick,
        &district_id,
        &district_name,
        "investigation",
        "Federal task force opened a case",
        &message,
        "opened",
        0,
        "No cash cost",
    );
    push_activity(
        save,
        tick,
        "police",
        "shield",
        "police",
        "Federal task force opened a case",
        &message,
    );
}

/// Daily police step at the day boundary: decay district heat, run
/// investigation countdowns, execute due raids and expire shutdowns.
pub(crate) fn run_police_day(
    conn: &Connection,
    save: &mut WorldSave,
    tick: u64,
) -> Result<(), AppError> {
    let lay_low = save.lay_low_until_tick > tick;
    for district in &save.districts {
        let old = district_heat(save, &district.district_id);
        if old == 0 {
            continue;
        }
        let decay = DISTRICT_HEAT_DECAY_PER_DAY
            + if lay_low {
                DISTRICT_HEAT_LAY_LOW_DECAY_PER_DAY
            } else {
                0
            };
        let next = old.saturating_sub(decay);
        if next == 0 {
            save.district_heat.remove(&district.district_id);
        } else {
            save.district_heat
                .insert(district.district_id.clone(), next);
        }
    }

    if !lay_low {
        let mut due: Vec<InvestigationSave> = Vec::new();
        let mut notifications: Vec<(String, String)> = Vec::new();
        let total = save.investigations.len();
        let existing = std::mem::take(&mut save.investigations);
        let mut kept: Vec<InvestigationSave> = Vec::with_capacity(total);
        for mut inv in existing {
            if tick < inv.stage_ends_tick {
                kept.push(inv);
                continue;
            }
            let idx = stage_index(&inv.stage);
            if idx >= 2 {
                due.push(inv);
                continue;
            }
            let next_idx = idx + 1;
            inv.stage = STAGE_IDS[next_idx].to_owned();
            inv.stage_started_tick = tick;
            inv.stage_ends_tick = tick.saturating_add(STAGE_DAYS[next_idx] * TICKS_PER_DAY);
            inv.official_id = OFFICIAL_IDS[next_idx].to_owned();
            let (title, message) = if next_idx == 1 {
                (
                    "Warrant issued".to_owned(),
                    format!(
                        "Magistrate {} signed a warrant for {}. The Warrants stage ends on {} ({}). A raid squad comes next unless you answer it.",
                        OFFICIAL_NAMES[1],
                        inv.district_name,
                        day_label(inv.stage_ends_tick),
                        format_duration(inv.stage_ends_tick.saturating_sub(tick) * 60)
                    ),
                )
            } else {
                (
                    "Raid squad assigned".to_owned(),
                    format!(
                        "Chief {} has a raid squad assigned to {}. The Raid Squad stage ends on {} ({}). Bribe the Chief or lay low before it hits.",
                        OFFICIAL_NAMES[2],
                        inv.district_name,
                        day_label(inv.stage_ends_tick),
                        format_duration(inv.stage_ends_tick.saturating_sub(tick) * 60)
                    ),
                )
            };
            record_police(
                save,
                tick,
                &inv.district_id,
                &inv.district_name,
                "investigation",
                &title,
                &message,
                if next_idx == 1 {
                    "warrant"
                } else {
                    "raid_squad"
                },
                0,
                "No cash cost",
            );
            push_activity(save, tick, "police", "shield", "police", &title, &message);
            notifications.push((format!("police-{}-{}", inv.id, next_idx), title));
            kept.push(inv);
        }
        save.investigations = kept;
        for (id, title) in notifications {
            push_notification(save, conn, tick, &id, "police", &title)?;
        }
        for inv in due {
            execute_police_raid(conn, save, tick, &inv)?;
        }
    }

    let district_ids: Vec<(String, String)> = save
        .districts
        .iter()
        .map(|d| (d.district_id.clone(), d.name.clone()))
        .collect();
    for (id, name) in district_ids {
        let heat = district_heat(save, &id);
        if heat >= DISTRICT_HEAT_HOT_AT {
            maybe_start_investigation(save, &id, tick);
        }
        let _ = name;
    }
    start_federal_investigation(save, tick);

    save.business_shutdowns.retain(|_, until| *until > tick);
    Ok(())
}

/// Record a crime arrest in the police log and add notoriety.
pub(crate) fn note_crime_arrest(
    save: &mut WorldSave,
    district_id: &str,
    district_name: &str,
    crime_name: &str,
    jail_days: u32,
    softened: bool,
) {
    let tick = save.tick;
    save.clean_days = 0;
    add_notoriety(save, NOTORIETY_ARREST_GAIN);
    let message = format!(
        "Police arrested you after {crime_name} in {district_name}. Charge: {jail_days} {} in jail, release {}.{}",
        plural_day(u64::from(jail_days)),
        day_label(save.character.jail_until_tick),
        if softened {
            " Your lawyer retainer cut the charge in half."
        } else {
            ""
        }
    );
    record_police(
        save,
        tick,
        district_id,
        district_name,
        "arrest",
        &format!("Arrested: {crime_name}"),
        &message,
        "player_arrested",
        0,
        &format!("{jail_days} {} in jail", plural_day(u64::from(jail_days))),
    );
}

/// True when the player is laying low now.
pub(crate) fn is_laying_low(save: &WorldSave, tick: u64) -> bool {
    save.lay_low_until_tick > tick
}

/// True when the lawyer retainer softens charges now.
pub(crate) fn lawyer_active(save: &WorldSave, tick: u64) -> bool {
    save.lawyer_until_tick > tick
}

/// Police add district heat and notoriety when the player declares war.
pub(crate) fn on_war_declared(save: &mut WorldSave, tick: u64) {
    add_notoriety(save, NOTORIETY_WAR_DECLARE_GAIN);
    let home = save.character.district_id.clone();
    add_district_heat(save, &home, DISTRICT_HEAT_WAR_DECLARE, tick);
}

/// Police add district heat and notoriety when the player attacks a district.
pub(crate) fn on_player_attack(save: &mut WorldSave, district_id: &str, tick: u64) {
    add_notoriety(save, NOTORIETY_WAR_ATTACK_GAIN);
    add_district_heat(save, district_id, DISTRICT_HEAT_WAR_ATTACK, tick);
}

/// Police add extra heat and notoriety when a player takes a district.
pub(crate) fn on_district_taken(save: &mut WorldSave, district_id: &str, tick: u64) {
    add_notoriety(save, NOTORIETY_WAR_TAKEN_GAIN);
    add_district_heat(save, district_id, DISTRICT_HEAT_WAR_TAKEN, tick);
}

/// Police add heat and notoriety when a rival takes a player district.
pub(crate) fn on_district_lost(save: &mut WorldSave, district_id: &str, tick: u64) {
    add_notoriety(save, NOTORIETY_DISTRICT_LOST_GAIN);
    add_district_heat(save, district_id, DISTRICT_HEAT_WAR_TAKEN, tick);
}

/// Police add heat when a rival raids a district; guards add shootout heat.
pub(crate) fn on_rival_raid(save: &mut WorldSave, district_id: &str, guards: u32, tick: u64) {
    add_district_heat(save, district_id, DISTRICT_HEAT_RIVAL_RAID, tick);
    if guards > 0 {
        add_district_heat(save, district_id, DISTRICT_HEAT_GUARD_SHOOTOUT, tick);
    }
}

// ---------------------------------------------------------------------------
// Action entry points
// ---------------------------------------------------------------------------

fn finish_action(
    mut loaded: crate::world::LoadedWorld,
    data_dir: &Path,
    notice: &mut PoliceNotice,
) -> Result<PoliceActionResult, AppError> {
    notice.state_hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    let dashboard = build_dashboard(&loaded);
    Ok(PoliceActionResult {
        notice: notice.clone(),
        dashboard: Box::new(dashboard),
    })
}

fn base_notice(
    action: &str,
    title: &str,
    message: String,
    district_id: Option<String>,
    cost_cents: i64,
    cooldown_days_left: u32,
) -> PoliceNotice {
    PoliceNotice {
        action: action.to_owned(),
        title: title.to_owned(),
        message,
        district_id,
        cost_cents,
        cost_display: if cost_cents > 0 {
            format_cents(cost_cents)
        } else {
            "$0.00".to_owned()
        },
        cooldown_days_left,
        state_hash: String::new(),
    }
}

fn transfer_wallet_to_sink(
    conn: &Connection,
    save: &mut WorldSave,
    tick: u64,
    tx_id: &str,
    cents: i64,
    kind: &str,
    memo: &str,
) -> Result<(), AppError> {
    let wallet = save.character.cash_account.clone();
    crate::ledger_ops::ensure_sink(&mut save.ledger, conn)?;
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id,
            key: tx_id,
            from: &wallet,
            to: SINK_ACCOUNT,
            cents,
            kind,
            memo,
            tick,
            created_utc_ms: save.now_ms,
            actor_id: &save.character.id,
        },
    )?;
    Ok(())
}

/// Bribe the official named on a district investigation.
pub fn bribe_official(
    data_dir: &Path,
    request: &PoliceDistrictRequest,
) -> Result<PoliceActionResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let district_id = request.district_id.trim().to_owned();
    let mut notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        bribe_inner(conn, &mut loaded_ref.save, &district_id)?
    };
    finish_action(loaded, data_dir, &mut notice)
}

pub(crate) fn bribe_inner(
    conn: &Connection,
    save: &mut WorldSave,
    district_id: &str,
) -> Result<PoliceNotice, AppError> {
    let tick = save.tick;
    let Some(index) = save
        .investigations
        .iter()
        .position(|inv| inv.district_id == district_id)
    else {
        return Err(WorldError::Plain(format!("No active investigation in {district_id}.")).into());
    };
    let inv = save.investigations[index].clone();
    let stage = stage_index(&inv.stage);
    let cooldown = days_left(save.last_bribe_tick, tick, BRIBE_COOLDOWN_DAYS);
    if cooldown > 0 {
        return Err(WorldError::Plain(format!(
            "You bribed an official recently. Wait {cooldown} {} before another bribe.",
            plural_day(u64::from(cooldown))
        ))
        .into());
    }
    let rank = CriminalRank::from_xp(save.character.xp);
    let min_rank = BRIBE_STAGE_MIN_RANK_INDEX[stage];
    if rank.index() < min_rank {
        return Err(WorldError::Plain(format!(
            "{} {} only takes calls from {} rank or higher. Your rank is {}.",
            OFFICIAL_TITLES[stage],
            OFFICIAL_NAMES[stage],
            rank_display(rank_from_index(min_rank)),
            rank_display(rank)
        ))
        .into());
    }
    let heat_before = district_heat(save, district_id);
    let cost = bribe_cost(save, stage, heat_before);
    let wallet = balance_or_zero(&save.ledger, &save.character.cash_account);
    if wallet < cost {
        return Err(WorldError::Plain(format!(
            "Bribing {} {} costs {}. You have {}.",
            OFFICIAL_TITLES[stage],
            OFFICIAL_NAMES[stage],
            format_cents(cost),
            format_cents(wallet)
        ))
        .into());
    }
    let tx_id = format!("police-bribe-{tick}-{district_id}");
    let memo = format!(
        "Bribe: {} {}",
        OFFICIAL_TITLES[stage], OFFICIAL_NAMES[stage]
    );
    transfer_wallet_to_sink(conn, save, tick, &tx_id, cost, "police_bribe", &memo)?;
    save.investigations.remove(index);
    let heat_after = heat_before.saturating_sub(250);
    if heat_after == 0 {
        save.district_heat.remove(district_id);
    } else {
        save.district_heat
            .insert(district_id.to_owned(), heat_after);
    }
    save.last_bribe_tick = Some(tick);
    let message = format!(
        "Paid {} to {} {}. The investigation in {} is closed and heat fell from {} to {} ({}). You can bribe again in {} days.",
        format_cents(cost),
        OFFICIAL_TITLES[stage],
        OFFICIAL_NAMES[stage],
        inv.district_name,
        heat_before,
        heat_after,
        heat_label(heat_after),
        BRIBE_COOLDOWN_DAYS
    );
    record_police(
        save,
        tick,
        district_id,
        &inv.district_name,
        "bribe",
        "Bribe accepted",
        &message,
        "bribe",
        cost,
        &format!("{} paid", format_cents(cost)),
    );
    push_activity(
        save,
        tick,
        "police",
        "shield",
        "gold",
        "Bribe accepted",
        &message,
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("police-bribe-{tick}-{district_id}"),
        "police",
        "Bribe accepted",
    )?;
    Ok(base_notice(
        "bribe",
        "Bribe accepted",
        message,
        Some(district_id.to_owned()),
        cost,
        u32::try_from(BRIBE_COOLDOWN_DAYS).unwrap_or(5),
    ))
}

/// Start laying low: blocks crimes and raids, cuts district heat and pauses
/// investigation countdowns.
pub fn lay_low(
    data_dir: &Path,
    _request: &PoliceEmptyRequest,
) -> Result<PoliceActionResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let mut notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        lay_low_inner(conn, &mut loaded_ref.save)?
    };
    finish_action(loaded, data_dir, &mut notice)
}

pub(crate) fn lay_low_inner(
    conn: &Connection,
    save: &mut WorldSave,
) -> Result<PoliceNotice, AppError> {
    let tick = save.tick;
    if save.character.jail_until_tick > tick {
        return Err(WorldError::Plain(
            "You are in jail. Use the jail actions until you are released.".to_owned(),
        )
        .into());
    }
    if save.lay_low_until_tick > tick {
        return Err(WorldError::Plain(format!(
            "You are already laying low for {} more {}.",
            remaining_days(save.lay_low_until_tick, tick),
            plural_day(u64::from(remaining_days(save.lay_low_until_tick, tick)))
        ))
        .into());
    }
    let cooldown = days_left(save.last_lay_low_tick, tick, LAY_LOW_COOLDOWN_DAYS);
    if cooldown > 0 {
        return Err(WorldError::Plain(format!(
            "You laid low recently. You can lay low again in {cooldown} {}.",
            plural_day(u64::from(cooldown))
        ))
        .into());
    }
    let until = tick.saturating_add(LAY_LOW_DAYS * TICKS_PER_DAY);
    save.lay_low_until_tick = until;
    save.last_lay_low_tick = Some(tick);
    // Cut heat in every district now and pause active investigations.
    let ids: Vec<String> = save
        .districts
        .iter()
        .map(|d| d.district_id.clone())
        .collect();
    let mut total_cut = 0u32;
    for id in ids {
        let before = district_heat(save, &id);
        if before == 0 {
            continue;
        }
        let after = before.saturating_sub(LAY_LOW_HEAT_CUT);
        total_cut = total_cut.saturating_add(before - after);
        if after == 0 {
            save.district_heat.remove(&id);
        } else {
            save.district_heat.insert(id, after);
        }
    }
    for inv in &mut save.investigations {
        inv.stage_ends_tick = inv
            .stage_ends_tick
            .saturating_add(LAY_LOW_DAYS * TICKS_PER_DAY);
    }
    let home = save.character.district_id.clone();
    let home_name = save
        .districts
        .iter()
        .find(|d| d.district_id == home)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| home.clone());
    let message = format!(
        "You are laying low until {} ({} days). Crimes and attacks are blocked and rival raids skip you. District heat fell by {} in total ({}) and investigations are paused. Extra cooling: {} per day while this lasts. You can lay low again in {} days.",
        day_label(until),
        LAY_LOW_DAYS,
        total_cut,
        LAY_LOW_HEAT_CUT,
        DISTRICT_HEAT_LAY_LOW_DECAY_PER_DAY,
        LAY_LOW_COOLDOWN_DAYS
    );
    record_police(
        save,
        tick,
        &home,
        &home_name,
        "lay_low",
        "Laying low",
        &message,
        "lay_low",
        0,
        &format!("{LAY_LOW_DAYS} days of lost action"),
    );
    push_activity(
        save,
        tick,
        "police",
        "shield",
        "police",
        "Laying low",
        &message,
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("police-lay-low-{tick}"),
        "police",
        "Laying low",
    )?;
    Ok(base_notice(
        "lay_low",
        "Laying low",
        message,
        None,
        0,
        u32::try_from(LAY_LOW_COOLDOWN_DAYS).unwrap_or(5),
    ))
}

/// Pay a lawyer retainer up front to soften the next charge.
pub fn hire_lawyer(
    data_dir: &Path,
    _request: &PoliceEmptyRequest,
) -> Result<PoliceActionResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let mut notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        hire_lawyer_inner(conn, &mut loaded_ref.save)?
    };
    finish_action(loaded, data_dir, &mut notice)
}

pub(crate) fn hire_lawyer_inner(
    conn: &Connection,
    save: &mut WorldSave,
) -> Result<PoliceNotice, AppError> {
    let tick = save.tick;
    if save.character.jail_until_tick > tick {
        return Err(WorldError::Plain(
            "You are in jail. Use the jail lawyer action instead.".to_owned(),
        )
        .into());
    }
    if save.lawyer_until_tick > tick {
        return Err(WorldError::Plain(format!(
            "Your lawyer retainer is active for {} more {}.",
            remaining_days(save.lawyer_until_tick, tick),
            plural_day(u64::from(remaining_days(save.lawyer_until_tick, tick)))
        ))
        .into());
    }
    let cooldown = days_left(save.last_lawyer_tick, tick, LAWYER_COOLDOWN_DAYS);
    if cooldown > 0 {
        return Err(WorldError::Plain(format!(
            "You paid a retainer recently. You can hire again in {cooldown} {}.",
            plural_day(u64::from(cooldown))
        ))
        .into());
    }
    let cost = lawyer_retainer_cost(save);
    let wallet = balance_or_zero(&save.ledger, &save.character.cash_account);
    if wallet < cost {
        return Err(WorldError::Plain(format!(
            "A lawyer retainer costs {}. You have {}.",
            format_cents(cost),
            format_cents(wallet)
        ))
        .into());
    }
    let tx_id = format!("police-lawyer-{tick}");
    transfer_wallet_to_sink(
        conn,
        save,
        tick,
        &tx_id,
        cost,
        "lawyer_retainer",
        "Lawyer retainer",
    )?;
    let until = tick.saturating_add(LAWYER_RETAINER_DAYS * TICKS_PER_DAY);
    save.lawyer_until_tick = until;
    save.last_lawyer_tick = Some(tick);
    let home = save.character.district_id.clone();
    let home_name = save
        .districts
        .iter()
        .find(|d| d.district_id == home)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| home.clone());
    let message = format!(
        "Paid {} to retain a lawyer until {} ({} days). The next arrest or raid charge is softened: half the jail days and half the cash seized. You can retain again in {} days.",
        format_cents(cost),
        day_label(until),
        LAWYER_RETAINER_DAYS,
        LAWYER_COOLDOWN_DAYS
    );
    record_police(
        save,
        tick,
        &home,
        &home_name,
        "lawyer",
        "Lawyer retained",
        &message,
        "lawyer",
        cost,
        &format!("{} paid", format_cents(cost)),
    );
    push_activity(
        save,
        tick,
        "police",
        "shield",
        "gold",
        "Lawyer retained",
        &message,
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("police-lawyer-{tick}"),
        "police",
        "Lawyer retained",
    )?;
    Ok(base_notice(
        "lawyer",
        "Lawyer retained",
        message,
        None,
        cost,
        u32::try_from(LAWYER_COOLDOWN_DAYS).unwrap_or(5),
    ))
}

/// Hire a lawyer while in jail to work the case down by one day.
pub fn jail_lawyer(
    data_dir: &Path,
    _request: &PoliceEmptyRequest,
) -> Result<PoliceActionResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let mut notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        jail_lawyer_inner(conn, &mut loaded_ref.save)?
    };
    finish_action(loaded, data_dir, &mut notice)
}

pub(crate) fn jail_lawyer_inner(
    conn: &Connection,
    save: &mut WorldSave,
) -> Result<PoliceNotice, AppError> {
    let tick = save.tick;
    if save.character.jail_until_tick <= tick {
        return Err(WorldError::Plain("You are not in jail.".to_owned()).into());
    }
    let cooldown = days_left(save.last_case_lawyer_tick, tick, JAIL_LAWYER_COOLDOWN_DAYS);
    if cooldown > 0 {
        return Err(WorldError::Plain(format!(
            "Your lawyer already filed today. Wait {cooldown} {}.",
            plural_day(u64::from(cooldown))
        ))
        .into());
    }
    let days = remaining_days(save.character.jail_until_tick, tick);
    let cost = jail_lawyer_cost(save, days);
    let wallet = balance_or_zero(&save.ledger, &save.character.cash_account);
    if wallet < cost {
        return Err(WorldError::Plain(format!(
            "A jail lawyer motion costs {}. You have {}.",
            format_cents(cost),
            format_cents(wallet)
        ))
        .into());
    }
    let tx_id = format!("police-case-work-{tick}");
    transfer_wallet_to_sink(
        conn,
        save,
        tick,
        &tx_id,
        cost,
        "jail_case_work",
        "Jail lawyer motion",
    )?;
    let old_until = save.character.jail_until_tick;
    let new_until = old_until.saturating_sub(TICKS_PER_DAY);
    let released = new_until <= tick;
    save.character.jail_until_tick = if released { 0 } else { new_until };
    save.last_case_lawyer_tick = Some(tick);
    let home = save.character.district_id.clone();
    let home_name = save
        .districts
        .iter()
        .find(|d| d.district_id == home)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| home.clone());
    let message = if released {
        format!(
            "Paid {} to your lawyer. The motion cleared the last day and you are released now.",
            format_cents(cost)
        )
    } else {
        format!(
            "Paid {} to your lawyer. The motion cut one day from the case: release moves from {} to {}, {} {} left.",
            format_cents(cost),
            day_label(old_until),
            day_label(new_until),
            remaining_days(new_until, tick),
            plural_day(u64::from(remaining_days(new_until, tick)))
        )
    };
    record_police(
        save,
        tick,
        &home,
        &home_name,
        "case_work",
        if released {
            "Released through lawyer"
        } else {
            "Case worked down"
        },
        &message,
        if released { "release" } else { "case_work" },
        cost,
        &format!("{} paid", format_cents(cost)),
    );
    push_activity(
        save,
        tick,
        "police",
        "shield",
        "gold",
        "Case worked down",
        &message,
    );
    Ok(base_notice(
        "jail_lawyer",
        if released {
            "Released through lawyer"
        } else {
            "Case worked down"
        },
        message,
        None,
        cost,
        u32::try_from(JAIL_LAWYER_COOLDOWN_DAYS).unwrap_or(1),
    ))
}

/// Pay a fixer for early release.
pub fn pay_fixer(
    data_dir: &Path,
    _request: &PoliceEmptyRequest,
) -> Result<PoliceActionResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let mut notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        pay_fixer_inner(conn, &mut loaded_ref.save)?
    };
    finish_action(loaded, data_dir, &mut notice)
}

pub(crate) fn pay_fixer_inner(
    conn: &Connection,
    save: &mut WorldSave,
) -> Result<PoliceNotice, AppError> {
    let tick = save.tick;
    if save.character.jail_until_tick <= tick {
        return Err(WorldError::Plain("You are not in jail.".to_owned()).into());
    }
    let cooldown = days_left(save.last_fixer_tick, tick, JAIL_FIXER_COOLDOWN_DAYS);
    if cooldown > 0 {
        return Err(WorldError::Plain(format!(
            "You already paid a fixer recently. Wait {cooldown} {}.",
            plural_day(u64::from(cooldown))
        ))
        .into());
    }
    let days = remaining_days(save.character.jail_until_tick, tick);
    let cost = fixer_cost(save, days);
    let wallet = balance_or_zero(&save.ledger, &save.character.cash_account);
    if wallet < cost {
        return Err(WorldError::Plain(format!(
            "A fixer costs {}. You have {}.",
            format_cents(cost),
            format_cents(wallet)
        ))
        .into());
    }
    let tx_id = format!("police-fixer-{tick}");
    transfer_wallet_to_sink(
        conn,
        save,
        tick,
        &tx_id,
        cost,
        "jail_fixer",
        "Fixer early release",
    )?;
    let old_until = save.character.jail_until_tick;
    save.character.jail_until_tick = 0;
    save.last_fixer_tick = Some(tick);
    let home = save.character.district_id.clone();
    let home_name = save
        .districts
        .iter()
        .find(|d| d.district_id == home)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| home.clone());
    let message = format!(
        "Paid {} to a fixer. The gates opened early at {}: you are free instead of {} ({} {} saved). You can use a fixer again in {} days.",
        format_cents(cost),
        day_label(tick),
        day_label(old_until),
        days,
        plural_day(u64::from(days)),
        JAIL_FIXER_COOLDOWN_DAYS
    );
    record_police(
        save,
        tick,
        &home,
        &home_name,
        "fixer",
        "Fixer paid, released early",
        &message,
        "release",
        cost,
        &format!("{} paid", format_cents(cost)),
    );
    push_activity(
        save,
        tick,
        "police",
        "shield",
        "gold",
        "Released early",
        &message,
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("police-fixer-{tick}"),
        "police",
        "Released early",
    )?;
    Ok(base_notice(
        "pay_fixer",
        "Fixer paid, released early",
        message,
        None,
        cost,
        u32::try_from(JAIL_FIXER_COOLDOWN_DAYS).unwrap_or(3),
    ))
}

/// Order the crew to keep businesses running at half income while jailed.
pub fn order_crew(
    data_dir: &Path,
    _request: &PoliceEmptyRequest,
) -> Result<PoliceActionResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let mut notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        order_crew_inner(conn, &mut loaded_ref.save)?
    };
    finish_action(loaded, data_dir, &mut notice)
}

pub(crate) fn order_crew_inner(
    conn: &Connection,
    save: &mut WorldSave,
) -> Result<PoliceNotice, AppError> {
    let tick = save.tick;
    if save.character.jail_until_tick <= tick {
        return Err(WorldError::Plain("You are not in jail.".to_owned()).into());
    }
    if save.crew_running_until_tick > tick {
        return Err(WorldError::Plain(
            "Your crew is already keeping businesses running.".to_owned(),
        )
        .into());
    }
    let wallet = balance_or_zero(&save.ledger, &save.character.cash_account);
    if wallet < JAIL_CREW_COST_CENTS {
        return Err(WorldError::Plain(format!(
            "Ordering the crew costs {}. You have {}.",
            format_cents(JAIL_CREW_COST_CENTS),
            format_cents(wallet)
        ))
        .into());
    }
    let tx_id = format!("police-jail-crew-{tick}");
    transfer_wallet_to_sink(
        conn,
        save,
        tick,
        &tx_id,
        JAIL_CREW_COST_CENTS,
        "jail_crew",
        "Crew keeps businesses running",
    )?;
    let until = save.character.jail_until_tick;
    save.crew_running_until_tick = until;
    let home = save.character.district_id.clone();
    let home_name = save
        .districts
        .iter()
        .find(|d| d.district_id == home)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| home.clone());
    let message = format!(
        "Paid {} to your crew. They keep your businesses running at 50% income while you are jailed, until release on {}.",
        format_cents(JAIL_CREW_COST_CENTS),
        day_label(until)
    );
    record_police(
        save,
        tick,
        &home,
        &home_name,
        "crew_order",
        "Crew ordered",
        &message,
        "crew_order",
        JAIL_CREW_COST_CENTS,
        &format!("{} paid", format_cents(JAIL_CREW_COST_CENTS)),
    );
    push_activity(
        save,
        tick,
        "police",
        "shield",
        "gold",
        "Crew ordered",
        &message,
    );
    Ok(base_notice(
        "order_crew",
        "Crew ordered",
        message,
        None,
        JAIL_CREW_COST_CENTS,
        0,
    ))
}

/// Serve one full day in jail by advancing the world one day.
pub fn serve_jail_day(
    data_dir: &Path,
    _request: &PoliceEmptyRequest,
) -> Result<PoliceActionResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let tick = loaded.save.tick;
    if loaded.save.character.jail_until_tick <= tick {
        return Err(WorldError::Plain("You are not in jail.".to_owned()).into());
    }
    let target_tick = tick.saturating_add(TICKS_PER_DAY);
    while loaded.save.tick < target_tick {
        let before = loaded.save.tick;
        let next = (loaded.save.tick + 400).min(target_tick);
        crate::tick::advance_world(
            &loaded.store,
            &mut loaded.save,
            next.saturating_mul(TICK_MS),
        )?;
        if loaded.save.tick == before {
            break; // the run ended; time is frozen
        }
    }
    let now = loaded.save.tick;
    let released =
        loaded.save.character.jail_until_tick == 0 || loaded.save.character.jail_until_tick <= now;
    let home = loaded.save.character.district_id.clone();
    let home_name = loaded
        .save
        .districts
        .iter()
        .find(|d| d.district_id == home)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| home.clone());
    let message = if released {
        format!(
            "You served the last day in jail and were released on {}. You can work and attack again.",
            day_label(now)
        )
    } else {
        format!(
            "You served one day in jail. Release day: {}, {} {} left ({}).",
            day_label(loaded.save.character.jail_until_tick),
            remaining_days(loaded.save.character.jail_until_tick, now),
            plural_day(u64::from(remaining_days(
                loaded.save.character.jail_until_tick,
                now
            ))),
            format_duration(loaded.save.character.jail_until_tick.saturating_sub(now) * 60)
        )
    };
    record_police(
        &mut loaded.save,
        now,
        &home,
        &home_name,
        if released { "release" } else { "serve" },
        if released {
            "Released from jail"
        } else {
            "Served a day in jail"
        },
        &message,
        if released { "release" } else { "serve" },
        0,
        "One day of time",
    );
    let mut notice = base_notice(
        "serve_time",
        if released {
            "Released from jail"
        } else {
            "Served a day in jail"
        },
        message,
        None,
        0,
        0,
    );
    finish_action(loaded, data_dir, &mut notice)
}
