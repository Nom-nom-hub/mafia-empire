//! Crew: helper roster and character skills.
//!
//! Hiring a helper and training a skill or a helper cost money through the
//! ledger. A helper's skill rank trains over time (the tick pipeline adds one
//! rank every `HELPER_TRAIN_TICKS_PER_RANK` ticks) or at once with pay. A
//! helper can be assigned to a job that needs crew; assigned helpers count
//! toward `min_crew` and add a crew bonus to the job's success chance.

use std::path::Path;

use me_content::kinds::{ContentPack, SkillDef, SkillTree};
use me_content::seed_pack;
use me_core::ranks::CriminalRank;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::ledger_ops::{
    SINK_ACCOUNT, TransferRequest, balance_or_zero, ensure_sink, persist_world, post_transfer,
    push_activity, push_notification,
};
use crate::proof::AppError;
use crate::wording::{cost_requirement, cost_shortfall, rank_requirement};
use crate::world::{
    DashboardView, HelperSave, LoadInfo, LoadedWorld, WorldError, WorldSave, build_dashboard,
    format_cents, format_duration, load_and_advance, rank_display,
};

/// Highest skill rank a helper can reach (same cap as character skills).
pub const MAX_HELPER_SKILL_RANK: u8 = 5;
/// Ticks a helper needs on the job for one skill rank (6 hours).
pub const HELPER_TRAIN_TICKS_PER_RANK: u32 = 360;
/// Success-chance bonus per helper skill rank, in basis points.
pub const HELPER_SKILL_BONUS_BPS_PER_RANK: i32 = 150;
/// Highest crew bonus a job can get from helpers, in basis points.
pub const MAX_CREW_BONUS_BPS: i32 = 4_500;
/// Success-chance bonus per character skill rank, copied from `me-core::crime`
/// (`skill_rank * 250` in the chance formula).
pub const SKILL_BONUS_BPS_PER_RANK: i32 = 250;
/// Cost of the next skill rank, in cents, per rank number.
pub const SKILL_RANK_COST_CENTS: i64 = 25_000;
/// Cost of the next helper skill rank, in cents, per rank number.
pub const HELPER_RANK_COST_CENTS: i64 = 25_000;

/// One helper type that can be hired.
#[derive(Debug, Clone, Copy)]
pub struct HelperDef {
    pub id: &'static str,
    pub role: &'static str,
    pub skill_id: &'static str,
    pub hire_cost_cents: i64,
    pub wage_cents_per_day: i64,
    pub description: &'static str,
}

/// Helper types in the roster market.
pub const HELPER_DEFS: [HelperDef; 2] = [
    HelperDef {
        id: "muscle",
        role: "Muscle",
        skill_id: "intimidation",
        hire_cost_cents: 150_000,
        wage_cents_per_day: 6_000,
        description: "A heavy pair of hands. Good at making a dock crew listen.",
    },
    HelperDef {
        id: "lookout",
        role: "Lookout",
        skill_id: "lockpicking",
        hire_cost_cents: 120_000,
        wage_cents_per_day: 4_500,
        description: "Watches the door, counts the windows and knows the alleys.",
    },
];

/// Names given to hired helpers, in order of hire number.
const HELPER_NAMES: [&str; 10] = [
    "Nico Falco",
    "Rosa Bianchi",
    "Dario Vela",
    "Mara Quinn",
    "Enzo Rook",
    "Tessa Vane",
    "Bruno Sal",
    "Lena Marsh",
    "Otto Crane",
    "Vera Stone",
];

// ---------------------------------------------------------------------------
// DTOs
// ---------------------------------------------------------------------------

/// What the Crew screen needs in one call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[allow(clippy::large_enum_variant)]
pub enum CrewScreen {
    /// No world exists yet; the front end shows the creation screen.
    NeedsWorld,
    /// Live world data, skills and the helper roster.
    Ready {
        dashboard: Box<DashboardView>,
        load: LoadInfo,
        crew: CrewView,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrewView {
    pub skills: Vec<SkillCardView>,
    pub helpers: Vec<HelperView>,
    pub recruit: Vec<HelperDefView>,
    pub assignments: Vec<AssignmentOptionView>,
    pub summary: String,
    pub helper_count: u32,
    pub assigned_count: u32,
    pub wallet_display: String,
    pub daily_wages_cents: i64,
    pub daily_wages_display: String,
    pub train_note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillCardView {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tree_label: String,
    pub rank: u8,
    pub max_rank: u8,
    pub rank_pips: Vec<bool>,
    pub bonus_per_rank_display: String,
    pub bonus_now_display: String,
    pub unlock_rank_label: String,
    pub used_by: Vec<String>,
    pub next_rank: Option<u8>,
    pub train_cost_display: Option<String>,
    pub can_train: bool,
    pub train_label: String,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperDefView {
    pub id: String,
    pub role: String,
    pub description: String,
    pub skill_name: String,
    pub hire_cost_display: String,
    pub wage_display: String,
    pub can_hire: bool,
    pub hire_label: String,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperView {
    pub id: String,
    pub name: String,
    pub role: String,
    pub skill_id: String,
    pub skill_name: String,
    pub skill_rank: u8,
    pub max_rank: u8,
    pub rank_pips: Vec<bool>,
    pub bonus_display: String,
    pub wage_cents_per_day: i64,
    pub wage_display: String,
    pub training_ticks: u32,
    pub training_needed: u32,
    pub training_progress_bps: i32,
    pub training_display: String,
    pub assigned_crime: Option<String>,
    pub assigned_label: Option<String>,
    pub next_rank: Option<u8>,
    pub train_cost_display: Option<String>,
    pub can_train: bool,
    pub train_label: String,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssignmentOptionView {
    pub crime_id: String,
    pub name: String,
    pub helpers_needed: u32,
    pub helper_slots: u32,
    pub assigned_count: u32,
    pub assigned_names: Vec<String>,
    pub open_slots: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HireHelperRequest {
    pub helper_def_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainSkillRequest {
    pub skill_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainHelperRequest {
    pub helper_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DismissHelperRequest {
    pub helper_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssignHelperRequest {
    pub helper_id: String,
    /// Job the helper works on; `None` takes the helper off the job.
    pub crime_id: Option<String>,
}

/// Plain result of one crew action, with the ledger posting when money moved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrewNotice {
    /// `hire`, `skill`, `train`, `assign` or `dismiss`.
    pub action: String,
    pub title: String,
    pub message: String,
    pub amount_display: Option<String>,
    pub ledger_tx_id: Option<String>,
    pub ledger_memo: Option<String>,
    pub state_hash: String,
}

/// One crew action result: the notice and the fresh screen state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrewActionResult {
    pub notice: CrewNotice,
    pub screen: CrewScreen,
}

// ---------------------------------------------------------------------------
// Shared rules
// ---------------------------------------------------------------------------

/// Cost of character skill rank `next_rank`, in cents.
pub fn skill_training_cost_cents(next_rank: u8) -> i64 {
    SKILL_RANK_COST_CENTS * i64::from(next_rank)
}

/// Cost of helper skill rank `next_rank`, in cents.
pub fn helper_training_cost_cents(next_rank: u8) -> i64 {
    HELPER_RANK_COST_CENTS * i64::from(next_rank)
}

/// Skill rank the character holds (0 when untrained).
pub(crate) fn skill_rank_for(save: &WorldSave, skill_id: &str) -> u8 {
    save.skills.get(skill_id).copied().unwrap_or(0)
}

/// Helpers assigned to `crime_id` and their crew bonus in basis points.
pub(crate) fn crew_for(save: &WorldSave, crime_id: &str) -> (u32, i32) {
    let mut count = 0u32;
    let mut bonus = 0i32;
    for helper in &save.helpers {
        if helper.assigned_crime.as_deref() == Some(crime_id) {
            count = count.saturating_add(1);
            bonus = bonus.saturating_add(
                i32::from(helper.skill_rank).saturating_mul(HELPER_SKILL_BONUS_BPS_PER_RANK),
            );
        }
    }
    (count, bonus.min(MAX_CREW_BONUS_BPS))
}

/// Daily wage for a helper type, in cents (0 when the type is unknown).
pub(crate) fn helper_daily_wage(def_id: &str) -> i64 {
    HELPER_DEFS
        .iter()
        .find(|def| def.id == def_id)
        .map(|def| def.wage_cents_per_day)
        .unwrap_or(0)
}

/// Tick hook at the day boundary: pay each helper one daily wage from the
/// wallet through the ledger. A helper whose wage cannot be paid in full
/// leaves the crew. Returns (wages paid in cents, helpers that left).
pub(crate) fn pay_helper_wages(
    conn: &Connection,
    save: &mut WorldSave,
    tick: u64,
) -> Result<(i64, u32), AppError> {
    let wallet = save.character.cash_account.clone();
    let actor = save.character.id.clone();
    let now_ms = tick.saturating_mul(me_core::time::TICK_MS);
    let helpers: Vec<(String, String, String, String, i64)> = save
        .helpers
        .iter()
        .map(|helper| {
            (
                helper.id.clone(),
                helper.def_id.clone(),
                helper.name.clone(),
                helper.role.clone(),
                helper_daily_wage(&helper.def_id),
            )
        })
        .collect();
    let mut paid_total = 0i64;
    let mut departed: Vec<(String, String, String, i64)> = Vec::new();
    for (id, _def_id, name, role, wage) in helpers {
        if wage <= 0 {
            continue;
        }
        let balance = balance_or_zero(&save.ledger, &wallet);
        let pay = balance.min(wage);
        if pay > 0 {
            ensure_sink(&mut save.ledger, conn)?;
            let tx_id = format!("tick-{tick}-wage-{id}");
            let memo = format!("Helper wage: {name}");
            post_transfer(
                &mut save.ledger,
                conn,
                &TransferRequest {
                    tx_id: &tx_id,
                    key: &tx_id,
                    from: &wallet,
                    to: SINK_ACCOUNT,
                    cents: pay,
                    kind: "helper_wage",
                    memo: &memo,
                    tick,
                    created_utc_ms: now_ms,
                    actor_id: &actor,
                },
            )?;
            paid_total += pay;
        }
        if pay < wage {
            departed.push((id, name, role, wage));
        }
    }
    for (id, name, role, wage) in &departed {
        save.helpers.retain(|helper| &helper.id != id);
        if let Some(org) = save.organization.as_mut()
            && let Some(position) = org
                .members
                .iter()
                .position(|member| !member.leader && &member.name == name)
        {
            org.members.remove(position);
        }
        push_activity(
            save,
            tick,
            "crew",
            "users",
            "crimson",
            "Helper left the crew",
            &format!(
                "{name} ({role}) left because the {}/day wage could not be paid.",
                format_cents(*wage)
            ),
        );
    }
    if paid_total > 0 {
        let count = save.helpers.len();
        push_activity(
            save,
            tick,
            "crew",
            "users",
            "gold",
            "Helper wages paid",
            &format!(
                "{} paid for {} {} at the day boundary.",
                format_cents(paid_total),
                count,
                if count == 1 { "helper" } else { "helpers" }
            ),
        );
    }
    Ok((paid_total, u32::try_from(departed.len()).unwrap_or(0)))
}

/// Tick hook: helpers learn on the job. One skill rank per training period.
pub(crate) fn advance_helper_training(save: &mut WorldSave, tick: u64) -> u32 {
    let pack = seed_pack();
    let mut trained: Vec<(String, String, String, u8)> = Vec::new();
    for helper in &mut save.helpers {
        if helper.skill_rank >= MAX_HELPER_SKILL_RANK {
            helper.training_ticks = 0;
            continue;
        }
        helper.training_ticks = helper.training_ticks.saturating_add(1);
        if helper.training_ticks >= HELPER_TRAIN_TICKS_PER_RANK {
            helper.training_ticks = 0;
            helper.skill_rank += 1;
            let skill_name = pack
                .skills
                .iter()
                .find(|skill| skill.id == helper.skill_id)
                .map(|skill| skill.name.clone())
                .unwrap_or_else(|| helper.skill_id.clone());
            trained.push((
                helper.name.clone(),
                helper.role.clone(),
                skill_name,
                helper.skill_rank,
            ));
        }
    }
    for (name, role, skill_name, rank) in &trained {
        push_activity(
            save,
            tick,
            "crew",
            "users",
            "gold",
            &format!("{name} trained on the job"),
            &format!("{role} reached {skill_name} rank {rank}."),
        );
    }
    u32::try_from(trained.len()).unwrap_or(0)
}

fn tree_label(tree: SkillTree) -> &'static str {
    match tree {
        SkillTree::Muscle => "Muscle",
        SkillTree::Shadow => "Shadow",
        SkillTree::Money => "Money",
        SkillTree::Power => "Power",
    }
}

fn skill_name(pack: &ContentPack, skill_id: &str) -> String {
    pack.skills
        .iter()
        .find(|skill| skill.id == skill_id)
        .map(|skill| skill.name.clone())
        .unwrap_or_else(|| skill_id.to_owned())
}

fn pips(rank: u8, max_rank: u8) -> Vec<bool> {
    (1..=max_rank).map(|step| step <= rank).collect()
}

fn percent_from_bps(bps: i32) -> String {
    let whole = bps / 100;
    let tenths = (bps % 100) / 10;
    if tenths == 0 {
        format!("{whole}%")
    } else {
        format!("{whole}.{tenths}%")
    }
}

// ---------------------------------------------------------------------------
// Screen read model
// ---------------------------------------------------------------------------

/// One call for the Crew screen.
pub fn get_crew_screen(data_dir: &Path) -> Result<CrewScreen, AppError> {
    let Some(loaded) = load_and_advance(data_dir)? else {
        return Ok(CrewScreen::NeedsWorld);
    };
    Ok(ready_screen(&loaded))
}

fn ready_screen(loaded: &LoadedWorld) -> CrewScreen {
    CrewScreen::Ready {
        dashboard: Box::new(build_dashboard(loaded)),
        load: loaded.load.clone(),
        crew: build_crew_view(&loaded.save),
    }
}

fn build_crew_view(save: &WorldSave) -> CrewView {
    let pack = seed_pack();
    let rank = CriminalRank::from_xp(save.character.xp);
    let wallet = balance_or_zero(&save.ledger, &save.character.cash_account);

    let mut skills: Vec<SkillCardView> = Vec::new();
    for def in &pack.skills {
        skills.push(skill_card(save, &pack, def, wallet, rank));
    }

    let mut helpers: Vec<HelperView> = Vec::new();
    for helper in &save.helpers {
        helpers.push(helper_card(&pack, helper, wallet, rank));
    }

    let mut recruit: Vec<HelperDefView> = Vec::new();
    for def in HELPER_DEFS {
        let cash_ok = wallet >= def.hire_cost_cents;
        let blocked_reason = if !cash_ok {
            Some(cost_requirement("Hiring fee", def.hire_cost_cents, wallet))
        } else {
            None
        };
        recruit.push(HelperDefView {
            id: def.id.to_owned(),
            role: def.role.to_owned(),
            description: def.description.to_owned(),
            skill_name: skill_name(&pack, def.skill_id),
            hire_cost_display: format_cents(def.hire_cost_cents),
            wage_display: format!("{}/day wage", format_cents(def.wage_cents_per_day)),
            can_hire: cash_ok,
            hire_label: format!("Hire {}", def.role),
            blocked_reason,
        });
    }

    let mut assignments: Vec<AssignmentOptionView> = Vec::new();
    for crime in &pack.crimes {
        if crime.min_crew == 0 {
            continue;
        }
        let mut assigned_names: Vec<String> = Vec::new();
        for helper in &save.helpers {
            if helper.assigned_crime.as_deref() == Some(crime.id.as_str()) {
                assigned_names.push(helper.name.clone());
            }
        }
        let assigned_count = u32::try_from(assigned_names.len()).unwrap_or(0);
        let helper_slots = u32::from(crime.min_crew.max(crime.max_crew));
        assignments.push(AssignmentOptionView {
            crime_id: crime.id.clone(),
            name: crime.name.clone(),
            helpers_needed: u32::from(crime.min_crew),
            helper_slots,
            assigned_count,
            assigned_names,
            open_slots: helper_slots.saturating_sub(assigned_count),
        });
    }

    let daily_wages_cents: i64 = save
        .helpers
        .iter()
        .map(|helper| helper_daily_wage(&helper.def_id))
        .sum();
    let helper_count = u32::try_from(save.helpers.len()).unwrap_or(0);
    let assigned_count = u32::try_from(
        save.helpers
            .iter()
            .filter(|helper| helper.assigned_crime.is_some())
            .count(),
    )
    .unwrap_or(0);
    let summary = if helpers.is_empty() {
        "No helpers yet. Hire one below and assign them to a job that needs crew.".to_owned()
    } else {
        format!(
            "{helper_count} {} · {assigned_count} assigned to a job.",
            if helper_count == 1 {
                "helper"
            } else {
                "helpers"
            }
        )
    };

    CrewView {
        skills,
        helpers,
        recruit,
        assignments,
        summary,
        helper_count,
        assigned_count,
        wallet_display: format_cents(wallet),
        daily_wages_cents,
        daily_wages_display: format!("{}/day", format_cents(daily_wages_cents)),
        train_note: format!(
            "Helpers train on the job: +1 skill rank every {} of work. You can also pay for a rank at once.",
            format_duration(u64::from(HELPER_TRAIN_TICKS_PER_RANK) * 60)
        ),
    }
}

fn skill_card(
    save: &WorldSave,
    pack: &ContentPack,
    def: &SkillDef,
    wallet: i64,
    rank: CriminalRank,
) -> SkillCardView {
    let current = skill_rank_for(save, &def.id);
    let unlocked = rank.at_least(def.unlock_rank);
    let used_by: Vec<String> = pack
        .crimes
        .iter()
        .filter(|crime| crime.required_skill.as_deref() == Some(def.id.as_str()))
        .map(|crime| crime.name.clone())
        .collect();
    let next_rank = (current < def.max_rank).then_some(current + 1);
    let (can_train, train_label, train_cost_display, blocked_reason) = match next_rank {
        None => (
            false,
            "Max rank reached".to_owned(),
            None,
            Some("This skill is at its highest rank.".to_owned()),
        ),
        Some(next) => {
            let cost = skill_training_cost_cents(next);
            let cost_display = format!("{} for rank {next}", format_cents(cost));
            if !unlocked {
                (
                    false,
                    format!("Train to rank {next}"),
                    Some(cost_display),
                    Some(rank_requirement(def.unlock_rank, rank)),
                )
            } else if wallet < cost {
                (
                    false,
                    format!("Train to rank {next}"),
                    Some(cost_display),
                    Some(cost_requirement("Cost", cost, wallet)),
                )
            } else {
                (
                    true,
                    format!("Train to rank {next}"),
                    Some(cost_display),
                    None,
                )
            }
        }
    };
    let bonus_now = i32::from(current) * SKILL_BONUS_BPS_PER_RANK;
    SkillCardView {
        id: def.id.clone(),
        name: def.name.clone(),
        description: def.description.clone(),
        tree_label: tree_label(def.tree).to_owned(),
        rank: current,
        max_rank: def.max_rank,
        rank_pips: pips(current, def.max_rank),
        bonus_per_rank_display: format!(
            "+{} per rank on jobs that use it",
            percent_from_bps(SKILL_BONUS_BPS_PER_RANK)
        ),
        bonus_now_display: format!(
            "Now: +{} success on {}",
            percent_from_bps(bonus_now),
            if used_by.is_empty() {
                "no jobs".to_owned()
            } else {
                used_by.join(", ")
            }
        ),
        unlock_rank_label: format!("Unlocks at {}", rank_display(def.unlock_rank)),
        used_by,
        next_rank,
        train_cost_display,
        can_train,
        train_label,
        blocked_reason,
    }
}

fn helper_card(
    pack: &ContentPack,
    helper: &HelperSave,
    wallet: i64,
    rank: CriminalRank,
) -> HelperView {
    let name = skill_name(pack, &helper.skill_id);
    let next_rank = (helper.skill_rank < MAX_HELPER_SKILL_RANK).then_some(helper.skill_rank + 1);
    let (can_train, train_label, train_cost_display, blocked_reason) = match next_rank {
        None => (
            false,
            "Max rank reached".to_owned(),
            None,
            Some("This helper is at the highest skill rank.".to_owned()),
        ),
        Some(next) => {
            let cost = helper_training_cost_cents(next);
            let cost_display = format!("{} for rank {next}", format_cents(cost));
            if !rank.at_least(CriminalRank::Civilian) {
                (
                    false,
                    format!("Train to rank {next}"),
                    Some(cost_display),
                    Some(rank_requirement(CriminalRank::Civilian, rank)),
                )
            } else if wallet < cost {
                (
                    false,
                    format!("Train to rank {next}"),
                    Some(cost_display),
                    Some(cost_requirement("Cost", cost, wallet)),
                )
            } else {
                (
                    true,
                    format!("Train to rank {next}"),
                    Some(cost_display),
                    None,
                )
            }
        }
    };
    let training_display = match next_rank {
        None => "Max rank reached".to_owned(),
        Some(_) => format!(
            "Next rank in {} ({}/{})",
            format_duration(
                u64::from(HELPER_TRAIN_TICKS_PER_RANK.saturating_sub(helper.training_ticks)) * 60
            ),
            helper.training_ticks,
            HELPER_TRAIN_TICKS_PER_RANK
        ),
    };
    let training_progress_bps = i32::try_from(
        i64::from(helper.training_ticks) * 10_000 / i64::from(HELPER_TRAIN_TICKS_PER_RANK),
    )
    .unwrap_or(0)
    .clamp(0, 10_000);
    let assigned_label = helper
        .assigned_crime
        .as_deref()
        .map(|crime_id| skill_name_of_crime(pack, crime_id));
    let wage_cents_per_day = helper_daily_wage(&helper.def_id);
    HelperView {
        id: helper.id.clone(),
        name: helper.name.clone(),
        role: helper.role.clone(),
        skill_id: helper.skill_id.clone(),
        skill_name: name,
        skill_rank: helper.skill_rank,
        max_rank: MAX_HELPER_SKILL_RANK,
        rank_pips: pips(helper.skill_rank, MAX_HELPER_SKILL_RANK),
        bonus_display: format!(
            "+{} crew bonus to the job (+{} per rank)",
            percent_from_bps(i32::from(helper.skill_rank) * HELPER_SKILL_BONUS_BPS_PER_RANK),
            percent_from_bps(HELPER_SKILL_BONUS_BPS_PER_RANK)
        ),
        wage_cents_per_day,
        wage_display: format!("{}/day", format_cents(wage_cents_per_day)),
        training_ticks: helper.training_ticks,
        training_needed: HELPER_TRAIN_TICKS_PER_RANK,
        training_progress_bps,
        training_display,
        assigned_crime: helper.assigned_crime.clone(),
        assigned_label,
        next_rank,
        train_cost_display,
        can_train,
        train_label,
        blocked_reason,
    }
}

fn skill_name_of_crime(pack: &ContentPack, crime_id: &str) -> String {
    pack.crimes
        .iter()
        .find(|crime| crime.id == crime_id)
        .map(|crime| crime.name.clone())
        .unwrap_or_else(|| crime_id.to_owned())
}

// ---------------------------------------------------------------------------
// Actions
// ---------------------------------------------------------------------------

fn run_action(
    data_dir: &Path,
    action: impl FnOnce(&Connection, &mut WorldSave) -> Result<CrewNotice, AppError>,
) -> Result<CrewActionResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        action(conn, &mut loaded_ref.save)?
    };
    let mut notice = notice;
    let hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    notice.state_hash = hash;
    let screen = ready_screen(&loaded);
    Ok(CrewActionResult { notice, screen })
}

/// Hire one helper: the hire fee leaves the wallet through the ledger.
pub fn hire_helper(
    data_dir: &Path,
    request: &HireHelperRequest,
) -> Result<CrewActionResult, AppError> {
    let def_id = request.helper_def_id.trim().to_owned();
    run_action(data_dir, move |conn, save| hire_inner(conn, save, &def_id))
}

pub(crate) fn hire_inner(
    conn: &Connection,
    save: &mut WorldSave,
    def_id: &str,
) -> Result<CrewNotice, AppError> {
    let pack = seed_pack();
    let def = HELPER_DEFS
        .iter()
        .find(|candidate| candidate.id == def_id)
        .ok_or_else(|| WorldError::Plain(format!("Unknown helper type: {def_id}.")))?;
    let crew_slots = crate::campaign::crew_slots(save);
    let crew_count = u32::try_from(save.helpers.len()).unwrap_or(u32::MAX);
    if crew_count >= crew_slots {
        return Err(WorldError::Plain(format!(
            "Your crew is full ({crew_count} of {crew_slots} slots). Buy a Crew Bunk in Campaign Tracks for another slot, or dismiss a helper."
        ))
        .into());
    }
    let wallet = save.character.cash_account.clone();
    let cash = balance_or_zero(&save.ledger, &wallet);
    if cash < def.hire_cost_cents {
        return Err(WorldError::Plain(format!(
            "Hiring a {}: {}",
            def.role,
            cost_shortfall(def.hire_cost_cents, cash)
        ))
        .into());
    }
    let tick = save.tick;
    let counter = save.helper_counter.saturating_add(1);
    save.helper_counter = counter;
    let helper_id = format!("helper-{counter}");
    let name =
        HELPER_NAMES[(usize::try_from(counter).unwrap_or(0) - 1) % HELPER_NAMES.len()].to_owned();
    let tx_id = format!("hire-{helper_id}");
    let memo = format!("Hire helper: {name}");
    ensure_sink(&mut save.ledger, conn)?;
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: &wallet,
            to: SINK_ACCOUNT,
            cents: def.hire_cost_cents,
            kind: "helper_hire",
            memo: &memo,
            tick,
            created_utc_ms: save.now_ms,
            actor_id: &save.character.id,
        },
    )?;
    save.helpers.push(HelperSave {
        id: helper_id.clone(),
        def_id: def.id.to_owned(),
        name: name.clone(),
        role: def.role.to_owned(),
        skill_id: def.skill_id.to_owned(),
        skill_rank: 1,
        training_ticks: 0,
        assigned_crime: None,
        hired_tick: tick,
    });
    if let Some(org) = save.organization.as_mut() {
        org.members.push(crate::world::OrgMemberSave {
            name: name.clone(),
            rank_name: "Associate".to_owned(),
            leader: false,
        });
    }
    push_activity(
        save,
        tick,
        "crew",
        "users",
        "gold",
        "Helper hired",
        &format!(
            "{name} joined as {} for {}. Skill: {} rank 1.",
            def.role,
            format_cents(def.hire_cost_cents),
            skill_name(&pack, def.skill_id)
        ),
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("hire-{helper_id}"),
        "crew",
        &format!("Helper hired: {name}"),
    )?;
    let amount = format_cents(def.hire_cost_cents);
    Ok(CrewNotice {
        action: "hire".to_owned(),
        title: format!("Hired {name}"),
        message: format!(
            "{name} joined as {} for {amount}. Skill: {} rank 1. Assign them to a job on this screen.",
            def.role,
            skill_name(&pack, def.skill_id)
        ),
        amount_display: Some(amount),
        ledger_tx_id: Some(tx_id),
        ledger_memo: Some(memo),
        state_hash: String::new(),
    })
}

/// Train one character skill rank; the fee leaves the wallet through the ledger.
pub fn train_skill(
    data_dir: &Path,
    request: &TrainSkillRequest,
) -> Result<CrewActionResult, AppError> {
    let skill_id = request.skill_id.trim().to_owned();
    run_action(data_dir, move |conn, save| {
        train_skill_inner(conn, save, &skill_id)
    })
}

fn train_skill_inner(
    conn: &Connection,
    save: &mut WorldSave,
    skill_id: &str,
) -> Result<CrewNotice, AppError> {
    let pack = seed_pack();
    let def = pack
        .skills
        .iter()
        .find(|skill| skill.id == skill_id)
        .ok_or_else(|| WorldError::Plain(format!("Unknown skill: {skill_id}.")))?;
    let rank = CriminalRank::from_xp(save.character.xp);
    if !rank.at_least(def.unlock_rank) {
        return Err(WorldError::Plain(format!(
            "{}: {}",
            def.name,
            rank_requirement(def.unlock_rank, rank)
        ))
        .into());
    }
    let current = skill_rank_for(save, &def.id);
    if current >= def.max_rank {
        return Err(WorldError::Plain(format!(
            "{} is already at its highest rank ({}/{}).",
            def.name, current, def.max_rank
        ))
        .into());
    }
    let next = current + 1;
    let cost = skill_training_cost_cents(next);
    let wallet = save.character.cash_account.clone();
    let cash = balance_or_zero(&save.ledger, &wallet);
    if cash < cost {
        return Err(WorldError::Plain(format!(
            "Training {} to rank {next}: {}",
            def.name,
            cost_shortfall(cost, cash)
        ))
        .into());
    }
    let tick = save.tick;
    let tx_id = format!("skill-{}-{next}", def.id);
    let memo = format!("Skill training: {} rank {next}", def.name);
    ensure_sink(&mut save.ledger, conn)?;
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: &wallet,
            to: SINK_ACCOUNT,
            cents: cost,
            kind: "skill_training",
            memo: &memo,
            tick,
            created_utc_ms: save.now_ms,
            actor_id: &save.character.id,
        },
    )?;
    save.skills.insert(def.id.clone(), next);
    let used_by: Vec<String> = pack
        .crimes
        .iter()
        .filter(|crime| crime.required_skill.as_deref() == Some(def.id.as_str()))
        .map(|crime| crime.name.clone())
        .collect();
    push_activity(
        save,
        tick,
        "crew",
        "star",
        "gold",
        &format!("Skill trained: {} rank {next}", def.name),
        &format!(
            "Paid {}. {}{}",
            format_cents(cost),
            if used_by.is_empty() {
                "No job asks for it yet.".to_owned()
            } else {
                format!("Now open for {}.", used_by.join(", "))
            },
            ""
        ),
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("skill-{}-{next}", def.id),
        "crew",
        &format!("Skill trained: {} rank {next}", def.name),
    )?;
    let amount = format_cents(cost);
    Ok(CrewNotice {
        action: "skill".to_owned(),
        title: format!("{} rank {next}", def.name),
        message: format!(
            "{} is now rank {next} of {}. Paid {amount}. Each rank adds {} success on jobs that use it.",
            def.name,
            def.max_rank,
            percent_from_bps(SKILL_BONUS_BPS_PER_RANK)
        ),
        amount_display: Some(amount),
        ledger_tx_id: Some(tx_id),
        ledger_memo: Some(memo),
        state_hash: String::new(),
    })
}

/// Train one helper skill rank at once with pay through the ledger.
pub fn train_helper(
    data_dir: &Path,
    request: &TrainHelperRequest,
) -> Result<CrewActionResult, AppError> {
    let helper_id = request.helper_id.trim().to_owned();
    run_action(data_dir, move |conn, save| {
        train_helper_inner(conn, save, &helper_id)
    })
}

fn train_helper_inner(
    conn: &Connection,
    save: &mut WorldSave,
    helper_id: &str,
) -> Result<CrewNotice, AppError> {
    let pack = seed_pack();
    let wallet = save.character.cash_account.clone();
    let cash = balance_or_zero(&save.ledger, &wallet);
    let tick = save.tick;
    let now_ms = save.now_ms;
    let actor = save.character.id.clone();
    let index = save
        .helpers
        .iter()
        .position(|helper| helper.id == helper_id)
        .ok_or_else(|| WorldError::Plain(format!("Helper {helper_id} was not found.")))?;
    let current = save.helpers[index].skill_rank;
    if current >= MAX_HELPER_SKILL_RANK {
        return Err(WorldError::Plain(format!(
            "{} is already at the highest skill rank ({current}/{MAX_HELPER_SKILL_RANK}).",
            save.helpers[index].name
        ))
        .into());
    }
    let next = current + 1;
    let cost = helper_training_cost_cents(next);
    if cash < cost {
        return Err(WorldError::Plain(format!(
            "Training {} to rank {next}: {}",
            save.helpers[index].name,
            cost_shortfall(cost, cash)
        ))
        .into());
    }
    let helper_name = save.helpers[index].name.clone();
    let role = save.helpers[index].role.clone();
    let skill_id = save.helpers[index].skill_id.clone();
    let tx_id = format!("helper-train-{helper_id}-{next}");
    let memo = format!("Helper training: {helper_name} rank {next}");
    ensure_sink(&mut save.ledger, conn)?;
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: &wallet,
            to: SINK_ACCOUNT,
            cents: cost,
            kind: "helper_training",
            memo: &memo,
            tick,
            created_utc_ms: now_ms,
            actor_id: &actor,
        },
    )?;
    save.helpers[index].skill_rank = next;
    save.helpers[index].training_ticks = 0;
    let name = skill_name(&pack, &skill_id);
    push_activity(
        save,
        tick,
        "crew",
        "users",
        "gold",
        &format!("{helper_name} trained"),
        &format!(
            "{} reached {name} rank {next} after paid training ({}).",
            role,
            format_cents(cost)
        ),
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("helper-train-{helper_id}-{next}"),
        "crew",
        &format!("{helper_name} trained to {name} rank {next}"),
    )?;
    let amount = format_cents(cost);
    Ok(CrewNotice {
        action: "train".to_owned(),
        title: format!("{helper_name} reached rank {next}"),
        message: format!(
            "{helper_name} ({role}) is now {name} rank {next}. Paid {}.",
            format_cents(cost)
        ),
        amount_display: Some(amount),
        ledger_tx_id: Some(tx_id),
        ledger_memo: Some(memo),
        state_hash: String::new(),
    })
}

/// Dismiss one helper: the helper leaves the crew and the daily wage stops.
pub fn dismiss_helper(
    data_dir: &Path,
    request: &DismissHelperRequest,
) -> Result<CrewActionResult, AppError> {
    let helper_id = request.helper_id.trim().to_owned();
    run_action(data_dir, move |conn, save| {
        dismiss_inner(conn, save, &helper_id)
    })
}

fn dismiss_inner(
    conn: &Connection,
    save: &mut WorldSave,
    helper_id: &str,
) -> Result<CrewNotice, AppError> {
    let pack = seed_pack();
    let index = save
        .helpers
        .iter()
        .position(|helper| helper.id == helper_id)
        .ok_or_else(|| WorldError::Plain(format!("Helper {helper_id} was not found.")))?;
    let helper = save.helpers.remove(index);
    if let Some(org) = save.organization.as_mut()
        && let Some(position) = org
            .members
            .iter()
            .position(|member| !member.leader && member.name == helper.name)
    {
        org.members.remove(position);
    }
    let wage = helper_daily_wage(&helper.def_id);
    let wage_display = format!("{}/day", format_cents(wage));
    let assigned = helper
        .assigned_crime
        .as_deref()
        .map(|crime_id| skill_name_of_crime(&pack, crime_id));
    let message = format!(
        "{name} ({role}) left the crew. The {wage_display} wage stops.{assigned_note}",
        name = helper.name,
        role = helper.role,
        assigned_note = match assigned.as_deref() {
            Some(job) => format!(" They are no longer assigned to {job}."),
            None => String::new(),
        }
    );
    let tick = save.tick;
    push_activity(
        save,
        tick,
        "crew",
        "users",
        "neutral",
        "Helper dismissed",
        &message,
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("dismiss-{}", helper.id),
        "crew",
        &format!("Helper dismissed: {}", helper.name),
    )?;
    Ok(CrewNotice {
        action: "dismiss".to_owned(),
        title: format!("Dismissed {}", helper.name),
        message,
        amount_display: None,
        ledger_tx_id: None,
        ledger_memo: None,
        state_hash: String::new(),
    })
}

/// Assign a helper to a job that needs crew, or take them off the job.
pub fn assign_helper(
    data_dir: &Path,
    request: &AssignHelperRequest,
) -> Result<CrewActionResult, AppError> {
    let helper_id = request.helper_id.trim().to_owned();
    let crime_id = request.crime_id.clone();
    run_action(data_dir, move |conn, save| {
        assign_inner(conn, save, &helper_id, crime_id.as_deref())
    })
}

fn assign_inner(
    conn: &Connection,
    save: &mut WorldSave,
    helper_id: &str,
    crime_id: Option<&str>,
) -> Result<CrewNotice, AppError> {
    let pack = seed_pack();
    let index = save
        .helpers
        .iter()
        .position(|helper| helper.id == helper_id)
        .ok_or_else(|| WorldError::Plain(format!("Helper {helper_id} was not found.")))?;
    let helper_name = save.helpers[index].name.clone();
    let tick = save.tick;
    match crime_id {
        None => {
            let was = save.helpers[index]
                .assigned_crime
                .take()
                .map(|id| skill_name_of_crime(&pack, &id));
            let message = match was {
                Some(job) => format!("{helper_name} is off {job}."),
                None => format!("{helper_name} was not assigned to a job."),
            };
            push_activity(
                save,
                tick,
                "crew",
                "users",
                "neutral",
                "Helper unassigned",
                &message,
            );
            Ok(CrewNotice {
                action: "assign".to_owned(),
                title: "Helper unassigned".to_owned(),
                message,
                amount_display: None,
                ledger_tx_id: None,
                ledger_memo: None,
                state_hash: String::new(),
            })
        }
        Some(crime_id) => {
            let def = pack
                .crimes
                .iter()
                .find(|crime| crime.id == crime_id)
                .ok_or_else(|| WorldError::Plain(format!("Unknown job: {crime_id}.")))?;
            if def.min_crew == 0 {
                return Err(
                    WorldError::Plain(format!("{} does not need a helper.", def.name)).into(),
                );
            }
            let slots = u32::from(def.min_crew.max(def.max_crew));
            let others = u32::try_from(
                save.helpers
                    .iter()
                    .filter(|helper| {
                        helper.id != helper_id
                            && helper.assigned_crime.as_deref() == Some(def.id.as_str())
                    })
                    .count(),
            )
            .unwrap_or(0);
            if others >= slots {
                return Err(WorldError::Plain(format!(
                    "All helper slots for {} are full ({slots} of {slots}).",
                    def.name
                ))
                .into());
            }
            save.helpers[index].assigned_crime = Some(def.id.clone());
            let assigned = others + 1;
            let message = format!(
                "{helper_name} is assigned to {}. {} of {} helper slots filled (job needs {}).",
                def.name, assigned, slots, def.min_crew
            );
            push_activity(
                save,
                tick,
                "crew",
                "users",
                "gold",
                "Helper assigned",
                &message,
            );
            push_notification(
                save,
                conn,
                tick,
                &format!("assign-{helper_id}-{}", def.id),
                "crew",
                &format!("{helper_name} assigned to {}", def.name),
            )?;
            Ok(CrewNotice {
                action: "assign".to_owned(),
                title: format!("{helper_name} assigned"),
                message,
                amount_display: None,
                ledger_tx_id: None,
                ledger_memo: None,
                state_hash: String::new(),
            })
        }
    }
}
