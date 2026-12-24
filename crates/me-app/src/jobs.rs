//! Start a Job: the real crime catalogue and job resolution.
//!
//! Jobs come from the content pack. Availability uses the rules engine: rank
//! (`can_attempt_crime`), cooldown, cash cost, crew size, jail state and the
//! district types where the crime can run. Success chance comes from
//! `CrimeCheck::success_chance_bps`. Each attempt is resolved through
//! `resolve_crime` and `roll_reward_cents` with a stream keyed by the world
//! seed, the tick and the attempt number, then every result is persisted with
//! real ledger postings.

use std::path::Path;

use me_content::kinds::{ContentPack, CrimeCategory, CrimeDef};
use me_content::seed_pack;
use me_core::MoneyCents;
use me_core::character::level_for_xp;
use me_core::crime::{CrimeCheck, CrimeTier, can_attempt_crime, resolve_crime, roll_reward_cents};
use me_core::police::{add_heat, jail_ticks_for, wanted_level};
use me_core::ranks::CriminalRank;
use me_core::rng::{RngDomain, RngStream};
use me_core::time::{TICKS_PER_DAY, Tick, day_of};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::crew::{crew_for, skill_rank_for};
use crate::ledger_ops::{
    TransferRequest, balance_or_zero, ensure_income_source, persist_world, post_transfer,
    push_activity, push_notification,
};
use crate::proof::AppError;
use crate::world::{
    DashboardView, JobLogSave, LoadInfo, LoadedWorld, WorldError, WorldSave, attribute_id,
    attribute_label, build_dashboard, format_cents, format_duration, load_and_advance,
    rank_display,
};

const SINK_ACCOUNT: &str = "source:sink";
const JOB_LOG_KEEP: usize = 12;
/// Below this loyalty a crew member refuses orders and leaks to the police.
pub(crate) const LOW_LOYALTY_BPS: i32 = 3_000;

fn crew_for_job(save: &WorldSave, crime_id: &str) -> (u32, i32) {
    if save.character.loyalty_bps < LOW_LOYALTY_BPS {
        (0, 0)
    } else {
        crew_for(save, crime_id)
    }
}

/// The daily contract: one crime pays +25% until the next day boundary.
/// The choice is deterministic from the world seed and the current day, and it
/// stays inside the tier the player's rank can attempt.
pub(crate) fn daily_contract(save: &WorldSave) -> (String, u64) {
    let pack = seed_pack();
    let day = day_of(Tick::from_ticks(save.tick));
    let expires = (day.saturating_add(1)).saturating_mul(TICKS_PER_DAY);
    let rank = CriminalRank::from_xp(save.character.xp);
    let cap = if rank >= CriminalRank::Lieutenant {
        5
    } else if rank >= CriminalRank::Collector {
        4
    } else if rank >= CriminalRank::Runner {
        3
    } else if rank >= CriminalRank::Associate {
        2
    } else {
        1
    };
    let candidates: Vec<&CrimeDef> = pack
        .crimes
        .iter()
        .filter(|crime| crime.tier <= cap)
        .collect();
    if candidates.is_empty() {
        return (String::new(), expires);
    }
    let index = usize::try_from(
        save.seed
            .wrapping_add(day.wrapping_mul(7_919))
            .wrapping_add(17),
    )
    .unwrap_or(0)
        % candidates.len();
    (candidates[index].id.clone(), expires)
}

// ---------------------------------------------------------------------------
// DTOs
// ---------------------------------------------------------------------------

/// What the Start a Job screen needs in one call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[allow(clippy::large_enum_variant)]
pub enum JobsScreen {
    /// No world exists yet; the front end shows the creation screen.
    NeedsWorld,
    /// Live world data, the jobs and the job log.
    Ready {
        dashboard: Box<DashboardView>,
        load: LoadInfo,
        jobs: JobsView,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobsView {
    pub jobs: Vec<JobView>,
    pub available_count: u32,
    pub locked_count: u32,
    pub summary: String,
    pub recent: Vec<JobLogView>,
    /// Plain sentence when the character is in jail and cannot work.
    pub jail_notice: Option<String>,
    /// Plain sentence when the character is laying low and cannot work.
    #[serde(default)]
    pub lay_low_notice: Option<String>,
    /// Cash in the wallet, shown next to costs.
    pub cash_display: String,
    pub heat: u32,
    pub wanted_level: u8,
    pub energy: u32,
    pub energy_max: u32,
    pub energy_display: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobView {
    pub def_id: String,
    pub name: String,
    pub description: String,
    pub category_label: String,
    pub tier: u8,
    pub tier_label: String,
    pub primary_attribute_label: String,
    pub difficulty: u8,
    /// Success chance after the heat penalty, in basis points.
    pub success_chance_bps: i32,
    pub success_display: String,
    /// Arrest chance after a failed job, in basis points.
    pub arrest_risk_bps: i32,
    pub risk_label: String,
    pub risk_level: String,
    pub payout_min_display: String,
    pub payout_max_display: String,
    pub payout_range_display: String,
    pub cost_cents: i64,
    pub cost_display: Option<String>,
    pub heat_gain: u32,
    pub xp_reward: u32,
    pub cooldown_display: String,
    pub cooldown_ticks: u32,
    pub energy_cost: u32,
    pub payout_min_cents: i64,
    pub payout_max_cents: i64,
    pub daily_contract: bool,
    pub crew_required: u32,
    /// Districts in the city where this job can run.
    pub districts: Vec<DistrictOptionView>,
    pub requirements: Vec<RequirementView>,
    pub available: bool,
    pub unavailable_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictOptionView {
    pub id: String,
    pub name: String,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequirementView {
    pub key: String,
    pub label: String,
    pub met: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobLogView {
    pub id: u64,
    pub crime_id: String,
    pub title: String,
    pub success: bool,
    pub arrested: bool,
    pub head: String,
    pub cash_delta_display: String,
    pub time_label: String,
}

/// Request body for `start_job`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartJobRequest {
    pub crime_id: String,
    /// Optional district choice; the engine picks a valid default when absent.
    #[serde(default)]
    pub district_id: Option<String>,
}

/// Result of one job attempt: the real outcome and the fresh screen state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobRunView {
    pub outcome: JobOutcomeView,
    pub dashboard: Box<DashboardView>,
    pub load: LoadInfo,
    pub jobs: JobsView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobOutcomeView {
    pub crime_id: String,
    pub title: String,
    pub district_name: String,
    pub success: bool,
    pub arrested: bool,
    /// `success`, `failed` or `arrested`.
    pub result: String,
    pub headline: String,
    pub detail: String,
    pub cash_delta_cents: i64,
    pub cash_delta_display: String,
    pub cash_before_display: String,
    pub cash_after_display: String,
    pub reward_cents: i64,
    pub cost_cents: i64,
    pub ledger_tx_id: Option<String>,
    pub ledger_memo: Option<String>,
    pub roll: u16,
    pub chance_bps: u16,
    pub heat_added: u32,
    pub heat_after: u32,
    pub energy_cost: u32,
    pub energy_after: u32,
    pub wanted_level_after: u8,
    pub xp_gained: u64,
    pub xp_after: u64,
    pub rank_after: String,
    pub rank_up: Option<String>,
    pub jailed_until_tick: Option<u64>,
    pub jail_display: Option<String>,
    pub notification_title: Option<String>,
    pub state_hash: String,
}

// ---------------------------------------------------------------------------
// Screen read model
// ---------------------------------------------------------------------------

/// One call for the Start a Job screen.
pub fn get_jobs_screen(data_dir: &Path) -> Result<JobsScreen, AppError> {
    let Some(loaded) = load_and_advance(data_dir)? else {
        return Ok(JobsScreen::NeedsWorld);
    };
    ready_screen(&loaded)
}

fn ready_screen(loaded: &LoadedWorld) -> Result<JobsScreen, AppError> {
    Ok(JobsScreen::Ready {
        dashboard: Box::new(build_dashboard(loaded)),
        load: loaded.load.clone(),
        jobs: build_jobs_view(&loaded.save)?,
    })
}

fn percent(bps: i32) -> String {
    let clamped = bps.clamp(0, 10_000);
    let whole = clamped / 100;
    let tenths = (clamped % 100) / 10;
    if tenths == 0 {
        format!("{whole}%")
    } else {
        format!("{whole}.{tenths}%")
    }
}

fn category_label(category: CrimeCategory) -> &'static str {
    match category {
        CrimeCategory::StreetCrime => "Street Crime",
        CrimeCategory::Theft => "Theft",
        CrimeCategory::Burglary => "Burglary",
        CrimeCategory::Smuggling => "Smuggling",
        CrimeCategory::Fraud => "Fraud",
        CrimeCategory::Extortion => "Extortion",
        CrimeCategory::Organized => "Organized Crime",
        CrimeCategory::HighRiskContract => "High Risk Contract",
        CrimeCategory::Intelligence => "Intelligence",
        CrimeCategory::CorporateCrime => "Corporate Crime",
    }
}

fn district_type_label(district_type: me_content::kinds::DistrictType) -> String {
    format!("{district_type:?}")
}

/// The success chance inputs for this character and job, built from the save
/// and the rules (heat penalty mirrors the simulator: `heat / 4`, cap 5000).
pub(crate) fn check_for(save: &WorldSave, def: &CrimeDef) -> Result<CrimeCheck, AppError> {
    let attribute_value = save
        .character
        .attributes
        .get(attribute_id(def.primary_attribute))
        .copied()
        .unwrap_or(1);
    let heat_penalty_bps = i32::try_from(save.character.heat / 4)
        .unwrap_or(0)
        .min(5_000);
    // Skill rank comes from the trained character skill for this job.
    let skill_rank = def
        .required_skill
        .as_deref()
        .map(|skill_id| skill_rank_for(save, skill_id))
        .unwrap_or(0);
    // Helpers assigned to this job add a crew bonus from their skill ranks.
    // Low loyalty makes them refuse orders, so the bonus is zero.
    let (_, crew_bonus_bps) = crew_for_job(save, &def.id);
    Ok(CrimeCheck {
        base_bps: def.base_success_bps,
        attribute_value,
        difficulty: def.difficulty,
        skill_rank,
        item_bonus_bps: 0,
        crew_bonus_bps,
        heat_penalty_bps,
    })
}

/// Districts in the character's city where `def` can run, with the chosen one.
fn allowed_districts(
    save: &WorldSave,
    pack: &ContentPack,
    def: &CrimeDef,
    requested: Option<&str>,
) -> (Vec<DistrictOptionView>, Option<String>) {
    let mut candidates: Vec<(String, String)> = Vec::new();
    for district in &save.districts {
        if district.city_id != save.character.city_id {
            continue;
        }
        let Some(def_district) = pack.districts.iter().find(|d| d.id == district.district_id)
        else {
            continue;
        };
        if def.district_types.is_empty() || def.district_types.contains(&def_district.district_type)
        {
            candidates.push((district.district_id.clone(), district.name.clone()));
        }
    }
    let selected = if let Some(id) = requested {
        candidates
            .iter()
            .find(|(cid, _)| cid == id)
            .map(|(cid, _)| cid.clone())
    } else if candidates
        .iter()
        .any(|(cid, _)| *cid == save.character.district_id)
    {
        Some(save.character.district_id.clone())
    } else {
        candidates.first().map(|(cid, _)| cid.clone())
    };
    let options = candidates
        .into_iter()
        .map(|(id, name)| DistrictOptionView {
            selected: selected.as_deref() == Some(id.as_str()),
            id,
            name,
        })
        .collect();
    (options, selected)
}

pub(crate) fn build_jobs_view(save: &WorldSave) -> Result<JobsView, AppError> {
    let pack = seed_pack();
    let tick = save.tick;
    let rank = CriminalRank::from_xp(save.character.xp);
    let (contract_id, _) = daily_contract(save);
    let energy_max = crate::campaign::energy_max(save);
    let jailed = save.character.jail_until_tick > tick;
    let jail_notice = if jailed {
        Some(format!(
            "You are in jail for {}. You cannot start a job until you are released.",
            format_duration((save.character.jail_until_tick - tick) * 60)
        ))
    } else {
        None
    };
    let lay_low = crate::police::is_laying_low(save, tick);
    let lay_low_notice = if lay_low {
        Some(format!(
            "You are laying low until Day {}. Crimes are blocked until then.",
            me_core::time::day_of(Tick::from_ticks(save.lay_low_until_tick)) + 1
        ))
    } else {
        None
    };
    let notoriety = save.notoriety;
    let cash = balance_or_zero(&save.ledger, &save.character.cash_account);

    let mut jobs: Vec<JobView> = Vec::new();
    for def in &pack.crimes {
        let tier = CrimeTier::from_number(def.tier);
        let mut requirements: Vec<RequirementView> = Vec::new();

        let rank_ok = tier.is_some_and(|tier| can_attempt_crime(rank, tier));
        let tier_label = match tier {
            Some(tier) => format!(
                "Tier {} · requires {}",
                tier.number(),
                rank_display(tier.min_rank())
            ),
            None => format!("Tier {}", def.tier),
        };
        requirements.push(RequirementView {
            key: "rank".to_owned(),
            label: crate::wording::rank_requirement(tier.map_or(rank, |t| t.min_rank()), rank),
            met: rank_ok,
        });
        let mut notoriety_ok = true;
        if def.tier >= 3 {
            notoriety_ok = notoriety >= me_content::catalogue::NOTORIETY_TIER3_MIN;
            requirements.push(RequirementView {
                key: "notoriety".to_owned(),
                label: if notoriety_ok {
                    format!(
                        "Notoriety: {} (needs {} for tier 3 crimes)",
                        notoriety,
                        me_content::catalogue::NOTORIETY_TIER3_MIN
                    )
                } else {
                    format!(
                        "Notoriety: needs {} for tier 3 crimes — heat, arrests and wars raise it (you have {})",
                        me_content::catalogue::NOTORIETY_TIER3_MIN,
                        notoriety
                    )
                },
                met: notoriety_ok,
            });
        }

        let (districts, selected) = allowed_districts(save, &pack, def, None);
        let district_names: Vec<String> = districts.iter().map(|d| d.name.clone()).collect();
        let district_ok = selected.is_some();
        let district_label = if def.district_types.is_empty() {
            if district_ok {
                format!("District: any · {}", district_names.join(", "))
            } else {
                "District: no district available".to_owned()
            }
        } else {
            let types: Vec<String> = def
                .district_types
                .iter()
                .map(|t| district_type_label(*t))
                .collect();
            if district_ok {
                format!(
                    "District: {} ({})",
                    district_names.join(", "),
                    types.join(" / ")
                )
            } else {
                format!(
                    "District: needs {} — no district of that type in this city",
                    types.join(" / ")
                )
            }
        };
        requirements.push(RequirementView {
            key: "district".to_owned(),
            label: district_label,
            met: district_ok,
        });

        let mut skill_ok = true;
        if let Some(skill_id) = def.required_skill.as_deref() {
            let skill_label = pack
                .skills
                .iter()
                .find(|skill| skill.id == skill_id)
                .map(|skill| skill.name.clone())
                .unwrap_or_else(|| skill_id.to_owned());
            let have = skill_rank_for(save, skill_id);
            skill_ok = have >= 1;
            requirements.push(RequirementView {
                key: "skill".to_owned(),
                label: if skill_ok {
                    format!("Skill: {skill_label} rank {have} (job needs rank 1)")
                } else {
                    format!(
                        "Skill: needs {skill_label} rank 1 — train it on the Crew screen (you have {have})"
                    )
                },
                met: skill_ok,
            });
        }

        let (crew_helpers, _) = crew_for_job(save, &def.id);
        let crew_ok = crew_helpers >= u32::from(def.min_crew);
        if def.min_crew > 0 {
            requirements.push(RequirementView {
                key: "crew".to_owned(),
                label: if crew_ok {
                    format!(
                        "Crew: {} helper(s) assigned to {}",
                        crew_helpers, def.name
                    )
                } else {
                    format!(
                        "Crew: needs {} helper(s) assigned to {} — hire and assign a helper on the Crew screen (you have {})",
                        def.min_crew, def.name, crew_helpers
                    )
                },
                met: crew_ok,
            });
        }

        let cash_ok = cash >= def.cash_cost_cents;
        if def.cash_cost_cents > 0 {
            requirements.push(RequirementView {
                key: "cost".to_owned(),
                label: crate::wording::cost_requirement("Upfront cost", def.cash_cost_cents, cash),
                met: cash_ok,
            });
        }

        let ready_at = save.crime_cooldowns.get(&def.id).copied();
        let cooldown_ok = ready_at.is_none_or(|ready| ready <= tick);
        let cooldown_display = match ready_at {
            Some(ready) if ready > tick => {
                format!("Ready in {}", format_duration((ready - tick) * 60))
            }
            _ => "Ready".to_owned(),
        };
        requirements.push(RequirementView {
            key: "cooldown".to_owned(),
            label: format!("Cooldown: {cooldown_display}"),
            met: cooldown_ok,
        });

        let energy_ok = save.energy >= def.energy_cost;
        requirements.push(RequirementView {
            key: "energy".to_owned(),
            label: format!(
                "Energy: costs {} (you have {} of {})",
                def.energy_cost, save.energy, energy_max
            ),
            met: energy_ok,
        });
        if save.character.loyalty_bps < LOW_LOYALTY_BPS && !save.helpers.is_empty() {
            requirements.push(RequirementView {
                key: "loyalty".to_owned(),
                label: "Crew loyalty is low: helpers refuse orders and may leak to the police. Pay wages and win to rebuild.".to_owned(),
                met: false,
            });
        }

        let check = check_for(save, def)?;
        let chance = check
            .success_chance_bps()
            .map_err(|error| WorldError::Content(format!("success chance: {error}")))?
            .bps();
        let arrest_bps = def.arrest_chance_bps;
        let risk_level = if arrest_bps < 700 {
            "low"
        } else if arrest_bps < 1_200 {
            "medium"
        } else {
            "high"
        };
        let risk_label = format!("{} arrest risk", percent(arrest_bps));

        let available = rank_ok
            && district_ok
            && skill_ok
            && crew_ok
            && cash_ok
            && cooldown_ok
            && energy_ok
            && notoriety_ok
            && !jailed
            && !lay_low;
        let unavailable_reason = if jailed {
            jail_notice.clone()
        } else if lay_low {
            lay_low_notice.clone()
        } else if !available {
            requirements
                .iter()
                .find(|r| !r.met)
                .map(|r| r.label.clone())
        } else {
            None
        };

        jobs.push(JobView {
            def_id: def.id.clone(),
            name: def.name.clone(),
            description: def.description.clone(),
            category_label: category_label(def.category).to_owned(),
            tier: def.tier,
            tier_label,
            primary_attribute_label: attribute_label(def.primary_attribute).to_owned(),
            difficulty: def.difficulty,
            success_chance_bps: chance,
            success_display: format!("{} success", percent(chance)),
            arrest_risk_bps: arrest_bps,
            risk_label,
            risk_level: risk_level.to_owned(),
            payout_min_display: format_cents(def.reward_cash_min_cents),
            payout_max_display: format_cents(def.reward_cash_max_cents),
            payout_range_display: format!(
                "{} – {}",
                format_cents(def.reward_cash_min_cents),
                format_cents(def.reward_cash_max_cents)
            ),
            cost_cents: def.cash_cost_cents,
            cost_display: if def.cash_cost_cents > 0 {
                Some(format!("{} upfront", format_cents(def.cash_cost_cents)))
            } else {
                None
            },
            heat_gain: def.heat_gain,
            xp_reward: def.reward_xp,
            cooldown_display,
            cooldown_ticks: def.cooldown_ticks,
            energy_cost: def.energy_cost,
            payout_min_cents: def.reward_cash_min_cents,
            payout_max_cents: def.reward_cash_max_cents,
            daily_contract: def.id == contract_id,
            crew_required: u32::from(def.min_crew),
            districts,
            requirements,
            available,
            unavailable_reason,
        });
    }
    // Jobs you can do now come first; keep catalogue order inside each group.
    jobs.sort_by_key(|job| !job.available);

    let available_count = u32::try_from(jobs.iter().filter(|j| j.available).count()).unwrap_or(0);
    let locked_count = u32::try_from(jobs.len())
        .unwrap_or(0)
        .saturating_sub(available_count);
    let recent: Vec<JobLogView> = save
        .job_log
        .iter()
        .rev()
        .map(|entry| JobLogView {
            id: entry.id,
            crime_id: entry.crime_id.clone(),
            title: entry.title.clone(),
            success: entry.success,
            arrested: entry.arrested,
            head: if entry.success {
                "Success".to_owned()
            } else if entry.arrested {
                "Arrested".to_owned()
            } else {
                "Failed".to_owned()
            },
            cash_delta_display: signed_cents(entry.cash_delta_cents),
            time_label: format_ago(tick, entry.at_tick),
        })
        .collect();
    let summary = if available_count == 0 {
        "No job is open to you right now. Check the requirements on each job.".to_owned()
    } else if available_count == 1 {
        "1 job is open to you. Each attempt rolls against the rules engine.".to_owned()
    } else {
        format!(
            "{available_count} jobs are open to you. Each attempt rolls against the rules engine."
        )
    };

    Ok(JobsView {
        jobs,
        available_count,
        locked_count,
        summary,
        recent,
        jail_notice,
        lay_low_notice,
        cash_display: format_cents(cash),
        heat: save.character.heat,
        wanted_level: wanted_level(save.character.heat),
        energy: save.energy,
        energy_max,
        energy_display: format!("{} / {}", save.energy, energy_max),
    })
}

fn signed_cents(cents: i64) -> String {
    if cents > 0 {
        format!("+{}", format_cents(cents))
    } else if cents < 0 {
        format!("-{}", format_cents(-cents))
    } else {
        format_cents(0)
    }
}

fn format_ago(now_tick: u64, at_tick: u64) -> String {
    let diff = now_tick.saturating_sub(at_tick);
    if diff == 0 {
        "just now".to_owned()
    } else {
        format!("{} ago", format_duration(diff * 60))
    }
}

// ---------------------------------------------------------------------------
// Start a job
// ---------------------------------------------------------------------------

/// Start one job: validate, resolve through the rules engine, post the ledger
/// entries, persist the world and return the real outcome.
pub fn start_job(data_dir: &Path, request: &StartJobRequest) -> Result<JobRunView, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let outcome = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        run_job(
            conn,
            &mut loaded_ref.save,
            request.crime_id.trim(),
            request.district_id.as_deref(),
            loaded_ref.load.advanced_ticks,
        )?
    };
    let mut outcome = outcome;
    let hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    outcome.state_hash = hash;
    let screen = ready_screen(&loaded)?;
    match screen {
        JobsScreen::Ready {
            dashboard,
            load,
            jobs,
        } => Ok(JobRunView {
            outcome,
            dashboard,
            load,
            jobs,
        }),
        JobsScreen::NeedsWorld => Err(WorldError::NoWorld.into()),
    }
}

/// Validate and run one job against `save`, posting to the save ledger and the
/// SQLite mirror through `conn`.
pub(crate) fn run_job(
    conn: &Connection,
    save: &mut WorldSave,
    crime_id: &str,
    requested_district: Option<&str>,
    _advanced_ticks: u64,
) -> Result<JobOutcomeView, AppError> {
    let pack = seed_pack();
    let def = pack
        .crimes
        .iter()
        .find(|c| c.id == crime_id)
        .ok_or_else(|| WorldError::Content(format!("unknown job: {crime_id}")))?;
    let tick = save.tick;
    let now_ms = save.now_ms;
    if save.character.jail_until_tick > tick {
        return Err(AppError::World(WorldError::Plain(format!(
            "You are in jail for {}. You cannot start a job until you are released.",
            format_duration((save.character.jail_until_tick - tick) * 60)
        ))));
    }
    if crate::police::is_laying_low(save, tick) {
        return Err(AppError::World(WorldError::Plain(format!(
            "You are laying low until Day {}. Crimes are blocked until then.",
            me_core::time::day_of(Tick::from_ticks(save.lay_low_until_tick)) + 1
        ))));
    }
    let rank = CriminalRank::from_xp(save.character.xp);
    let Some(tier) = CrimeTier::from_number(def.tier) else {
        return Err(WorldError::Content(format!("bad crime tier: {}", def.tier)).into());
    };
    if !can_attempt_crime(rank, tier) {
        return Err(AppError::World(WorldError::Plain(format!(
            "Your rank ({}) is too low for {}.",
            rank_display(rank),
            def.name
        ))));
    }
    if def.tier >= 3 && save.notoriety < me_content::catalogue::NOTORIETY_TIER3_MIN {
        return Err(AppError::World(WorldError::Plain(format!(
            "{} is a tier 3 crime and needs notoriety {} (you have {}). Heat, arrests and wars raise notoriety.",
            def.name,
            me_content::catalogue::NOTORIETY_TIER3_MIN,
            save.notoriety
        ))));
    }
    if let Some(ready) = save.crime_cooldowns.get(&def.id)
        && *ready > tick
    {
        return Err(AppError::World(WorldError::Plain(format!(
            "{} is on cooldown. Ready in {}.",
            def.name,
            format_duration((*ready - tick) * 60)
        ))));
    }
    let (districts, selected) = allowed_districts(save, &pack, def, requested_district);
    let Some(district_id) = selected else {
        let reason = if requested_district.is_some() {
            "That district is not valid for this job."
        } else {
            "No district in this city allows this job."
        };
        return Err(AppError::World(WorldError::Plain(reason.to_owned())));
    };
    let district_name = districts
        .iter()
        .find(|d| d.id == district_id)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| district_id.clone());

    if let Some(skill_id) = def.required_skill.as_deref() {
        let have = skill_rank_for(save, skill_id);
        if have < 1 {
            let skill_label = pack
                .skills
                .iter()
                .find(|skill| skill.id == skill_id)
                .map(|skill| skill.name.clone())
                .unwrap_or_else(|| skill_id.to_owned());
            return Err(AppError::World(WorldError::Plain(format!(
                "{} needs the {skill_label} skill at rank 1. Train it on the Crew screen (you have {have}).",
                def.name
            ))));
        }
    }
    let (crew_helpers, _) = crew_for_job(save, &def.id);
    if crew_helpers < u32::from(def.min_crew) {
        let reason = if save.character.loyalty_bps < LOW_LOYALTY_BPS && !save.helpers.is_empty() {
            "Low crew loyalty: a helper refused the order. Pay wages and win to rebuild loyalty."
        } else {
            "Hire and assign a helper on the Crew screen"
        };
        return Err(AppError::World(WorldError::Plain(format!(
            "{} needs {} helper(s) assigned to it. {reason} (you have {} assigned).",
            def.name, def.min_crew, crew_helpers
        ))));
    }

    let wallet = save.character.cash_account.clone();
    let cash_before = balance_or_zero(&save.ledger, &wallet);
    if cash_before < def.cash_cost_cents {
        return Err(AppError::World(WorldError::Plain(format!(
            "{} needs {} upfront. You have {}.",
            def.name,
            format_cents(def.cash_cost_cents),
            format_cents(cash_before)
        ))));
    }
    if save.energy < def.energy_cost {
        return Err(AppError::World(WorldError::Plain(format!(
            "{} needs {} energy. You have {} of {}. Energy returns +1 every minute — collect income, give crew orders or plan a move while it refills.",
            def.name,
            def.energy_cost,
            save.energy,
            crate::campaign::energy_max(save)
        ))));
    }

    // Energy is spent whether the job succeeds or fails.
    save.energy = save.energy.saturating_sub(def.energy_cost);
    let low_loyalty = save.character.loyalty_bps < LOW_LOYALTY_BPS && !save.helpers.is_empty();

    let check = check_for(save, def)?;
    let attempt = save.job_counter.saturating_add(1);
    save.job_counter = attempt;
    let entity = format!("{}:{tick}:{attempt}", def.id);
    let mut rng = RngStream::keyed(save.seed, Tick::from_ticks(tick), RngDomain::Crime, &entity);
    let resolution = resolve_crime(&check, &mut rng)
        .map_err(|error| WorldError::Content(format!("resolve crime: {error}")))?;
    let success = resolution.success;

    // Upfront cost leaves the wallet for good, whatever the result.
    let mut ledger_tx_id: Option<String> = None;
    let mut ledger_memo: Option<String> = None;
    if def.cash_cost_cents > 0 {
        let tx_id = format!("job-{attempt}-cost");
        let memo = format!("Job cost: {}", def.name);
        post_transfer(
            &mut save.ledger,
            conn,
            &TransferRequest {
                tx_id: &tx_id,
                key: &tx_id,
                from: &wallet,
                to: SINK_ACCOUNT,
                cents: def.cash_cost_cents,
                kind: "job_cost",
                memo: &memo,
                tick,
                created_utc_ms: now_ms,
                actor_id: &save.character.id,
            },
        )?;
        ledger_tx_id = Some(tx_id);
        ledger_memo = Some(memo);
    }

    let mut heat_gain = if success {
        def.heat_gain
    } else {
        def.heat_gain / 2
    };
    if low_loyalty {
        heat_gain = heat_gain.saturating_add(2);
    }
    let heat_before = save.character.heat;
    let heat_after = add_heat(heat_before, heat_gain, 0)
        .map_err(|error| WorldError::Content(format!("heat: {error}")))?;
    save.character.heat = heat_after;
    // District heat and notoriety follow the crime.
    crate::police::add_district_heat(
        save,
        &district_id,
        heat_gain.saturating_mul(me_content::catalogue::DISTRICT_HEAT_CRIME_MULTIPLIER),
        tick,
    );
    crate::police::add_notoriety(save, (heat_gain / 25).max(1));

    let mut reward_cents = 0i64;
    let mut xp_gained = 0u64;
    let mut jailed_until_tick: Option<u64> = None;
    let mut jail_display: Option<String> = None;
    let xp_before = save.character.xp;
    let rank_before = CriminalRank::from_xp(xp_before);

    if success {
        let mut reward_rng = RngStream::keyed(
            save.seed,
            Tick::from_ticks(tick),
            RngDomain::CrimeReward,
            &entity,
        );
        let reward = roll_reward_cents(
            MoneyCents::from_cents(def.reward_cash_min_cents),
            MoneyCents::from_cents(def.reward_cash_max_cents),
            &mut reward_rng,
        )
        .map_err(|error| WorldError::Content(format!("reward: {error}")))?;
        reward_cents = reward.cents();
        let (contract_id, _) = daily_contract(save);
        let contract_bonus = if def.id == contract_id {
            reward_cents = reward_cents.saturating_mul(12_500) / 10_000;
            true
        } else {
            false
        };
        let _ = contract_bonus;
        ensure_income_source(&mut save.ledger, conn)?;
        let tx_id = format!("job-{attempt}-reward");
        let memo = format!("Job reward: {}", def.name);
        post_transfer(
            &mut save.ledger,
            conn,
            &TransferRequest {
                tx_id: &tx_id,
                key: &tx_id,
                from: crate::ledger_ops::INCOME_SOURCE,
                to: &wallet,
                cents: reward_cents,
                kind: "job_reward",
                memo: &memo,
                tick,
                created_utc_ms: now_ms,
                actor_id: &save.character.id,
            },
        )?;
        ledger_tx_id = Some(tx_id);
        ledger_memo = Some(memo);
        xp_gained = u64::from(def.reward_xp);
        save.character.xp = save.character.xp.saturating_add(xp_gained);
        save.crimes_done = save.crimes_done.saturating_add(1);
    } else {
        save.crimes_failed = save.crimes_failed.saturating_add(1);
        // Arrest roll on a failed job, keyed separately from the outcome roll.
        let mut arrest_rng = RngStream::keyed(
            save.seed,
            Tick::from_ticks(tick),
            RngDomain::Crime,
            &format!("{entity}:arrest"),
        );
        let wanted = wanted_level(heat_after);
        let arrest_chance = me_core::BasisPoints::from_bps(def.arrest_chance_bps.clamp(0, 10_000));
        if arrest_rng.chance(arrest_chance) {
            let base_ticks = jail_ticks_for(def.evidence_points, wanted)
                .map_err(|error| WorldError::Content(format!("jail term: {error}")))?;
            let softened = crate::police::lawyer_active(save, tick);
            let jail_ticks = if softened {
                let days = base_ticks.div_ceil(me_core::time::TICKS_PER_DAY).max(1);
                days.div_ceil(2).max(1) * me_core::time::TICKS_PER_DAY
            } else {
                base_ticks
            };
            let until = tick.saturating_add(jail_ticks);
            save.character.jail_until_tick = until;
            save.arrests = save.arrests.saturating_add(1);
            let jail_days =
                u32::try_from(jail_ticks.div_ceil(me_core::time::TICKS_PER_DAY)).unwrap_or(1);
            crate::police::note_crime_arrest(
                save,
                &district_id,
                &district_name,
                &def.name,
                jail_days,
                softened,
            );
            jailed_until_tick = Some(until);
            jail_display = Some(format_duration(jail_ticks * 60));
        }
    }

    if success {
        crate::world::adjust_respect(save, i64::from(def.tier));
        crate::world::adjust_loyalty(save, 100);
    } else {
        crate::world::adjust_loyalty(
            save,
            if jailed_until_tick.is_some() {
                -500
            } else {
                -150
            },
        );
    }
    if low_loyalty {
        push_activity(
            save,
            tick,
            "crew",
            "users",
            "crimson",
            "A crew member leaked to the police",
            &format!("Low loyalty added +2 heat during {}.", def.name),
        );
    }

    // Rank and level follow from XP.
    let rank_after = CriminalRank::from_xp(save.character.xp);
    save.character.rank_id = rank_after.id().to_owned();
    save.character.level = level_for_xp(save.character.xp);
    let rank_up = if rank_after != rank_before {
        Some(rank_display(rank_after))
    } else {
        None
    };

    // Cooldown: full length after success, half after a failure (rules rule).
    let cooldown_ticks = if success {
        def.cooldown_ticks
    } else {
        def.cooldown_ticks / 2
    };
    if cooldown_ticks > 0 {
        let ready_at = tick.saturating_add(u64::from(cooldown_ticks));
        save.crime_cooldowns.insert(def.id.clone(), ready_at);
        conn.execute(
            "INSERT INTO crime_cooldowns (character_id, crime_id, ready_at_tick)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(character_id, crime_id) DO UPDATE SET ready_at_tick = excluded.ready_at_tick",
            rusqlite::params![
                save.character.id,
                def.id,
                i64::try_from(ready_at).unwrap_or(i64::MAX)
            ],
        )
        .map_err(me_store::StoreError::from)?;
    }

    let cash_after = balance_or_zero(&save.ledger, &wallet);
    let cash_delta_cents = cash_after - cash_before;
    let arrested = jailed_until_tick.is_some();

    // Notifications, activity and the job log.
    let notification_title = if success {
        format!("Job complete: {}", def.name)
    } else if arrested {
        format!("Arrested: {}", def.name)
    } else {
        format!("Job failed: {}", def.name)
    };
    push_notification(
        save,
        conn,
        tick,
        &format!("job-{attempt}"),
        "crime",
        &notification_title,
    )?;

    let headline = if success {
        "Job complete".to_owned()
    } else if arrested {
        "Arrested".to_owned()
    } else {
        "Job failed".to_owned()
    };
    let result = if success {
        "success"
    } else if arrested {
        "arrested"
    } else {
        "failed"
    };
    let detail = if success {
        format!(
            "{} paid {}. +{} XP, +{} heat. The money is in your wallet.",
            def.name,
            format_cents(reward_cents),
            xp_gained,
            heat_gain
        )
    } else if arrested {
        format!(
            "{} went wrong and the police arrested you.{} Heat +{}. You are in jail for {}.",
            def.name,
            if def.cash_cost_cents > 0 {
                " The upfront cost was lost."
            } else {
                ""
            },
            heat_gain,
            jail_display.clone().unwrap_or_default()
        )
    } else {
        format!(
            "{} went wrong. No payout.{} Heat +{}.",
            def.name,
            if def.cash_cost_cents > 0 {
                " The upfront cost was lost."
            } else {
                ""
            },
            heat_gain
        )
    };

    push_activity(
        save,
        tick,
        "crime",
        if success { "dollar" } else { "shield" },
        if success {
            "green"
        } else if arrested {
            "police"
        } else {
            "crimson"
        },
        &format!("{}: {}", headline, def.name),
        &format!(
            "{}{}",
            if reward_cents > 0 {
                format!("Earned {}. ", format_cents(reward_cents))
            } else {
                String::new()
            },
            if xp_gained > 0 {
                format!("Heat +{heat_gain}, +{xp_gained} XP.")
            } else {
                format!("Heat +{heat_gain}.")
            }
        ),
    );

    save.job_log.push(JobLogSave {
        id: attempt,
        crime_id: def.id.clone(),
        title: def.name.clone(),
        success,
        arrested,
        cash_delta_cents,
        at_tick: tick,
    });
    if save.job_log.len() > JOB_LOG_KEEP {
        let extra = save.job_log.len() - JOB_LOG_KEEP;
        save.job_log.drain(0..extra);
    }

    // Database mirror: character, record, crime op.
    conn.execute(
        "UPDATE characters SET xp = ?1, level = ?2, rank_id = ?3, jail_until_tick = ?4, updated_tick = ?5 WHERE id = ?6",
        rusqlite::params![
            i64::try_from(save.character.xp).unwrap_or(i64::MAX),
            i64::from(save.character.level),
            save.character.rank_id,
            if save.character.jail_until_tick > 0 {
                Some(i64::try_from(save.character.jail_until_tick).unwrap_or(i64::MAX))
            } else {
                None
            },
            i64::try_from(tick).unwrap_or(i64::MAX),
            save.character.id,
        ],
    )
    .map_err(me_store::StoreError::from)?;
    let existing = me_store::repo::players::get_record(conn, &save.character.id)?;
    me_store::repo::players::upsert_record(
        conn,
        &save.character.id,
        &me_store::repo::players::RecordRow {
            crimes_done: if success {
                existing.crimes_done + 1
            } else {
                existing.crimes_done
            },
            crimes_failed: if success {
                existing.crimes_failed
            } else {
                existing.crimes_failed + 1
            },
            money_earned: existing.money_earned + reward_cents,
            money_lost: existing.money_lost + def.cash_cost_cents,
            wars_won: existing.wars_won,
            wars_lost: existing.wars_lost,
            arrests: existing.arrests + i64::from(arrested),
            elections_won: existing.elections_won,
        },
    )?;
    let outcome_json = serde_json::json!({
        "success": success,
        "arrested": arrested,
        "rewardCents": reward_cents,
        "costCents": def.cash_cost_cents,
        "heatAdded": heat_gain,
        "roll": resolution.roll,
        "chanceBps": resolution.chance_bps,
    })
    .to_string();
    conn.execute(
        "INSERT OR REPLACE INTO crime_ops (
            id, character_id, crime_id, org_id, district_id, status, started_tick, ends_tick,
            resolve_at_ms, cost_cents, energy_spent, success, outcome_json, heat_added
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        rusqlite::params![
            format!("job-{attempt}"),
            save.character.id,
            def.id,
            save.organization.as_ref().map(|org| org.id.clone()),
            district_id,
            if success { "resolved" } else { "failed" },
            i64::try_from(tick).unwrap_or(i64::MAX),
            i64::try_from(now_ms).unwrap_or(i64::MAX),
            def.cash_cost_cents,
            i64::from(def.energy_cost),
            i64::from(success),
            outcome_json,
            i64::from(heat_gain),
        ],
    )
    .map_err(me_store::StoreError::from)?;

    Ok(JobOutcomeView {
        crime_id: def.id.clone(),
        title: def.name.clone(),
        district_name,
        success,
        arrested,
        result: result.to_owned(),
        headline,
        detail,
        cash_delta_cents,
        cash_delta_display: signed_cents(cash_delta_cents),
        cash_before_display: format_cents(cash_before),
        cash_after_display: format_cents(cash_after),
        reward_cents,
        cost_cents: def.cash_cost_cents,
        ledger_tx_id,
        ledger_memo,
        roll: resolution.roll,
        chance_bps: resolution.chance_bps,
        heat_added: heat_gain,
        heat_after,
        energy_cost: def.energy_cost,
        energy_after: save.energy,
        wanted_level_after: wanted_level(heat_after),
        xp_gained,
        xp_after: save.character.xp,
        rank_after: rank_display(rank_after),
        rank_up,
        jailed_until_tick,
        jail_display,
        notification_title: Some(notification_title),
        state_hash: String::new(),
    })
}
