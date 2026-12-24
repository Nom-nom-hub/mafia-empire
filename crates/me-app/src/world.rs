//! Solo world lifecycle and the dashboard read model.
//!
//! A solo world is one SQLite file (`<data_dir>/worlds/solo.db`). Its live
//! state is a canonical `WorldSave` stored as the versioned save `current`,
//! hashed with BLAKE3 and mirrored into `world_meta`. Backups live in
//! `<data_dir>/backups/solo/`. Loading tries the main save first, then the
//! newest valid backup, and finally returns a plain error if nothing loads.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use me_content::catalogue::{ADJACENCY_OPPORTUNITY_BONUS_BPS, ADJACENCY_OPPORTUNITY_BONUS_CAP_BPS};
use me_content::kinds::{
    AiOrgTemplateDef, BusinessDef, BusinessRoleEffect, DistrictDef, DistrictType, EventDef,
    OrgRankTemplateDef, RivalTemperament,
};
use me_content::seed_pack;
use me_core::business::{BusinessIncomeInput, BusinessStatus, compute_business_income};
use me_core::character::{
    ALL_ATTRIBUTES, ALL_BACKGROUNDS, Attribute, Background, MAX_ATTRIBUTE, MIN_ATTRIBUTE,
    STARTING_ATTRIBUTE_SUM, attribute_points_for_level, level_for_xp, skill_points_for_level,
    xp_for_level,
};
use me_core::org::STARTING_LOYALTY;
use me_core::police::wanted_level;
use me_core::ranks::CriminalRank;
use me_core::time::{TICK_MS, Tick, day_of, season_of, ticks_until_next_day, week_of};
use me_core::{Ledger, MoneyCents, hash_bytes, hash_canonical};
use me_store::repo::assets::{
    DistrictRow, NewBusiness, NewProperty, insert_business, insert_property, upsert_district,
};
use me_store::repo::ledger::{Direction, NewPosting, NewTransaction, open_account, post};
use me_store::repo::orgs::{NewOrganization, add_member, insert_organization, set_rank};
use me_store::repo::players::{
    NewCharacter, NewPlayer, RecordRow, insert_character, insert_player, set_attribute,
    upsert_record,
};
use me_store::repo::sim::{
    NewNotification, NewSnapshot, NewWorldEvent, insert_notification, insert_snapshot,
    insert_world_event,
};
use me_store::{
    SAVE_FORMAT_VERSION, SAVE_MAGIC, SCHEMA_VERSION, SaveEnvelope, StoreError, WorldStore,
    read_backup_snapshot, verify_database,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ledger_ops::{
    INCOME_SOURCE, balance_or_zero, business_pending_account, persist_world,
    property_pending_account,
};
use crate::proof::{AppError, AppInfo, app_info};
use crate::tick::{AdvanceInfo, advance_with_conn};

/// Save id of the live world state inside the world database.
pub const WORLD_SAVE_ID: &str = "current";
/// Payload shape version of `WorldSave`.
pub const WORLD_PAYLOAD_VERSION: u32 = 13;
/// Oldest payload shape this build can still open (upgraded on load).
pub const MIN_WORLD_PAYLOAD_VERSION: u32 = 2;
/// Starting wallet stake, in cents ($75,000.00). The starter front is bought
/// from it for 5,000,000 cents, leaving $25,000.00 in the wallet.
pub const STARTING_CASH_CENTS: i64 = 7_500_000;
/// Starting Empire Tokens (earned progression currency, never bought).
pub const STARTING_TOKENS: u32 = 10;
/// Tokens needed for the next progression reward.
pub const TOKENS_GOAL: u32 = 100;
/// Respect a new crew starts with.
pub const STARTING_RESPECT: i64 = 10;
/// Cost of the starter front (Corner Bar from the content pack), in cents.
pub const STARTER_FRONT_COST_CENTS: i64 = 5_000_000;
/// Cost of the crew's Chop Shop (content pack), in cents.
pub const CREW_FRONT_COST_CENTS: i64 = 3_000_000;
/// Cash the crew treasury is founded with, in cents.
pub const CREW_FOUNDING_CENTS: i64 = 4_000_000;
/// Starting XP so a new character is a made Associate of their own crew.
pub const STARTING_XP: u64 = 250;

pub(crate) const CITY_ID: &str = "vesper_bay";
pub(crate) const HOME_DISTRICT: &str = "lantern_quarter";
const RIVAL_DISTRICT: &str = "harbor_row";
const WALLET_SOURCE: &str = "source:mint";
pub(crate) const CITY_ACCOUNT: &str = "city:vesper_bay";

/// Portrait ids the engine accepts for a new character.
pub const PORTRAITS: [(&str, &str); 4] = [
    ("boss", "The Boss"),
    ("consigliere", "The Consigliere"),
    ("enforcer", "The Enforcer"),
    ("fixer", "The Fixer"),
];

const ATTRIBUTE_DESCRIPTIONS: [(&str, &str); 9] = [
    ("strength", "Raw force in a fight or a shakedown."),
    ("agility", "Speed, balance and a clean getaway."),
    ("endurance", "Toughness under pressure and long jobs."),
    ("intellect", "Planning, forgery and reading the angles."),
    ("cunning", "Tricks, leverage and staying one step ahead."),
    ("charisma", "Persuasion, charm and holding a room."),
    (
        "connections",
        "Who owes you a favour and who takes your call.",
    ),
    ("nerve", "Calm hands when the plan falls apart."),
    ("streetwise", "Knowing the block, the people and the price."),
];

const BACKGROUND_DESCRIPTIONS: [(&str, &str); 5] = [
    (
        "street_kid",
        "Raised on the block. Quick hands, sharp eyes.",
    ),
    ("bookkeeper", "Numbers first. Clean books hide dirty money."),
    ("enforcer", "A heavy fist and a short temper."),
    (
        "fixer",
        "Friends in every room and a favour for every door.",
    ),
    ("heir", "Old money, older names, a seat already waiting."),
];

/// Everything needed to open a new solo world from the persistence layer.
#[derive(Debug, Error)]
pub enum WorldError {
    #[error("please enter a name with 2 to 24 letters, digits, spaces, apostrophes or hyphens")]
    BadName(&'static str),
    #[error("choose one of the listed portraits")]
    BadPortrait,
    #[error("unknown background '{0}'")]
    BadBackground(String),
    #[error("attribute '{0}' is unknown or listed twice")]
    BadAttribute(String),
    #[error("every attribute must be between {MIN_ATTRIBUTE} and {MAX_ATTRIBUTE}")]
    AttributeRange,
    #[error("attribute points must add up to exactly {STARTING_ATTRIBUTE_SUM}")]
    AttributeBudget,
    #[error("this world already exists. Load it instead of creating a new one.")]
    WorldExists,
    #[error("no world is loaded yet. Create your solo world first.")]
    NoWorld,
    #[error("{0}")]
    Plain(String),
    #[error("the content pack is incomplete: {0}")]
    Content(String),
}

/// Result stored in `world_meta` and returned to the player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadInfo {
    /// `main` or `backup`.
    pub source: String,
    /// Plain sentence about where the world came from.
    pub label: String,
    /// True when the main save failed and a backup was used.
    pub used_backup: bool,
    /// File name of the backup that was used, if any.
    pub backup_name: Option<String>,
    /// BLAKE3 hash of the loaded world state.
    pub state_hash: String,
    /// Ticks processed during this load's catch-up to the real clock.
    pub advanced_ticks: u64,
    /// True when the 8 hour offline cap stopped the catch-up.
    pub offline_capped: bool,
    /// Ticks dropped by the offline cap.
    pub skipped_ticks: u64,
    /// Plain sentence about the catch-up when there is something to say.
    pub catch_up_label: Option<String>,
}

// ---------------------------------------------------------------------------
// Canonical world state (the save payload)
// ---------------------------------------------------------------------------

/// Complete solo world state. This is the canonical snapshot: it is stored as
/// the save payload and hashed with BLAKE3 (`hash_canonical`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldSave {
    pub payload_version: u32,
    pub world_id: String,
    pub world_name: String,
    pub mode: String,
    pub seed: u64,
    pub rules_version: u32,
    pub content_version: String,
    pub content_hash: String,
    pub created_utc_ms: u64,
    pub tick: u64,
    pub now_ms: u64,
    pub max_seen_ms: u64,
    pub player: PlayerSave,
    pub character: CharacterSave,
    pub ledger: Ledger,
    pub organization: Option<OrganizationSave>,
    pub businesses: Vec<BusinessSave>,
    pub properties: Vec<PropertySave>,
    pub districts: Vec<DistrictSave>,
    pub ai_organizations: Vec<AiOrganizationSave>,
    pub events: Vec<WorldEventSave>,
    pub activity: Vec<ActivitySave>,
    pub notifications: Vec<NotificationSave>,
    pub weather: WeatherSave,
    pub next_activity_number: u32,
    /// Counter for job attempts; keys the deterministic job rolls.
    #[serde(default)]
    pub job_counter: u64,
    /// Crime definition id -> tick when the cooldown ends.
    #[serde(default)]
    pub crime_cooldowns: BTreeMap<String, u64>,
    /// Most recent job attempts, newest last.
    #[serde(default)]
    pub job_log: Vec<JobLogSave>,
    /// Jobs completed successfully.
    #[serde(default)]
    pub crimes_done: u32,
    /// Jobs that failed.
    #[serde(default)]
    pub crimes_failed: u32,
    /// Times the police jailed the character after a failed job.
    #[serde(default)]
    pub arrests: u32,
    /// Skill id -> rank (1..=max rank); a missing id is untrained.
    #[serde(default)]
    pub skills: BTreeMap<String, u8>,
    /// Hired crew helpers, oldest first.
    #[serde(default)]
    pub helpers: Vec<HelperSave>,
    /// Counter for helper ids and names.
    #[serde(default)]
    pub helper_counter: u64,
    /// Counter for bought property ids.
    #[serde(default)]
    pub property_counter: u64,
    /// Business id -> total staff currently hired (mirrors the role map).
    #[serde(default)]
    pub business_staff: BTreeMap<String, u32>,
    /// Counter for bought business ids.
    #[serde(default)]
    pub business_counter: u64,
    /// Business id -> role id -> staff currently hired in that role.
    #[serde(default)]
    pub business_role_staff: BTreeMap<String, BTreeMap<String, u32>>,
    /// Counter for staff hires; keys unique hire ledger entries.
    #[serde(default)]
    pub business_hire_counter: u64,
    /// Property id -> active lease contract.
    #[serde(default)]
    pub property_leases: BTreeMap<String, PropertyLeaseSave>,
    /// Claimed districts in claim order (oldest first).
    #[serde(default)]
    pub district_history: Vec<DistrictHistorySave>,
    /// Tick of the most recent district claim; one claim per tick.
    #[serde(default)]
    pub last_claim_tick: Option<u64>,
    /// Dynamic rival state, one entry per AI organization, in template order.
    #[serde(default)]
    pub rival_states: Vec<RivalStateSave>,
    /// Tick of the most recent rival claim; at most one rival claim per day.
    #[serde(default)]
    pub last_rival_claim_tick: Option<u64>,
    /// Player district id -> number of guard posts stationed there.
    #[serde(default)]
    pub guard_posts: BTreeMap<String, u32>,
    /// Raid attempts and outcomes, oldest first.
    #[serde(default)]
    pub raid_history: Vec<RaidHistorySave>,
    /// Tick of the most recent rival raid; at most one raid per day.
    #[serde(default)]
    pub last_rival_raid_tick: Option<u64>,
    /// Named guard officers, oldest first.
    #[serde(default)]
    pub guard_officers: Vec<GuardOfficerSave>,
    /// Counter for guard officer ids and deterministic names.
    #[serde(default)]
    pub guard_counter: u64,
    /// Per-rival war and peace state, in template order.
    #[serde(default)]
    pub war_states: Vec<RivalWarSave>,
    /// War record, oldest first.
    #[serde(default)]
    pub war_history: Vec<WarRecordSave>,
    /// Tick of the most recent player attack; at most one per day.
    #[serde(default)]
    pub last_player_raid_tick: Option<u64>,
    /// District id -> district heat (0..=1000), fed by crimes, raids and wars.
    #[serde(default)]
    pub district_heat: BTreeMap<String, u32>,
    /// Live police investigations, oldest first.
    #[serde(default)]
    pub investigations: Vec<InvestigationSave>,
    /// Recent police records and raid stories, oldest first.
    #[serde(default)]
    pub police_log: Vec<PoliceRecordSave>,
    /// Notoriety earned from heat, arrests and wars.
    #[serde(default)]
    pub notoriety: u32,
    /// Tick when a lay-low order ends, or 0.
    #[serde(default)]
    pub lay_low_until_tick: u64,
    /// Tick of the most recent lay-low order.
    #[serde(default)]
    pub last_lay_low_tick: Option<u64>,
    /// Tick of the most recent bribe.
    #[serde(default)]
    pub last_bribe_tick: Option<u64>,
    /// Tick when the lawyer retainer ends, or 0.
    #[serde(default)]
    pub lawyer_until_tick: u64,
    /// Tick of the most recent lawyer retainer payment.
    #[serde(default)]
    pub last_lawyer_tick: Option<u64>,
    /// Business id -> tick when a police shutdown ends.
    #[serde(default)]
    pub business_shutdowns: BTreeMap<String, u64>,
    /// Tick when the jail crew order ends, or 0.
    #[serde(default)]
    pub crew_running_until_tick: u64,
    /// Tick of the most recent jail lawyer motion.
    #[serde(default)]
    pub last_case_lawyer_tick: Option<u64>,
    /// Tick of the most recent fixer payment.
    #[serde(default)]
    pub last_fixer_tick: Option<u64>,
    /// End state of the current run, or None while the run is live.
    #[serde(default)]
    pub run_end: Option<crate::run::RunEndSave>,
    /// Consecutive days the player has held the win share.
    #[serde(default)]
    pub player_hold_days: u32,
    /// Rival id -> consecutive days the rival has held the win share.
    #[serde(default)]
    pub rival_hold_days: BTreeMap<String, u32>,
    /// Consecutive days with no businesses, no districts and low cash.
    #[serde(default)]
    pub collapse_days: u32,
    /// Days served in jail inside this run.
    #[serde(default)]
    pub jail_days_served: u32,
    /// Consecutive days without an arrest or jail time.
    #[serde(default)]
    pub clean_days: u32,
    /// Completed campaign milestones, oldest first.
    #[serde(default)]
    pub milestones: Vec<crate::run::MilestoneSave>,
    /// Finished runs kept on the profile, oldest first.
    #[serde(default)]
    pub legacy_runs: Vec<crate::run::LegacyRunSave>,
    /// Highest city control share reached in this run, in basis points.
    #[serde(default)]
    pub peak_city_control_bps: i32,
    /// Consecutive days the player has held the 90% stretch share.
    #[serde(default)]
    pub stretch_hold_days: u32,
    /// Milestone ids waiting to show a full-screen celebration card.
    #[serde(default)]
    pub pending_celebrations: Vec<String>,
    /// Current energy pool. One point returns every tick up to the maximum.
    #[serde(default = "crate::campaign::default_energy")]
    pub energy: u32,
    /// Owned Campaign Track perk ids, in purchase order.
    #[serde(default)]
    pub campaign_perks: Vec<String>,
    /// Active earned title from Campaign Tracks, if any.
    #[serde(default)]
    pub selected_title: Option<String>,
}

/// One live district police investigation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvestigationSave {
    pub id: String,
    pub district_id: String,
    pub district_name: String,
    /// `patrols`, `warrant` or `raid_squad`.
    pub stage: String,
    pub stage_started_tick: u64,
    /// Tick when the current stage ends and advances or raids.
    pub stage_ends_tick: u64,
    pub started_tick: u64,
    /// District heat at the time the investigation started.
    pub heat_at_start: u32,
    /// `patrol_captain`, `duty_magistrate` or `precinct_chief`.
    pub official_id: String,
}

/// One readable police record: investigation step, action or raid story.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoliceRecordSave {
    pub at_tick: u64,
    pub district_id: String,
    pub district_name: String,
    /// `investigation`, `raid`, `bribe`, `lay_low`, `lawyer`, `arrest`,
    /// `case_work`, `fixer`, `crew_order` or `release`.
    pub kind: String,
    pub title: String,
    pub message: String,
    pub outcome: String,
    pub cost_cents: i64,
    pub cost_label: String,
}

/// One rival's saved colour, preferred type, holdings and short stance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RivalStateSave {
    /// Matches `AiOrganizationSave.id`.
    pub rival_id: String,
    pub crest_color: String,
    /// `DistrictType` as snake_case text.
    pub preferred_district_type: String,
    /// Districts this rival holds, in map order.
    pub owned_district_ids: Vec<String>,
    /// Ticks of recent claims by the player against or beside this rival.
    pub player_claim_ticks: Vec<u64>,
    /// Tick when an active press ends, if any.
    pub pressed_until_tick: Option<u64>,
    /// `neutral`, `wary` or `hostile`; derived from claims and press.
    pub stance: String,
}

/// One recorded district control change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictHistorySave {
    pub district_id: String,
    pub at_tick: u64,
    pub from_controller_name: String,
    pub to_controller_name: String,
    pub cost_cents: i64,
}

/// One raid attempt recorded for the wars read model and the tick log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaidHistorySave {
    pub rival_id: String,
    pub rival_name: String,
    pub district_id: String,
    pub district_name: String,
    pub at_tick: u64,
    /// `repelled`, `held` or `lost`.
    pub outcome: String,
    pub attack_score: i32,
    pub defense_score: i32,
    pub crew_muscle: i32,
    pub rival_businesses: u32,
    pub rival_tiers: u32,
    pub player_businesses: u32,
    pub player_tiers: u32,
    pub guards: u32,
    /// Plain sentence that explains how the scores were made.
    pub reason: String,
}

/// One named guard officer hired by the player crew.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardOfficerSave {
    pub id: String,
    pub district_id: String,
    pub name: String,
    /// Training tier 1..=3.
    pub tier: u8,
    pub hired_at_tick: u64,
}

/// One rival's war and peace state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RivalWarSave {
    pub rival_id: String,
    pub war_declared: bool,
    pub declared_at_tick: Option<u64>,
    /// Tick when an accepted truce stops raids.
    pub truce_until_tick: Option<u64>,
    /// Tick before which another truce offer is refused.
    pub truce_cooldown_until_tick: Option<u64>,
    /// Tick before which another tribute demand is refused.
    pub tribute_cooldown_until_tick: Option<u64>,
    /// Tick until which a softened rival earns reduced income.
    pub income_penalty_until_tick: Option<u64>,
}

/// One entry in the readable war record: declaration, attack, counter-raid,
/// truce offer or tribute demand, with scores, cost and plain reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WarRecordSave {
    pub rival_id: String,
    pub rival_name: String,
    pub district_id: String,
    pub district_name: String,
    pub at_tick: u64,
    /// `player`, `rival` or `none`.
    pub attacker: String,
    /// `declared`, `attack`, `counter_raid`, `raid`, `truce` or `tribute`.
    pub kind: String,
    pub outcome: String,
    pub attack_score: i32,
    pub defense_score: i32,
    pub cost_cents: i64,
    pub cost_label: String,
    pub reason: String,
}

/// One active property lease. Rent posts to the property holding account at
/// each day boundary until `ends_tick`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyLeaseSave {
    pub property_id: String,
    pub rent_cents_per_day: i64,
    pub started_tick: u64,
    pub ends_tick: u64,
}

/// One hired crew helper. Skill rank trains over time (tick pipeline) or with
/// pay (`train_helper`). `assigned_crime` names the job the helper works on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperSave {
    pub id: String,
    pub def_id: String,
    pub name: String,
    pub role: String,
    pub skill_id: String,
    pub skill_rank: u8,
    pub training_ticks: u32,
    pub assigned_crime: Option<String>,
    pub hired_tick: u64,
}

/// One finished job attempt, kept for the job log on screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobLogSave {
    pub id: u64,
    pub crime_id: String,
    pub title: String,
    pub success: bool,
    pub arrested: bool,
    /// Net cash change: reward minus upfront cost, in cents.
    pub cash_delta_cents: i64,
    pub at_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSave {
    pub player_id: String,
    pub display_name: String,
    pub role: String,
    pub joined_utc_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterSave {
    pub id: String,
    pub name: String,
    pub background: String,
    pub portrait_id: String,
    pub rank_id: String,
    pub xp: u64,
    pub level: u32,
    /// Attribute id -> value, in fixed `ALL_ATTRIBUTES` order.
    pub attributes: BTreeMap<String, u8>,
    pub reputation: i32,
    pub tokens: u32,
    pub loyalty_bps: i32,
    pub heat: u32,
    pub jail_until_tick: u64,
    pub cash_account: String,
    pub bank_account: String,
    pub city_id: String,
    pub district_id: String,
    pub created_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationSave {
    pub id: String,
    pub name: String,
    pub tag: String,
    pub respect: i64,
    pub home_district_id: String,
    pub crest_id: String,
    pub members: Vec<OrgMemberSave>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrgMemberSave {
    pub name: String,
    pub rank_name: String,
    pub leader: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BusinessSave {
    pub id: String,
    pub def_id: String,
    pub name: String,
    /// `character` or `org`.
    pub owner_type: String,
    pub owner_id: String,
    pub district_id: String,
    pub tier: u8,
    pub status: String,
    pub purchase_cents: i64,
    pub net_cents_per_day: i64,
    pub acquired_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertySave {
    pub id: String,
    pub def_id: String,
    pub name: String,
    pub owner_type: String,
    pub owner_id: String,
    pub district_id: String,
    pub status: String,
    pub purchase_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictSave {
    pub district_id: String,
    pub name: String,
    pub city_id: String,
    /// `org` (player crew), `ai` (rival crew) or `none`.
    pub controller_type: String,
    pub controller_org_id: Option<String>,
    pub controller_name: String,
    /// Control the controller holds, in basis points.
    pub control_bps: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiOrganizationSave {
    pub id: String,
    pub template_id: String,
    pub name: String,
    pub personality: String,
    pub home_city_id: String,
    pub leader_name: String,
    pub treasury_cents: i64,
    pub businesses_owned: u32,
    pub districts_controlled: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldEventSave {
    pub id: u32,
    pub def_id: String,
    pub name: String,
    pub description: String,
    pub scope: String,
    /// `crimson` or `gold`.
    pub style: String,
    pub thumbnail_id: String,
    pub started_tick: u64,
    pub ends_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivitySave {
    pub id: u32,
    pub kind: String,
    pub icon: String,
    pub accent: String,
    pub title: String,
    pub detail: String,
    pub at_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationSave {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub read: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherSave {
    pub code: String,
    pub label: String,
    pub temp_c: i32,
}

// ---------------------------------------------------------------------------
// Dashboard DTO (one call per screen)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DashboardState {
    NeedsWorld {
        creation: CreationOptions,
    },
    Ready {
        dashboard: Box<DashboardView>,
        load: LoadInfo,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreationOptions {
    pub world_name: String,
    pub city_name: String,
    pub attribute_budget: u32,
    pub attribute_min: u8,
    pub attribute_max: u8,
    pub attributes: Vec<AttributeOption>,
    pub backgrounds: Vec<BackgroundOption>,
    pub portraits: Vec<PortraitOption>,
    pub starting_cash_cents: i64,
    pub starting_cash_display: String,
    pub starting_tokens: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttributeOption {
    pub id: String,
    pub label: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundOption {
    pub id: String,
    pub label: String,
    pub description: String,
    pub preset: Vec<AttributeValue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttributeValue {
    pub attribute: String,
    pub value: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortraitOption {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWorldRequest {
    pub player_name: String,
    pub character_name: String,
    pub background: String,
    pub portrait_id: String,
    pub attributes: Vec<AttributeValue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardView {
    pub world: WorldView,
    pub player: PlayerView,
    pub character: CharacterView,
    pub resources: ResourcesView,
    pub progression: ProgressionView,
    pub organization: Option<OrganizationView>,
    pub businesses: Vec<BusinessView>,
    pub properties: Vec<PropertyView>,
    pub counts: CountsView,
    pub territory: TerritoryView,
    pub police: crate::police::PoliceView,
    pub run: crate::run::RunView,
    pub events: Vec<EventView>,
    pub activity: Vec<ActivityView>,
    pub stats: Vec<StatView>,
    pub chat: ChatView,
    pub notifications: NotificationsView,
    pub next_moves: Vec<crate::next_moves::NextMoveView>,
    pub return_hooks: Vec<crate::next_moves::ReturnHookView>,
    pub campaign_tracks: Vec<crate::campaign::CampaignTrackView>,
    pub loyalty_panel: crate::next_moves::LoyaltyPanelView,
    pub respect_panel: crate::next_moves::RespectPanelView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldView {
    pub id: String,
    pub name: String,
    pub mode: String,
    pub city_id: String,
    pub city_name: String,
    pub district_name: String,
    pub tick: u64,
    pub now_ms: u64,
    pub day: u64,
    pub week: u64,
    pub season: u64,
    pub season_label: String,
    /// Seconds from the saved world time to the next world tick.
    pub next_tick_seconds: u64,
    /// Seconds from the saved world time to the next world day.
    pub next_day_seconds: u64,
    pub weather: WeatherView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherView {
    pub code: String,
    pub label: String,
    pub temp_c: i32,
    pub display: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    pub id: String,
    pub display_name: String,
    pub role: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterView {
    pub id: String,
    pub name: String,
    pub background: String,
    pub background_label: String,
    pub portrait_id: String,
    pub rank_id: String,
    pub rank_name: String,
    pub rank_index: u8,
    pub next_rank_name: Option<String>,
    pub title: Option<String>,
    pub xp: u64,
    pub xp_for_next_rank: Option<u64>,
    pub level: u32,
    pub xp_for_next_level: u64,
    pub xp_progress_bps: i32,
    pub attribute_points: u32,
    pub skill_points: u32,
    pub reputation: i32,
    pub loyalty_bps: i32,
    pub heat: u32,
    pub wanted_level: u8,
    pub jailed: bool,
    pub jail_remaining_display: Option<String>,
    pub home_district: String,
    pub attributes: Vec<AttributeView>,
    /// The five profile rows: Reputation, Respect, Money, Rank, Crew.
    pub profile_rows: Vec<StatView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttributeView {
    pub id: String,
    pub label: String,
    pub value: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourcesView {
    pub cash_cents: i64,
    pub cash_display: String,
    pub cash_per_hour_cents: i64,
    pub cash_per_hour_display: String,
    pub tokens: u32,
    pub tokens_display: String,
    pub respect: i64,
    pub respect_display: String,
    pub loyalty_bps: i32,
    pub loyalty_display: String,
    pub energy: u32,
    pub energy_max: u32,
    pub energy_display: String,
    pub energy_regen_display: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressionView {
    pub title: String,
    pub blurb: String,
    pub tokens: u32,
    pub tokens_goal: u32,
    pub tokens_display: String,
    pub tokens_progress_bps: i32,
    pub xp: u64,
    pub xp_next_rank: Option<u64>,
    pub xp_display: String,
    pub xp_progress_bps: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationView {
    pub id: String,
    pub name: String,
    pub tag: String,
    pub member_count: u32,
    pub respect: i64,
    pub leader_name: String,
    pub crest_id: String,
    pub home_district: String,
    pub members: Vec<MemberView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberView {
    pub name: String,
    pub rank_name: String,
    pub leader: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BusinessView {
    pub id: String,
    pub def_id: String,
    pub name: String,
    pub district_name: String,
    pub owner_label: String,
    pub tier: u8,
    pub status: String,
    pub status_label: String,
    pub active: bool,
    pub income_per_day_cents: i64,
    pub income_per_day_display: String,
    pub income_per_hour_display: String,
    pub purchase_display: String,
    pub thumbnail_id: String,
    /// Daily income waiting in the holding account, in cents.
    pub pending_cents: i64,
    pub pending_display: String,
    /// True when there is income to collect through the ledger.
    pub can_collect: bool,
    /// Tick when a police shutdown ends, or null.
    #[serde(default)]
    pub police_shutdown_until_tick: Option<u64>,
    /// Plain police shutdown label, or null.
    #[serde(default)]
    pub police_shutdown_label: Option<String>,
}

/// One owned property as shown on the Manage Business screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyView {
    pub id: String,
    pub def_id: String,
    pub name: String,
    pub description: String,
    pub district_name: String,
    pub owner_label: String,
    pub status_label: String,
    pub income_per_day_cents: i64,
    pub income_per_day_display: String,
    pub pending_cents: i64,
    pub pending_display: String,
    pub can_collect: bool,
    pub purchase_display: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CountsView {
    pub businesses: u32,
    pub properties: u32,
    pub crimes_done: u32,
    pub arrests: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerritoryView {
    pub share_bps: i32,
    pub share_display: String,
    pub controlled_districts: u32,
    pub total_districts: u32,
    pub summary: String,
    pub districts: Vec<DistrictView>,
    pub rivals: Vec<RivalView>,
    /// Player-controlled districts ranked by raid risk, highest first.
    pub exposure: Vec<ExposureView>,
    /// Recent war record, newest first.
    pub war_log: Vec<WarRecordView>,
}

/// One guard training tier offered for hire in a district.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardOptionView {
    pub tier: u8,
    pub tier_label: String,
    pub defense_bonus: i32,
    pub wage_cents: i64,
    pub wage_display: String,
    pub hire_cost_cents: i64,
    pub hire_cost_display: String,
}

/// One named guard officer shown in the district roster.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardOfficerView {
    pub id: String,
    pub name: String,
    pub tier: u8,
    pub tier_label: String,
    pub defense_bonus: i32,
    pub wage_cents: i64,
    pub wage_display: String,
    pub hired_at_tick: u64,
    pub hired_time_label: String,
}

/// One readable entry in the war record on the Wars screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WarRecordView {
    pub rival_id: String,
    pub rival_name: String,
    pub district_id: String,
    pub district_name: String,
    pub at_tick: u64,
    pub time_label: String,
    /// `player`, `rival` or `none`.
    pub attacker: String,
    pub attacker_label: String,
    pub kind: String,
    pub kind_label: String,
    pub outcome: String,
    pub outcome_label: String,
    pub attack_score: i32,
    pub defense_score: i32,
    pub cost_cents: i64,
    pub cost_display: String,
    pub reason: String,
}

/// One player district in the exposure ranking on Wars.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExposureView {
    pub district_id: String,
    pub district_name: String,
    pub guards: u32,
    pub max_guards: u32,
    pub guard_wage_display: String,
    pub defense_score: i32,
    pub risk_score: i32,
    /// `high`, `medium` or `low`.
    pub risk_level: String,
    pub risk_label: String,
    pub risk_detail: String,
    pub top_threat_rival_name: Option<String>,
    pub can_guard: bool,
    pub guard_block_reason: Option<String>,
}

/// One rival crew with colour, temperament, holdings, cash and stance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RivalView {
    pub id: String,
    pub template_id: String,
    pub name: String,
    pub crest_color: String,
    /// `aggressive`, `cautious`, `commercial` or `territorial`.
    pub temperament: String,
    pub temperament_label: String,
    pub preferred_district_type_label: String,
    pub treasury_cents: i64,
    pub treasury_display: String,
    pub owned_district_ids: Vec<String>,
    pub owned_district_names: Vec<String>,
    pub districts_held: u32,
    /// `neutral`, `wary` or `hostile`.
    pub stance: String,
    pub stance_label: String,
    pub stance_detail: String,
    pub pressed: bool,
    pub pressed_days_left: u32,
    pub claim_cadence_label: String,
    pub can_press: bool,
    pub press_block_reason: Option<String>,
    /// Operating businesses owned by this rival.
    pub businesses_owned: u32,
    /// Sum of upgrade tiers across this rival's businesses.
    pub business_tiers: u32,
    /// Short plain summary of the rival's businesses and tiers.
    pub businesses_summary: String,
    pub last_raid_tick: Option<u64>,
    pub last_raid_time_label: Option<String>,
    pub last_raid_outcome: Option<String>,
    pub last_raid_outcome_label: Option<String>,
    pub last_raid_district_name: Option<String>,
    pub last_raid_reason: Option<String>,
    /// True while war is declared on this rival (a truce pauses raids only).
    pub at_war: bool,
    /// `peace`, `war` or `truce`.
    pub war_state: String,
    pub war_state_label: String,
    pub war_declared_at_tick: Option<u64>,
    pub war_declared_time_label: Option<String>,
    pub truce_days_left: u32,
    pub truce_until_tick: Option<u64>,
    pub truce_cooldown_days_left: u32,
    pub tribute_cooldown_days_left: u32,
    pub income_penalty_label: Option<String>,
    pub next_action: String,
    pub can_declare_war: bool,
    pub declare_war_block_reason: Option<String>,
    pub declare_war_cost_cents: i64,
    pub declare_war_cost_display: String,
    pub can_offer_truce: bool,
    pub offer_truce_block_reason: Option<String>,
    pub truce_gift_cents: i64,
    pub truce_gift_display: String,
    pub truce_days: u32,
    pub can_demand_tribute: bool,
    pub demand_tribute_block_reason: Option<String>,
    pub tribute_amount_cents: i64,
    pub tribute_amount_display: String,
    /// Last player attack on this rival, newest first.
    pub last_attack_tick: Option<u64>,
    pub last_attack_time_label: Option<String>,
    pub last_attack_outcome: Option<String>,
    pub last_attack_outcome_label: Option<String>,
    pub last_attack_district_name: Option<String>,
    pub last_attack_reason: Option<String>,
    pub last_attack_cost_display: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictView {
    pub id: String,
    pub name: String,
    pub district_type_label: String,
    pub description: String,
    pub control_bps: i32,
    pub controller_name: String,
    pub controlled_by_player: bool,
    /// Rival organization id when a rival crew controls the district.
    pub controller_rival_id: Option<String>,
    /// Crest colour of the rival that controls the district, when any.
    pub controller_crest_color: Option<String>,
    pub claim_cost_cents: i64,
    pub claim_cost_display: String,
    pub city_share_bps: i32,
    pub city_share_display: String,
    pub opportunity_bps: i32,
    pub base_output_display: String,
    pub adjacent_names: Vec<String>,
    /// Base opportunity from the content pack, before adjacency effects.
    pub base_opportunity_bps: i32,
    /// Opportunity bonus from bordering districts the player crew controls.
    pub adjacency_bonus_bps: i32,
    /// Names of bordering districts the player crew controls.
    pub adjacent_controlled_names: Vec<String>,
    /// Plain words about the adjacency effect for this district.
    pub adjacency_label: String,
    /// True when the player crew can claim this district now.
    pub can_claim: bool,
    /// Plain reason when the district cannot be claimed now.
    pub claim_block_reason: Option<String>,
    /// Guard posts stationed in this district.
    pub guards: u32,
    /// Maximum guard posts allowed in one district.
    pub max_guards: u32,
    /// Daily wage for one guard post, in cents.
    pub guard_wage_cents: i64,
    /// Daily wage for one guard post, formatted.
    pub guard_wage_display: String,
    /// True when the player can station one more guard here now.
    pub can_guard: bool,
    /// Plain reason when a guard cannot be stationed now.
    pub guard_block_reason: Option<String>,
    /// Raid defence score before raid rolls.
    pub defense_score: i32,
    /// Plain breakdown of the defence score.
    pub defense_breakdown: String,
    /// `high`, `medium` or `low` raid risk from the strongest rival.
    pub risk_level: String,
    pub risk_label: String,
    pub risk_detail: String,
    pub top_threat_rival_name: Option<String>,
    /// Guard officer tiers available to hire in this district.
    pub guard_options: Vec<GuardOptionView>,
    /// District heat 0..=1000.
    pub heat: u32,
    /// `quiet`, `watched`, `hot` or `crackdown`.
    pub heat_level: String,
    /// Plain heat label, for example `Watched · 180`.
    pub heat_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventView {
    pub id: u32,
    pub def_id: String,
    pub title: String,
    pub description: String,
    pub scope_label: String,
    pub style: String,
    pub thumbnail_id: String,
    pub ends_tick: u64,
    /// Seconds from saved world time until the event ends.
    pub ends_in_seconds: u64,
    pub ends_in_display: String,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityView {
    pub id: u32,
    pub kind: String,
    pub icon: String,
    pub accent: String,
    pub title: String,
    pub detail: String,
    pub at_tick: u64,
    pub time_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatView {
    pub key: String,
    pub label: String,
    pub value: String,
    pub icon: String,
    pub accent: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatView {
    pub connected: bool,
    pub status_label: String,
    pub message: String,
    pub hint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationsView {
    pub unread: u32,
    pub items: Vec<NotificationView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationView {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub read: bool,
}

// ---------------------------------------------------------------------------
// Labels and formatting (all inside the engine, never in the front end)
// ---------------------------------------------------------------------------

pub(crate) fn attribute_id(attribute: Attribute) -> &'static str {
    match attribute {
        Attribute::Strength => "strength",
        Attribute::Agility => "agility",
        Attribute::Endurance => "endurance",
        Attribute::Intellect => "intellect",
        Attribute::Cunning => "cunning",
        Attribute::Charisma => "charisma",
        Attribute::Connections => "connections",
        Attribute::Nerve => "nerve",
        Attribute::Streetwise => "streetwise",
    }
}

fn attribute_by_id(id: &str) -> Option<Attribute> {
    ALL_ATTRIBUTES.into_iter().find(|a| attribute_id(*a) == id)
}

pub(crate) fn attribute_label(attribute: Attribute) -> &'static str {
    match attribute {
        Attribute::Strength => "Strength",
        Attribute::Agility => "Agility",
        Attribute::Endurance => "Endurance",
        Attribute::Intellect => "Intellect",
        Attribute::Cunning => "Cunning",
        Attribute::Charisma => "Charisma",
        Attribute::Connections => "Connections",
        Attribute::Nerve => "Nerve",
        Attribute::Streetwise => "Streetwise",
    }
}

fn background_by_id(id: &str) -> Option<Background> {
    ALL_BACKGROUNDS.into_iter().find(|b| b.id() == id)
}

fn background_label(id: &str) -> String {
    match id {
        "street_kid" => "Street Kid",
        "bookkeeper" => "Bookkeeper",
        "enforcer" => "Enforcer",
        "fixer" => "Fixer",
        "heir" => "Heir",
        other => other,
    }
    .to_owned()
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

pub(crate) fn rank_display(rank: CriminalRank) -> String {
    capitalize(rank.id())
}

fn scope_label(scope: me_content::kinds::EventScope) -> &'static str {
    use me_content::kinds::EventScope::*;
    match scope {
        World => "World",
        City => "City",
        District => "District",
        Organization => "Crew",
        Character => "Personal",
    }
}

fn personality_id(temperament: RivalTemperament) -> &'static str {
    temperament.id()
}

fn district_type_id(district_type: DistrictType) -> &'static str {
    match district_type {
        DistrictType::Docks => "docks",
        DistrictType::Downtown => "downtown",
        DistrictType::Industrial => "industrial",
        DistrictType::Suburb => "suburb",
        DistrictType::OldTown => "old_town",
        DistrictType::Financial => "financial",
        DistrictType::Nightlife => "nightlife",
        DistrictType::Residential => "residential",
        DistrictType::Campus => "campus",
        DistrictType::Airport => "airport",
        DistrictType::Parklands => "parklands",
        DistrictType::Undercity => "undercity",
    }
}

pub(crate) fn district_type_label(district_type: DistrictType) -> &'static str {
    match district_type {
        DistrictType::Docks => "Docks",
        DistrictType::Downtown => "Downtown",
        DistrictType::Industrial => "Industrial",
        DistrictType::Suburb => "Suburb",
        DistrictType::OldTown => "Old Town",
        DistrictType::Financial => "Financial",
        DistrictType::Nightlife => "Nightlife",
        DistrictType::Residential => "Residential",
        DistrictType::Campus => "Campus",
        DistrictType::Airport => "Airport",
        DistrictType::Parklands => "Parklands",
        DistrictType::Undercity => "Undercity",
    }
}

fn group_digits(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Format integer cents as `$25,000.00` (or `-$12.50`).
pub fn format_cents(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.unsigned_abs();
    let dollars = abs / 100;
    let rest = abs % 100;
    format!("{sign}${}.{rest:02}", group_digits(dollars))
}

pub(crate) fn format_cents_per_hour(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "+" };
    format!(
        "{sign}${}/hr",
        format_cents(cents)
            .trim_start_matches('-')
            .trim_start_matches('$')
    )
}

pub(crate) fn format_duration(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m")
    } else {
        "moments".to_owned()
    }
}

pub(crate) fn format_ago(now_tick: u64, at_tick: u64) -> String {
    let seconds = now_tick.saturating_sub(at_tick).saturating_mul(60);
    if seconds < 60 {
        "just now".to_owned()
    } else if seconds < 3_600 {
        format!("{}m ago", seconds / 60)
    } else if seconds < 86_400 {
        format!("{}h ago", seconds / 3_600)
    } else {
        format!("{}d ago", seconds / 86_400)
    }
}

fn bps_of(part: u64, whole: u64) -> i32 {
    if whole == 0 {
        return 0;
    }
    let raw = i128::from(part) * 10_000 / i128::from(whole);
    i32::try_from(raw.clamp(0, 10_000)).unwrap_or(0)
}

fn valid_name(name: &str, what: &'static str) -> Result<(), WorldError> {
    let trimmed = name.trim();
    let count = trimmed.chars().count();
    if !(2..=24).contains(&count) {
        return Err(WorldError::BadName(what));
    }
    let ok = trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '\'' | '-' | '_'));
    if !ok {
        return Err(WorldError::BadName(what));
    }
    Ok(())
}

thread_local! {
    static FIXED_CLOCK_MS: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// Fix the engine clock for deterministic tests on this thread. Pass `None`
/// to return to the real wall clock.
pub fn set_engine_clock_ms(ms: Option<u64>) {
    FIXED_CLOCK_MS.with(|clock| clock.set(ms));
}

/// Current UTC time in milliseconds, or the fixed test clock when set.
pub fn engine_now_ms() -> u64 {
    if let Some(ms) = FIXED_CLOCK_MS.with(|clock| clock.get()) {
        return ms;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

fn now_utc_ms() -> u64 {
    engine_now_ms()
}

fn weather_for(seed: u64, day: u64) -> WeatherSave {
    let mixed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(day.wrapping_mul(1_442_695_040_888_963_407));
    let roll = (mixed >> 33) % 5;
    let (code, label) = match roll {
        0 => ("clear", "Clear"),
        1 => ("overcast", "Overcast"),
        2 => ("rain", "Light rain"),
        3 => ("fog", "Fog"),
        _ => ("wind", "Windy"),
    };
    let temp_c = 8 + i32::try_from((mixed >> 40) % 18).unwrap_or(0);
    WeatherSave {
        code: code.to_owned(),
        label: label.to_owned(),
        temp_c,
    }
}

fn tag_from_name(name: &str) -> String {
    let mut tag: String = name
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .take(3)
        .collect();
    while tag.len() < 3 {
        tag.push('X');
    }
    tag
}

// ---------------------------------------------------------------------------
// Creation options and world paths
// ---------------------------------------------------------------------------

fn world_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("worlds")
}

/// Path of the solo world database.
pub fn world_path(data_dir: &Path) -> PathBuf {
    world_dir(data_dir).join("solo.db")
}

/// Directory that holds rotated backups of the solo world.
pub fn backup_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("backups").join("solo")
}

/// Options the character creation form needs, straight from the engine.
pub fn creation_options() -> Result<CreationOptions, AppError> {
    let pack = seed_pack();
    let city = pack
        .cities
        .first()
        .ok_or_else(|| WorldError::Content("no city is defined".to_owned()))?;
    let attributes = ALL_ATTRIBUTES
        .iter()
        .map(|attribute| {
            let id = attribute_id(*attribute);
            let description = ATTRIBUTE_DESCRIPTIONS
                .iter()
                .find(|(key, _)| *key == id)
                .map(|(_, text)| *text)
                .unwrap_or("");
            AttributeOption {
                id: id.to_owned(),
                label: attribute_label(*attribute).to_owned(),
                description: description.to_owned(),
            }
        })
        .collect();
    let backgrounds = ALL_BACKGROUNDS
        .iter()
        .map(|background| {
            let id = background.id();
            let preset = preset_values(*background);
            BackgroundOption {
                id: id.to_owned(),
                label: background_label(id),
                description: BACKGROUND_DESCRIPTIONS
                    .iter()
                    .find(|(key, _)| *key == id)
                    .map(|(_, text)| (*text).to_owned())
                    .unwrap_or_default(),
                preset,
            }
        })
        .collect();
    let portraits = PORTRAITS
        .iter()
        .map(|(id, label)| PortraitOption {
            id: (*id).to_owned(),
            label: (*label).to_owned(),
        })
        .collect();
    Ok(CreationOptions {
        world_name: city.name.clone(),
        city_name: city.name.clone(),
        attribute_budget: STARTING_ATTRIBUTE_SUM,
        attribute_min: MIN_ATTRIBUTE,
        attribute_max: MAX_ATTRIBUTE,
        attributes,
        backgrounds,
        portraits,
        starting_cash_cents: STARTING_CASH_CENTS,
        starting_cash_display: format_cents(STARTING_CASH_CENTS),
        starting_tokens: STARTING_TOKENS,
    })
}

fn preset_values(background: Background) -> Vec<AttributeValue> {
    let values = background.values();
    ALL_ATTRIBUTES
        .into_iter()
        .zip(values)
        .map(|(attribute, value)| AttributeValue {
            attribute: attribute_id(attribute).to_owned(),
            value,
        })
        .collect()
}

fn district_def(pack: &me_content::kinds::ContentPack, id: &str) -> Result<DistrictDef, AppError> {
    pack.districts
        .iter()
        .find(|d| d.id == id)
        .cloned()
        .ok_or_else(|| WorldError::Content(format!("district '{id}' is missing")).into())
}

fn business_def(pack: &me_content::kinds::ContentPack, id: &str) -> Result<BusinessDef, AppError> {
    pack.businesses
        .iter()
        .find(|b| b.id == id)
        .cloned()
        .ok_or_else(|| WorldError::Content(format!("business '{id}' is missing")).into())
}

/// District demand modifier for a business, in basis points.
pub(crate) fn business_demand_bps(def: &BusinessDef, opportunity_bps: i32) -> i32 {
    if def.demand_sensitive {
        opportunity_bps.clamp(5_000, 15_000)
    } else {
        10_000
    }
}

/// Daily income breakdown for a business with named roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RoleIncome {
    pub total_staff: u32,
    /// Gross minus upkeep; this is what the tick pipeline posts to holding.
    pub income_posted_cents: i64,
    /// Payroll for all filled roles; charged from the payer at the day boundary.
    pub wages_cents: i64,
    /// Income posted minus payroll.
    pub net_cents: i64,
    pub gross_cents: i64,
    pub upkeep_cents: i64,
}

/// Spread `total` staff across a business's roles in content order, respecting
/// each role cap. Used for legacy saves and seeded starter businesses.
pub(crate) fn starter_role_counts(def: &BusinessDef, total: u32) -> BTreeMap<String, u32> {
    let mut remaining = total;
    let mut counts = BTreeMap::new();
    for role in &def.roles {
        if remaining == 0 {
            break;
        }
        let count = remaining.min(role.max_staff);
        if count > 0 {
            counts.insert(role.id.clone(), count);
            remaining -= count;
        }
    }
    counts
}

/// Total staff across all roles.
pub(crate) fn role_total(counts: &BTreeMap<String, u32>) -> u32 {
    counts.values().copied().sum()
}

/// Role staff map for one business; a missing entry falls back to legacy totals.
pub(crate) fn role_counts_for(
    save: &WorldSave,
    business: &BusinessSave,
    def: &BusinessDef,
) -> BTreeMap<String, u32> {
    if let Some(counts) = save.business_role_staff.get(&business.id) {
        return counts.clone();
    }
    let total = save
        .business_staff
        .get(&business.id)
        .copied()
        .unwrap_or(def.required_staff)
        .min(def.max_staff);
    starter_role_counts(def, total)
}

/// Daily payroll for a set of role counts.
pub(crate) fn business_wages_for_roles(def: &BusinessDef, counts: &BTreeMap<String, u32>) -> i64 {
    let mut wages = 0i64;
    for role in &def.roles {
        let count = i64::from(counts.get(&role.id).copied().unwrap_or(0));
        wages = wages.saturating_add(count.saturating_mul(role.wage_cents_per_day));
    }
    wages
}

/// Compute daily income with named roles. Base revenue and upkeep follow the
/// rules engine at the total staff count; role effects adjust revenue and
/// upkeep, and payroll is summed per role wage. Payroll is charged separately
/// at the day boundary, so `income_posted_cents` excludes wages.
pub(crate) fn business_tier_bps(def: &BusinessDef, tier: u8) -> i32 {
    if tier == 0 {
        return 10_000;
    }
    def.upgrade_tiers
        .get(usize::from(tier - 1))
        .map(|upgrade| upgrade.revenue_bps)
        .unwrap_or(10_000)
}

pub(crate) fn business_upgrade_cost(def: &BusinessDef, next_tier: u8) -> Option<i64> {
    if next_tier == 0 {
        return None;
    }
    def.upgrade_tiers
        .get(usize::from(next_tier - 1))
        .map(|upgrade| upgrade.cost_cents)
}

pub(crate) fn business_role_income(
    def: &BusinessDef,
    tier: u8,
    counts: &BTreeMap<String, u32>,
    opportunity_bps: i32,
) -> Result<RoleIncome, AppError> {
    let total_staff = role_total(counts);
    let base = compute_business_income(&BusinessIncomeInput {
        base_revenue_cents: def.base_revenue_cents,
        tier_bps: business_tier_bps(def, tier),
        staff: total_staff,
        required_staff: def.required_staff,
        demand_bps: business_demand_bps(def, opportunity_bps),
        status: BusinessStatus::Operating,
        upkeep_cents: def.base_upkeep_cents,
        wage_cents_per_staff: 0,
    })
    .map_err(|error| WorldError::Content(error.to_string()))?;
    let mut revenue_bps = 0i64;
    let mut upkeep_bps = 0i64;
    if !base.status.earns_nothing() {
        for role in &def.roles {
            let count = i64::from(counts.get(&role.id).copied().unwrap_or(0));
            match role.effect {
                BusinessRoleEffect::Revenue => {
                    revenue_bps += count.saturating_mul(i64::from(role.effect_bps));
                }
                BusinessRoleEffect::Upkeep => {
                    upkeep_bps += count.saturating_mul(i64::from(role.effect_bps));
                }
            }
        }
    }
    let gross_scaled =
        i128::from(base.gross_cents) * i128::from(10_000 + revenue_bps.clamp(0, 20_000));
    let gross = i64::try_from((gross_scaled + 5_000) / 10_000)
        .map_err(|_| WorldError::Content("business revenue overflow".to_owned()))?;
    let discount_bps = upkeep_bps.clamp(0, 7_000);
    let upkeep_scaled = i128::from(base.upkeep_cents) * i128::from(10_000 - discount_bps);
    let upkeep = i64::try_from((upkeep_scaled + 5_000) / 10_000)
        .map_err(|_| WorldError::Content("business upkeep overflow".to_owned()))?;
    let posted = gross - upkeep;
    let wages = business_wages_for_roles(def, counts);
    let net = posted - wages;
    Ok(RoleIncome {
        total_staff,
        income_posted_cents: posted,
        wages_cents: wages,
        net_cents: net,
        gross_cents: gross,
        upkeep_cents: upkeep,
    })
}

/// Daily net income for a business with role counts (after payroll).
pub(crate) fn business_net_with_roles(
    def: &BusinessDef,
    tier: u8,
    counts: &BTreeMap<String, u32>,
    opportunity_bps: i32,
) -> Result<i64, AppError> {
    Ok(business_role_income(def, tier, counts, opportunity_bps)?.net_cents)
}

/// Initial net income for a business at full required staff.
fn business_income(def: &BusinessDef, tier: u8, opportunity_bps: i32) -> Result<i64, AppError> {
    let counts = starter_role_counts(def, def.required_staff);
    business_net_with_roles(def, tier, &counts, opportunity_bps)
}

/// Opportunity rating of a district from the content pack (100% when unknown).
pub(crate) fn district_opportunity_bps(
    pack: &me_content::kinds::ContentPack,
    district_id: &str,
) -> i32 {
    pack.districts
        .iter()
        .find(|d| d.id == district_id)
        .map(|d| d.opportunity_bps)
        .unwrap_or(10_000)
}

/// Adjacency bonus for one district and the names of the bordering districts
/// the player crew controls. The rate and cap come from `me-content`.
fn adjacency_bonus_from_districts(
    pack: &me_content::kinds::ContentPack,
    districts: &[DistrictSave],
    district_id: &str,
) -> (i32, Vec<String>) {
    let Some(def) = pack.districts.iter().find(|d| d.id == district_id) else {
        return (0, Vec::new());
    };
    let mut names: Vec<String> = Vec::new();
    for neighbor in &def.adjacent {
        if let Some(saved) = districts
            .iter()
            .find(|saved| saved.district_id == *neighbor)
            && saved.controller_type == "org"
            && saved.control_bps >= 5_000
        {
            names.push(saved.name.clone());
        }
    }
    let count = i32::try_from(names.len()).unwrap_or(i32::MAX);
    let bonus = count
        .saturating_mul(ADJACENCY_OPPORTUNITY_BONUS_BPS)
        .min(ADJACENCY_OPPORTUNITY_BONUS_CAP_BPS);
    (bonus, names)
}

/// Adjacency bonus and bordering player-controlled district names for a save.
pub(crate) fn adjacency_bonus_for_save(
    pack: &me_content::kinds::ContentPack,
    save: &WorldSave,
    district_id: &str,
) -> (i32, Vec<String>) {
    adjacency_bonus_from_districts(pack, &save.districts, district_id)
}

/// Effective business opportunity for a district: content base plus the
/// adjacency bonus from bordering districts the player crew controls.
pub(crate) fn district_opportunity_with_adjacency(
    pack: &me_content::kinds::ContentPack,
    save: &WorldSave,
    district_id: &str,
) -> i32 {
    let (bonus, _) = adjacency_bonus_for_save(pack, save, district_id);
    district_opportunity_bps(pack, district_id).saturating_add(bonus)
}

/// Basis points as a short percentage, e.g. 250 -> "2.5%".
pub(crate) fn format_bps_percent(bps: i32) -> String {
    let whole = bps / 100;
    let tenths = (bps % 100) / 10;
    if tenths == 0 {
        format!("{whole}%")
    } else {
        format!("{whole}.{tenths}%")
    }
}

/// Why a district cannot be claimed now, or `None` when the claim is allowed.
pub(crate) fn claim_block_reason(
    save: &WorldSave,
    def: &DistrictDef,
    district: &DistrictSave,
    cash_cents: i64,
) -> Option<String> {
    if district.controller_type == "org" {
        return Some(format!("Your crew already controls {}.", district.name));
    }
    if save.last_claim_tick == Some(save.tick) {
        return Some(
            "You can only claim one district per tick. Wait for the next tick.".to_owned(),
        );
    }
    if cash_cents < def.claim_cost_cents {
        return Some(format!(
            "{} can not be claimed yet. {}",
            district.name,
            crate::wording::cost_requirement("Claim cost", def.claim_cost_cents, cash_cents)
        ));
    }
    None
}

struct OrgSeed {
    org_id: String,
    name: String,
    tag: String,
    treasury_account: String,
    ranks: Vec<(String, Vec<me_core::org::OrgPermission>)>,
    leader_rank_index: i64,
}

fn org_seed_from_template(
    template: &OrgRankTemplateDef,
    org_id: &str,
    name: &str,
    tag: &str,
) -> Result<OrgSeed, AppError> {
    if template.ranks.is_empty() {
        return Err(WorldError::Content("organization rank template is empty".to_owned()).into());
    }
    let leader_rank_index = i64::try_from(template.ranks.len() - 1).unwrap_or(i64::MAX);
    let ranks = template
        .ranks
        .iter()
        .map(|rank| (rank.name.clone(), rank.permissions.clone()))
        .collect();
    Ok(OrgSeed {
        org_id: org_id.to_owned(),
        name: name.to_owned(),
        tag: tag.to_owned(),
        treasury_account: format!("org:{org_id}"),
        ranks,
        leader_rank_index,
    })
}

fn insert_org_rows(
    conn: &rusqlite::Connection,
    org: &OrgSeed,
    kind: &str,
    tick: u64,
    leader_character_id: Option<&str>,
) -> Result<(), AppError> {
    let tick = i64::try_from(tick).unwrap_or(i64::MAX);
    insert_organization(
        conn,
        &NewOrganization {
            id: org.org_id.clone(),
            name: org.name.clone(),
            tag: org.tag.clone(),
            kind: kind.to_owned(),
            treasury_account: org.treasury_account.clone(),
            recruiting: if kind == "ai" { "invite" } else { "approval" }.to_owned(),
            created_tick: tick,
        },
    )?;
    for (index, (name, permissions)) in org.ranks.iter().enumerate() {
        let index = i64::try_from(index).unwrap_or(i64::MAX);
        let is_leader = index == org.leader_rank_index;
        set_rank(
            conn,
            &org.org_id,
            index,
            name,
            &serde_json::to_string(permissions)?,
            if is_leader { 10_000_000 } else { 0 },
            is_leader,
        )?;
    }
    if let Some(character_id) = leader_character_id {
        add_member(conn, &org.org_id, character_id, org.leader_rank_index, tick)?;
    }
    Ok(())
}

struct TxWriter<'a> {
    ledger: Ledger,
    conn: &'a rusqlite::Connection,
    next: u64,
    tick: u64,
    created_utc_ms: u64,
    actor_id: &'a str,
}

impl TxWriter<'_> {
    fn into_ledger(self) -> Ledger {
        self.ledger
    }

    fn transfer(
        &mut self,
        from: &str,
        to: &str,
        cents: i64,
        kind: &str,
        memo: &str,
    ) -> Result<(), AppError> {
        self.next += 1;
        let id = format!("tx-{}", self.next);
        let key = format!("key-{}", self.next);
        let amount = MoneyCents::from_cents(cents);
        self.ledger
            .transfer(&id, &key, from, to, amount)
            .map_err(|error| WorldError::Content(error.to_string()))?;
        post(
            self.conn,
            &NewTransaction {
                id,
                tick: i64::try_from(self.tick).unwrap_or(i64::MAX),
                created_utc_ms: i64::try_from(self.created_utc_ms).unwrap_or(i64::MAX),
                kind: kind.to_owned(),
                actor_type: Some("character".to_owned()),
                actor_id: Some(self.actor_id.to_owned()),
                ref_type: None,
                ref_id: None,
                idempotency_key: key,
                memo: Some(memo.to_owned()),
                postings: vec![
                    NewPosting {
                        account_id: from.to_owned(),
                        direction: Direction::Credit,
                        amount_cents: cents,
                    },
                    NewPosting {
                        account_id: to.to_owned(),
                        direction: Direction::Debit,
                        amount_cents: cents,
                    },
                ],
            },
        )?;
        Ok(())
    }
}

fn activity(
    next: &mut u32,
    tick: u64,
    kind: &str,
    icon: &str,
    accent: &str,
    title: &str,
    detail: &str,
) -> ActivitySave {
    let id = *next;
    *next += 1;
    ActivitySave {
        id,
        kind: kind.to_owned(),
        icon: icon.to_owned(),
        accent: accent.to_owned(),
        title: title.to_owned(),
        detail: detail.to_owned(),
        at_tick: tick,
    }
}

/// Create a new solo world from the request, persist it and return the
/// dashboard. The world seed comes from the content pack: districts, AI
/// organizations, events and the starter crew are all alive from tick one.
/// If creation fails, partial files from this attempt are removed.
pub fn create_solo_world(
    data_dir: &Path,
    request: &CreateWorldRequest,
) -> Result<DashboardState, AppError> {
    let result = create_solo_world_inner(data_dir, request, None);
    if let Err(error) = &result
        && !matches!(error, AppError::World(WorldError::WorldExists))
    {
        let _ = std::fs::remove_file(world_path(data_dir));
        let _ = std::fs::remove_dir_all(backup_dir(data_dir));
    }
    result
}

pub(crate) fn create_solo_world_with_seed(
    data_dir: &Path,
    request: &CreateWorldRequest,
    seed: Option<u64>,
) -> Result<DashboardState, AppError> {
    let result = create_solo_world_inner(data_dir, request, seed);
    if let Err(error) = &result
        && !matches!(error, AppError::World(WorldError::WorldExists))
    {
        let _ = std::fs::remove_file(world_path(data_dir));
        let _ = std::fs::remove_dir_all(backup_dir(data_dir));
    }
    result
}

fn create_solo_world_inner(
    data_dir: &Path,
    request: &CreateWorldRequest,
    seed_override: Option<u64>,
) -> Result<DashboardState, AppError> {
    let path = world_path(data_dir);
    if path.exists() {
        return Err(WorldError::WorldExists.into());
    }

    // ---- validate input ---------------------------------------------------
    valid_name(&request.player_name, "Your name")?;
    valid_name(&request.character_name, "Character name")?;
    let background = background_by_id(&request.background)
        .ok_or_else(|| WorldError::BadBackground(request.background.clone()))?;
    if !PORTRAITS.iter().any(|(id, _)| *id == request.portrait_id) {
        return Err(WorldError::BadPortrait.into());
    }
    if request.attributes.len() != ALL_ATTRIBUTES.len() {
        return Err(WorldError::AttributeBudget.into());
    }
    let mut attributes: BTreeMap<String, u8> = BTreeMap::new();
    for entry in &request.attributes {
        let Some(attribute) = attribute_by_id(&entry.attribute) else {
            return Err(WorldError::BadAttribute(entry.attribute.clone()).into());
        };
        if attributes
            .insert(attribute_id(attribute).to_owned(), entry.value)
            .is_some()
        {
            return Err(WorldError::BadAttribute(entry.attribute.clone()).into());
        }
        if !(MIN_ATTRIBUTE..=MAX_ATTRIBUTE).contains(&entry.value) {
            return Err(WorldError::AttributeRange.into());
        }
    }
    if attributes.len() != ALL_ATTRIBUTES.len() {
        return Err(WorldError::AttributeBudget.into());
    }
    let total: u32 = attributes.values().map(|v| u32::from(*v)).sum();
    if total != STARTING_ATTRIBUTE_SUM {
        return Err(WorldError::AttributeBudget.into());
    }
    // Keep the map in fixed attribute order for deterministic hashing.
    let ordered_attributes: BTreeMap<String, u8> = ALL_ATTRIBUTES
        .iter()
        .filter_map(|a| {
            let id = attribute_id(*a);
            attributes.get(id).map(|v| (id.to_owned(), *v))
        })
        .collect();

    // ---- content ----------------------------------------------------------
    let pack = seed_pack();
    let info: AppInfo = app_info();
    let content_hash = pack
        .hash()
        .map_err(|error| WorldError::Content(error.to_string()))?
        .to_hex();
    let city = pack
        .cities
        .first()
        .ok_or_else(|| WorldError::Content("no city is defined".to_owned()))?;
    let home = district_def(&pack, HOME_DISTRICT)?;
    let rival_district = district_def(&pack, RIVAL_DISTRICT)?;
    let rank_template = pack
        .org_rank_templates
        .first()
        .ok_or_else(|| WorldError::Content("no rank template is defined".to_owned()))?;

    let now_ms = now_utc_ms();
    let tick = now_ms / TICK_MS;
    let day = day_of(me_core::Tick::from_ticks(tick));
    let seed_source = format!(
        "solo|{}|{}|{}|{}",
        now_ms, request.player_name, request.character_name, request.background
    );
    let seed_hex = hash_bytes(seed_source.as_bytes()).to_hex();
    let seed =
        seed_override.unwrap_or_else(|| u64::from_str_radix(&seed_hex[..16], 16).unwrap_or(1));
    let world_id = format!(
        "world-{}",
        &hash_bytes(format!("{seed_source}|id").as_bytes()).to_hex()[..16]
    );
    let character_id = "char-1".to_owned();
    let player_id = "player-1".to_owned();
    let org_id = "org-player".to_owned();
    let org_name = format!("{} Family", request.character_name.trim());
    let org_tag = tag_from_name(&org_name);
    let player_org = org_seed_from_template(rank_template, &org_id, &org_name, &org_tag)?;

    // ---- ledger -----------------------------------------------------------
    let mut ledger = Ledger::new();
    for (account, limit) in [
        (WALLET_SOURCE, i64::MAX / 2),
        ("source:sink", i64::MAX / 2),
        (INCOME_SOURCE, i64::MAX / 2),
        (CITY_ACCOUNT, 0),
        ("wallet:char-1", 0),
        ("bank:char-1", 0),
        ("org:org-player", 0),
        ("biz-corner-bar:pending", 0),
        ("biz-chop-shop:pending", 0),
    ] {
        ledger
            .open_account(account, limit)
            .map_err(|error| WorldError::Content(error.to_string()))?;
    }

    let mut store = WorldStore::open(&path)?;
    let tick_for_activity = tick;
    let mut businesses: Vec<BusinessSave> = Vec::new();
    let mut ai_organizations: Vec<AiOrganizationSave> = Vec::new();

    {
        let conn = store.connection()?;
        let mut tx = TxWriter {
            ledger,
            conn,
            next: 0,
            tick,
            created_utc_ms: now_ms,
            actor_id: &character_id,
        };
        // Accounts.
        for (id, kind, owner_type, owner_id, limit) in [
            (WALLET_SOURCE, "source", None, None, i64::MAX / 2),
            ("source:sink", "sink", None, None, i64::MAX / 2),
            (INCOME_SOURCE, "source", None, None, i64::MAX / 2),
            ("biz-corner-bar:pending", "escrow", None, None, 0),
            ("biz-chop-shop:pending", "escrow", None, None, 0),
            (CITY_ACCOUNT, "city", None, Some(CITY_ID), 0),
            (
                "wallet:char-1",
                "wallet",
                Some("character"),
                Some(character_id.as_str()),
                0,
            ),
            (
                "bank:char-1",
                "bank",
                Some("character"),
                Some(character_id.as_str()),
                0,
            ),
            (
                player_org.treasury_account.as_str(),
                "treasury",
                Some("org"),
                Some(org_id.as_str()),
                0,
            ),
        ] {
            open_account(conn, id, kind, owner_type, owner_id, limit)?;
        }

        // Player and character.
        insert_player(
            conn,
            &NewPlayer {
                player_id: player_id.clone(),
                public_key: player_id.as_bytes().to_vec(),
                display_name: request.player_name.trim().to_owned(),
                role: "host".to_owned(),
                joined_utc_ms: i64::try_from(now_ms).unwrap_or(i64::MAX),
            },
        )?;
        insert_character(
            conn,
            &NewCharacter {
                id: character_id.clone(),
                player_id: player_id.clone(),
                name: request.character_name.trim().to_owned(),
                background: background.id().to_owned(),
                rank_id: CriminalRank::from_xp(STARTING_XP).id().to_owned(),
                cash_account: Some("wallet:char-1".to_owned()),
                city_id: Some(CITY_ID.to_owned()),
                created_tick: i64::try_from(tick).unwrap_or(i64::MAX),
            },
        )?;
        for (id, value) in &ordered_attributes {
            set_attribute(conn, &character_id, id, i64::from(*value))?;
        }
        upsert_record(
            conn,
            &character_id,
            &RecordRow {
                crimes_done: 0,
                crimes_failed: 0,
                money_earned: 0,
                money_lost: 0,
                wars_won: 0,
                wars_lost: 0,
                arrests: 0,
                elections_won: 0,
            },
        )?;

        // Each rival template starts in a district of its preferred type.
        let mut used_starter_districts: Vec<String> = vec![home.id.clone()];
        let mut rival_starter_ids: Vec<String> = Vec::new();
        for template in &pack.ai_org_templates {
            let starter = pack
                .districts
                .iter()
                .find(|def| {
                    def.city_id == CITY_ID
                        && def.district_type == template.preferred_district_type
                        && !used_starter_districts.contains(&def.id)
                })
                .or_else(|| {
                    pack.districts.iter().find(|def| {
                        def.city_id == CITY_ID && !used_starter_districts.contains(&def.id)
                    })
                })
                .map(|def| def.id.clone())
                .unwrap_or_default();
            if !starter.is_empty() {
                used_starter_districts.push(starter.clone());
            }
            rival_starter_ids.push(starter);
        }

        // Districts from the content pack: the home district, one starting
        // district per rival crew and every other district as unclaimed ground.
        let mut districts: Vec<DistrictSave> = Vec::new();
        for def in &pack.districts {
            if def.city_id != CITY_ID {
                continue;
            }
            let rival_index = rival_starter_ids
                .iter()
                .position(|starter| !starter.is_empty() && starter == &def.id);
            let (controller_type, controller_org_id, controller_name, control_bps) =
                if def.id == home.id {
                    (
                        "org".to_owned(),
                        Some(org_id.clone()),
                        org_name.clone(),
                        5_000,
                    )
                } else if let Some(index) = rival_index {
                    let template = pack
                        .ai_org_templates
                        .get(index)
                        .ok_or_else(|| WorldError::Content("rival template missing".to_owned()))?;
                    (
                        "ai".to_owned(),
                        Some(format!("ai-org-{}", index + 1)),
                        template.name.clone(),
                        6_500,
                    )
                } else {
                    ("none".to_owned(), None, "Unclaimed".to_owned(), 0)
                };
            districts.push(DistrictSave {
                district_id: def.id.clone(),
                name: def.name.clone(),
                city_id: def.city_id.clone(),
                controller_type,
                controller_org_id,
                controller_name,
                control_bps,
            });
        }

        // Player crew.
        insert_org_rows(conn, &player_org, "player", tick, Some(&character_id))?;

        // Player's starter front bought from the wallet.
        let bar_def = business_def(&pack, "corner_bar")?;
        let bar_cost = STARTER_FRONT_COST_CENTS;
        let mut starter_staff: BTreeMap<String, u32> = BTreeMap::new();
        let mut starter_role_staff: BTreeMap<String, BTreeMap<String, u32>> = BTreeMap::new();
        starter_staff.insert("biz-corner-bar".to_owned(), bar_def.required_staff);
        starter_role_staff.insert(
            "biz-corner-bar".to_owned(),
            starter_role_counts(&bar_def, bar_def.required_staff),
        );
        tx.transfer(
            WALLET_SOURCE,
            "wallet:char-1",
            STARTING_CASH_CENTS,
            "grant",
            "starting stake",
        )?;
        tx.transfer(
            "wallet:char-1",
            CITY_ACCOUNT,
            bar_cost,
            "purchase",
            "Corner Bar purchase",
        )?;
        let bar_income = business_income(&bar_def, 0, home.opportunity_bps)?;
        insert_business(
            conn,
            &NewBusiness {
                id: "biz-corner-bar".to_owned(),
                business_def_id: bar_def.id.clone(),
                owner_type: "character".to_owned(),
                owner_id: character_id.clone(),
                city_id: CITY_ID.to_owned(),
                district_id: home.id.clone(),
                name: bar_def.name.clone(),
                purchase_cents: bar_cost,
                created_tick: i64::try_from(tick).unwrap_or(i64::MAX),
            },
        )?;
        businesses.push(BusinessSave {
            id: "biz-corner-bar".to_owned(),
            def_id: bar_def.id.clone(),
            name: bar_def.name.clone(),
            owner_type: "character".to_owned(),
            owner_id: character_id.clone(),
            district_id: home.id.clone(),
            tier: 0,
            status: "operating".to_owned(),
            purchase_cents: bar_cost,
            net_cents_per_day: bar_income,
            acquired_tick: tick,
        });

        // The crew's chop shop, bought from the crew treasury.
        let shop_def = business_def(&pack, "chop_shop")?;
        let shop_cost = CREW_FRONT_COST_CENTS;
        starter_staff.insert("biz-chop-shop".to_owned(), shop_def.required_staff);
        starter_role_staff.insert(
            "biz-chop-shop".to_owned(),
            starter_role_counts(&shop_def, shop_def.required_staff),
        );
        tx.transfer(
            WALLET_SOURCE,
            &player_org.treasury_account,
            CREW_FOUNDING_CENTS,
            "grant",
            "crew founding",
        )?;
        tx.transfer(
            &player_org.treasury_account,
            CITY_ACCOUNT,
            shop_cost,
            "purchase",
            "Chop Shop purchase",
        )?;
        let rival_opportunity = rival_district.opportunity_bps
            + adjacency_bonus_from_districts(&pack, &districts, &rival_district.id).0;
        let shop_income = business_income(&shop_def, 0, rival_opportunity)?;
        insert_business(
            conn,
            &NewBusiness {
                id: "biz-chop-shop".to_owned(),
                business_def_id: shop_def.id.clone(),
                owner_type: "org".to_owned(),
                owner_id: org_id.clone(),
                city_id: CITY_ID.to_owned(),
                district_id: rival_district.id.clone(),
                name: shop_def.name.clone(),
                purchase_cents: shop_cost,
                created_tick: i64::try_from(tick).unwrap_or(i64::MAX),
            },
        )?;
        businesses.push(BusinessSave {
            id: "biz-chop-shop".to_owned(),
            def_id: shop_def.id.clone(),
            name: shop_def.name.clone(),
            owner_type: "org".to_owned(),
            owner_id: org_id.clone(),
            district_id: rival_district.id.clone(),
            tier: 0,
            status: "operating".to_owned(),
            purchase_cents: shop_cost,
            net_cents_per_day: shop_income,
            acquired_tick: tick,
        });

        // AI organizations from the content pack, each in its starter district.
        for (index, template) in pack.ai_org_templates.iter().enumerate() {
            let starter_id = rival_starter_ids
                .get(index)
                .map(String::as_str)
                .unwrap_or("");
            let starter = pack
                .districts
                .iter()
                .find(|def| def.id == starter_id)
                .unwrap_or(&rival_district);
            let ai = seed_ai_org(
                conn,
                &mut tx,
                template,
                index,
                tick,
                &pack,
                starter,
                &districts,
                &mut businesses,
                &mut starter_staff,
                &mut starter_role_staff,
            )?;
            if let Some(save) = ai {
                ai_organizations.push(save);
            }
        }

        // Rival state: colour, preferred type, holdings and stance.
        let mut rival_states: Vec<RivalStateSave> = Vec::new();
        for (index, template) in pack.ai_org_templates.iter().enumerate() {
            let rival_id = format!("ai-org-{}", index + 1);
            let owned_district_ids: Vec<String> = districts
                .iter()
                .filter(|district| {
                    district.controller_type == "ai"
                        && district.controller_org_id.as_deref() == Some(rival_id.as_str())
                })
                .map(|district| district.district_id.clone())
                .collect();
            rival_states.push(RivalStateSave {
                rival_id,
                crest_color: template.crest_color.clone(),
                preferred_district_type: district_type_id(template.preferred_district_type)
                    .to_owned(),
                owned_district_ids,
                player_claim_ticks: Vec::new(),
                pressed_until_tick: None,
                stance: "neutral".to_owned(),
            });
        }

        // Districts rows.
        for district in &districts {
            upsert_district(
                conn,
                &DistrictRow {
                    district_id: district.district_id.clone(),
                    city_id: district.city_id.clone(),
                    owner_org_id: district.controller_org_id.clone(),
                    controller_type: district.controller_type.clone(),
                    control_bps: i64::from(district.control_bps),
                    unrest_bps: 0,
                    security_bps: i64::from(rival_district.security_bps),
                    tax_bps: 0,
                    last_updated_tick: i64::try_from(tick).unwrap_or(i64::MAX),
                },
            )?;
        }

        // Active world events from the content pack.
        let mut events: Vec<WorldEventSave> = Vec::new();
        for (index, def) in pack.events.iter().enumerate() {
            let ends_tick = tick.saturating_add(u64::from(def.duration_ticks));
            let style = if index % 2 == 0 { "crimson" } else { "gold" };
            let event = event_save(conn, def, index, tick, ends_tick, style)?;
            events.push(event);
        }

        // One welcome notification feeds the top bar badge.
        let notification = NotificationSave {
            id: "notification-1".to_owned(),
            kind: "world".to_owned(),
            title: format!("Welcome to {}", city.name),
            read: false,
        };
        insert_notification(
            conn,
            &NewNotification {
                id: notification.id.clone(),
                player_id: player_id.clone(),
                kind: notification.kind.clone(),
                title: notification.title.clone(),
                body_json: Some("{}".to_owned()),
                created_tick: i64::try_from(tick).unwrap_or(i64::MAX),
                priority: 1,
            },
        )?;

        // Activity feed: real facts from this creation.
        let mut next_activity_number = 1u32;
        let mut activity_feed = Vec::new();
        activity_feed.push(activity(
            &mut next_activity_number,
            tick_for_activity,
            "world",
            "globe",
            "gold",
            "World created",
            &format!("{} is live in {}.", city.name, home.name),
        ));
        activity_feed.push(activity(
            &mut next_activity_number,
            tick_for_activity,
            "crew",
            "users",
            "crimson",
            "Crew founded",
            &format!("You lead {} in {}.", org_name, home.name),
        ));
        activity_feed.push(activity(
            &mut next_activity_number,
            tick_for_activity,
            "business",
            "briefcase",
            "green",
            "Business acquired",
            &format!("{} is yours for {}.", bar_def.name, format_cents(bar_cost)),
        ));
        activity_feed.push(activity(
            &mut next_activity_number,
            tick_for_activity,
            "business",
            "store",
            "cyan",
            "Crew front opened",
            &format!("{} now runs from {}.", shop_def.name, rival_district.name),
        ));
        for ai in &ai_organizations {
            let held = districts
                .iter()
                .find(|d| d.controller_org_id.as_deref() == Some(ai.id.as_str()))
                .map(|d| d.name.clone())
                .unwrap_or_else(|| "the city".to_owned());
            activity_feed.push(activity(
                &mut next_activity_number,
                tick_for_activity,
                "rival",
                "swords",
                "purple",
                "Rival crew spotted",
                &format!("{} holds {} and watches every move.", ai.name, held),
            ));
        }
        for event in &events {
            activity_feed.push(activity(
                &mut next_activity_number,
                tick_for_activity,
                "event",
                "zap",
                if event.style == "crimson" {
                    "crimson"
                } else {
                    "gold"
                },
                &format!("{} started", event.name),
                &event.description,
            ));
        }
        let ledger = tx.into_ledger();
        let rank_id = CriminalRank::from_xp(STARTING_XP).id().to_owned();
        let level = level_for_xp(STARTING_XP);
        let weather = weather_for(seed, day);
        let mut save = WorldSave {
            payload_version: WORLD_PAYLOAD_VERSION,
            world_id: world_id.clone(),
            world_name: city.name.clone(),
            mode: "solo".to_owned(),
            seed,
            rules_version: info.rules_version,
            content_version: pack.manifest.content_version.clone(),
            content_hash,
            created_utc_ms: now_ms,
            tick,
            now_ms,
            max_seen_ms: now_ms,
            player: PlayerSave {
                player_id: player_id.clone(),
                display_name: request.player_name.trim().to_owned(),
                role: "host".to_owned(),
                joined_utc_ms: now_ms,
            },
            character: CharacterSave {
                id: character_id.clone(),
                name: request.character_name.trim().to_owned(),
                background: background.id().to_owned(),
                portrait_id: request.portrait_id.clone(),
                rank_id,
                xp: STARTING_XP,
                level,
                attributes: ordered_attributes,
                reputation: 0,
                tokens: STARTING_TOKENS,
                loyalty_bps: i32::try_from(STARTING_LOYALTY).unwrap_or(60) * 100,
                heat: 0,
                jail_until_tick: 0,
                cash_account: "wallet:char-1".to_owned(),
                bank_account: "bank:char-1".to_owned(),
                city_id: CITY_ID.to_owned(),
                district_id: home.id.clone(),
                created_tick: tick,
            },
            ledger,
            organization: Some(OrganizationSave {
                id: org_id.clone(),
                name: org_name.clone(),
                tag: org_tag.clone(),
                respect: STARTING_RESPECT,
                home_district_id: home.id.clone(),
                crest_id: "lion".to_owned(),
                members: vec![OrgMemberSave {
                    name: request.character_name.trim().to_owned(),
                    rank_name: rank_template
                        .ranks
                        .last()
                        .map(|r| r.name.clone())
                        .unwrap_or_else(|| "Leader".to_owned()),
                    leader: true,
                }],
            }),
            businesses,
            properties: Vec::new(),
            districts,
            ai_organizations,
            events,
            activity: activity_feed,
            notifications: vec![notification],
            weather,
            next_activity_number,
            job_counter: 0,
            crime_cooldowns: BTreeMap::new(),
            job_log: Vec::new(),
            crimes_done: 0,
            crimes_failed: 0,
            arrests: 0,
            skills: BTreeMap::new(),
            helpers: Vec::new(),
            helper_counter: 0,
            property_counter: 0,
            business_staff: starter_staff.clone(),
            business_counter: 0,
            business_role_staff: starter_role_staff.clone(),
            business_hire_counter: 0,
            property_leases: BTreeMap::new(),
            district_history: Vec::new(),
            last_claim_tick: None,
            rival_states,
            last_rival_claim_tick: None,
            guard_posts: BTreeMap::new(),
            raid_history: Vec::new(),
            last_rival_raid_tick: None,
            guard_officers: Vec::new(),
            guard_counter: 0,
            war_states: Vec::new(),
            war_history: Vec::new(),
            last_player_raid_tick: None,
            district_heat: BTreeMap::new(),
            investigations: Vec::new(),
            police_log: Vec::new(),
            notoriety: 0,
            lay_low_until_tick: 0,
            last_lay_low_tick: None,
            last_bribe_tick: None,
            lawyer_until_tick: 0,
            last_lawyer_tick: None,
            business_shutdowns: BTreeMap::new(),
            crew_running_until_tick: 0,
            last_case_lawyer_tick: None,
            last_fixer_tick: None,
            run_end: None,
            player_hold_days: 0,
            rival_hold_days: BTreeMap::new(),
            collapse_days: 0,
            jail_days_served: 0,
            clean_days: 0,
            milestones: Vec::new(),
            legacy_runs: Vec::new(),
            peak_city_control_bps: 0,
            stretch_hold_days: 0,
            pending_celebrations: Vec::new(),
            energy: crate::campaign::STARTING_ENERGY,
            campaign_perks: Vec::new(),
            selected_title: None,
        };

        crate::rivals::upgrade_wars(&mut save);
        let _hash = write_world(&store, &save, conn)?;
    }

    // First backup so a brand-new world already has a fallback copy.
    store.backup(&backup_dir(data_dir))?;
    let loaded = load_from_main(&path)?;
    Ok(DashboardState::Ready {
        dashboard: Box::new(build_dashboard(&loaded)),
        load: loaded.load,
    })
}

fn event_save(
    conn: &rusqlite::Connection,
    def: &EventDef,
    index: usize,
    tick: u64,
    ends_tick: u64,
    style: &str,
) -> Result<WorldEventSave, AppError> {
    insert_world_event(
        conn,
        &NewWorldEvent {
            event_def_id: def.id.clone(),
            scope: match def.scope {
                me_content::kinds::EventScope::World => "world",
                me_content::kinds::EventScope::City => "city",
                me_content::kinds::EventScope::District => "district",
                me_content::kinds::EventScope::Organization => "org",
                me_content::kinds::EventScope::Character => "character",
            }
            .to_owned(),
            scope_id: if def.scope == me_content::kinds::EventScope::World {
                None
            } else {
                Some(CITY_ID.to_owned())
            },
            started_tick: i64::try_from(tick).unwrap_or(i64::MAX),
            ends_tick: Some(i64::try_from(ends_tick).unwrap_or(i64::MAX)),
            effects_json: serde_json::json!({
                "unrest_delta_bps": def.unrest_delta_bps,
                "heat_delta": def.heat_delta,
                "cash_delta_bps": def.cash_delta_bps,
            })
            .to_string(),
            source: "sim".to_owned(),
        },
    )?;
    Ok(WorldEventSave {
        id: u32::try_from(index + 1).unwrap_or(u32::MAX),
        def_id: def.id.clone(),
        name: def.name.clone(),
        description: def.description.clone(),
        scope: scope_label(def.scope).to_owned(),
        style: style.to_owned(),
        thumbnail_id: def.id.clone(),
        started_tick: tick,
        ends_tick,
    })
}

#[allow(clippy::too_many_arguments)]
fn seed_ai_org(
    conn: &rusqlite::Connection,
    tx: &mut TxWriter<'_>,
    template: &AiOrgTemplateDef,
    index: usize,
    tick: u64,
    pack: &me_content::kinds::ContentPack,
    home_district: &DistrictDef,
    districts: &[DistrictSave],
    businesses: &mut Vec<BusinessSave>,
    staff: &mut BTreeMap<String, u32>,
    role_staff: &mut BTreeMap<String, BTreeMap<String, u32>>,
) -> Result<Option<AiOrganizationSave>, AppError> {
    let Some(rank_template) = pack.org_rank_templates.first() else {
        return Ok(None);
    };
    let org_id = format!("ai-org-{}", index + 1);
    let tag = tag_from_name(&template.name);
    let org = org_seed_from_template(rank_template, &org_id, &template.name, &tag)?;
    let leader_name = format!("{} Boss", template.name);
    let leader_id = format!("ai-char-{}", index + 1);

    tx.ledger
        .open_account(org.treasury_account.as_str(), 0)
        .map_err(|error| WorldError::Content(error.to_string()))?;
    open_account(
        conn,
        &org.treasury_account,
        "treasury",
        Some("org"),
        Some(org_id.as_str()),
        0,
    )?;
    insert_org_rows(conn, &org, "ai", tick, None)?;

    // Leader AI character and AI org profile rows.
    let attributes_json = serde_json::to_string(&serde_json::json!({
        "strength": 9, "agility": 6, "endurance": 8, "intellect": 6, "cunning": 7,
        "charisma": 6, "connections": 6, "nerve": 7, "streetwise": 8
    }))?;
    conn.execute(
        "INSERT INTO ai_characters (id, org_id, name, attributes_json, rank_id, city_id, health, status)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 100, 'active')",
        rusqlite::params![
            leader_id,
            org_id,
            leader_name,
            attributes_json,
            rank_template
                .ranks
                .last()
                .map(|r| r.id.clone())
                .unwrap_or_else(|| "leader".to_owned()),
            template.home_city
        ],
    )
    .map_err(me_store::StoreError::from)?;
    let (aggression, caution, greed, political_bias) = match template.temperament {
        RivalTemperament::Aggressive => (85, 25, 55, 30),
        RivalTemperament::Cautious => (30, 80, 50, 40),
        RivalTemperament::Commercial => (55, 45, 85, 30),
        RivalTemperament::Territorial => (35, 55, 45, 85),
    };
    conn.execute(
        "INSERT INTO ai_orgs (
            org_id, personality, home_city_id, aggression, caution, greed, political_bias, next_action_tick
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        rusqlite::params![
            org_id,
            personality_id(template.temperament),
            template.home_city,
            aggression,
            caution,
            greed,
            political_bias,
            i64::try_from(tick.saturating_add(120)).unwrap_or(i64::MAX)
        ],
    )
    .map_err(me_store::StoreError::from)?;
    conn.execute(
        "UPDATE organizations SET leader_ai_id = ?1, city_hq = ?2 WHERE id = ?3",
        rusqlite::params![leader_id, template.home_city, org_id],
    )
    .map_err(me_store::StoreError::from)?;

    // Fund the AI treasury from the mint.
    if template.starting_cash_cents > 0 {
        tx.transfer(
            WALLET_SOURCE,
            &org.treasury_account,
            template.starting_cash_cents,
            "grant",
            "AI crew treasury",
        )?;
    }

    // One AI business on the rival waterfront when the pack has a fitting front.
    let mut businesses_owned = 0u32;
    let def_id = template.preferred_industries.iter().find_map(|industry| {
        pack.businesses
            .iter()
            .find(|b| {
                b.industry == *industry
                    && b.id != "corner_bar"
                    && template.starting_cash_cents >= b.purchase_cost_cents
            })
            .map(|b| b.id.clone())
    });
    if let Some(def_id) = def_id {
        let def = business_def(pack, &def_id)?;
        let cost = def.purchase_cost_cents;
        if template.starting_cash_cents >= cost {
            tx.transfer(
                &org.treasury_account,
                CITY_ACCOUNT,
                cost,
                "purchase",
                "AI front purchase",
            )?;
            let biz_id = format!("biz-ai-{}", index + 1);
            insert_business(
                conn,
                &NewBusiness {
                    id: biz_id.clone(),
                    business_def_id: def.id.clone(),
                    owner_type: "org".to_owned(),
                    owner_id: org_id.clone(),
                    city_id: template.home_city.clone(),
                    district_id: home_district.id.clone(),
                    name: def.name.clone(),
                    purchase_cents: cost,
                    created_tick: i64::try_from(tick).unwrap_or(i64::MAX),
                },
            )?;
            staff.insert(biz_id.clone(), def.required_staff);
            role_staff.insert(
                biz_id.clone(),
                starter_role_counts(&def, def.required_staff),
            );
            let rival_opportunity = home_district.opportunity_bps
                + adjacency_bonus_from_districts(pack, districts, &home_district.id).0;
            let net = business_income(&def, 0, rival_opportunity)?;
            businesses.push(BusinessSave {
                id: biz_id.clone(),
                def_id: def.id.clone(),
                name: def.name.clone(),
                owner_type: "org".to_owned(),
                owner_id: org_id.clone(),
                district_id: home_district.id.clone(),
                tier: 0,
                status: "operating".to_owned(),
                purchase_cents: cost,
                net_cents_per_day: net,
                acquired_tick: tick,
            });
            insert_property(
                conn,
                &NewProperty {
                    id: format!("prop-ai-{}", index + 1),
                    property_def_id: pack
                        .properties
                        .first()
                        .map(|p| p.id.clone())
                        .unwrap_or_else(|| "walkup_apartment".to_owned()),
                    owner_type: "org".to_owned(),
                    owner_id: org_id.clone(),
                    city_id: template.home_city.clone(),
                    district_id: home_district.id.clone(),
                    name: "Dock Office".to_owned(),
                    purchase_cents: 0,
                    created_tick: i64::try_from(tick).unwrap_or(i64::MAX),
                },
            )?;
            businesses_owned = 1;
        }
    }

    let treasury_cents = tx
        .ledger
        .balance(&me_core::AccountId::from(org.treasury_account.as_str()))
        .map(|m| m.cents())
        .unwrap_or(0);
    Ok(Some(AiOrganizationSave {
        id: org_id,
        template_id: template.id.clone(),
        name: template.name.clone(),
        personality: personality_id(template.temperament).to_owned(),
        home_city_id: template.home_city.clone(),
        leader_name,
        treasury_cents,
        businesses_owned,
        districts_controlled: 1,
    }))
}

/// Persist the canonical save and its hash. Returns the state hash.
pub(crate) fn write_world(
    store: &WorldStore,
    save: &WorldSave,
    conn: &rusqlite::Connection,
) -> Result<String, AppError> {
    let state_hash = hash_canonical(save)
        .map_err(|error| WorldError::Content(error.to_string()))?
        .to_hex();
    let payload = serde_json::to_value(save)?;
    let envelope = SaveEnvelope {
        format: SAVE_MAGIC.to_owned(),
        format_version: SAVE_FORMAT_VERSION,
        rules_version: save.rules_version,
        content_version: save.content_version.clone(),
        content_hash: save.content_hash.clone(),
        created_utc_ms: save.created_utc_ms,
        payload,
    };
    store.put_save(WORLD_SAVE_ID, &envelope)?;
    for (key, value) in [
        ("world_id", save.world_id.clone()),
        ("world_name", save.world_name.clone()),
        ("mode", save.mode.clone()),
        ("seed", save.seed.to_string()),
        ("rules_version", save.rules_version.to_string()),
        ("content_version", save.content_version.clone()),
        ("content_hash", save.content_hash.clone()),
        ("created_utc_ms", save.created_utc_ms.to_string()),
        ("tick", save.tick.to_string()),
        ("now_ms", save.now_ms.to_string()),
        ("max_seen_utc_ms", save.max_seen_ms.to_string()),
        ("state_hash", state_hash.clone()),
    ] {
        store.set_meta(key, &value)?;
    }

    // Store one canonical snapshot row next to the save. The id includes the
    // tick and a hash prefix, so saving the same state twice replaces its row.
    let payload_bytes = serde_json::to_vec(save)?;
    let snapshot_hash = hash_bytes(&payload_bytes).to_hex();
    let snapshot_id = format!("snap-{}-{}", save.tick, &snapshot_hash[..8]);
    conn.execute(
        "DELETE FROM snapshots WHERE id = ?1",
        rusqlite::params![snapshot_id],
    )
    .map_err(me_store::StoreError::from)?;
    insert_snapshot(
        conn,
        &NewSnapshot {
            id: snapshot_id,
            epoch: 0,
            seq: 1,
            state_hash: state_hash.as_bytes().to_vec(),
            snapshot_hash: snapshot_hash.as_bytes().to_vec(),
            created_utc_ms: i64::try_from(save.created_utc_ms).unwrap_or(i64::MAX),
            created_tick: i64::try_from(save.tick).unwrap_or(i64::MAX),
            kind: if save.tick == 0 { "genesis" } else { "manual" }.to_owned(),
            payload: payload_bytes.clone(),
            rules_version: i64::from(save.rules_version),
            content_version: save.content_version.clone(),
            content_hash: save.content_hash.clone(),
            schema_version: i64::from(SCHEMA_VERSION),
        },
    )?;
    Ok(state_hash)
}

// ---------------------------------------------------------------------------
// Loading with fallback
// ---------------------------------------------------------------------------

/// A loaded, verified solo world.
pub struct LoadedWorld {
    pub store: WorldStore,
    pub save: WorldSave,
    pub load: LoadInfo,
}

/// JSON field that starts the fields added after the given older payload
/// shape. Older shapes are the same bytes with everything from this marker on
/// removed (plus the closing brace).
pub(crate) fn legacy_strip_marker(payload_version: u32) -> Option<&'static str> {
    match payload_version {
        2 => Some(",\"jobCounter\":"),
        3 => Some(",\"skills\":"),
        4 => Some(",\"businessStaff\":"),
        5 => Some(",\"businessRoleStaff\":"),
        6 => Some(",\"districtHistory\":"),
        7 => Some(",\"rivalStates\":"),
        8 => Some(",\"guardPosts\":"),
        9 => Some(",\"guardOfficers\":"),
        10 => Some(",\"districtHeat\":"),
        11 => Some(",\"runEnd\":"),
        12 => Some(",\"energy\":"),
        _ => None,
    }
}

fn parse_saved_world(
    envelope: &SaveEnvelope,
    expected_hash: Option<&str>,
) -> Result<(WorldSave, String), AppError> {
    let mut save: WorldSave = serde_json::from_value(envelope.payload.clone())?;
    if !(MIN_WORLD_PAYLOAD_VERSION..=WORLD_PAYLOAD_VERSION).contains(&save.payload_version) {
        return Err(WorldError::Content(format!(
            "save payload version {} is not supported",
            save.payload_version
        ))
        .into());
    }
    // Verify against the hash of the stored shape. New fields are appended at
    // the end of `WorldSave`, so an older payload is the same serialized bytes
    // with the trailing new fields removed.
    let computed = if save.payload_version == WORLD_PAYLOAD_VERSION {
        hash_canonical(&save)
            .map_err(|error| WorldError::Content(error.to_string()))?
            .to_hex()
    } else {
        let bytes = serde_json::to_vec(&save)?;
        let text =
            String::from_utf8(bytes).map_err(|error| WorldError::Content(error.to_string()))?;
        let marker = legacy_strip_marker(save.payload_version)
            .ok_or_else(|| WorldError::Content("legacy save shape not found".to_owned()))?;
        let index = text
            .find(marker)
            .ok_or_else(|| WorldError::Content("legacy save shape not found".to_owned()))?;
        hash_bytes(format!("{}}}", &text[..index]).as_bytes()).to_hex()
    };
    if let Some(expected) = expected_hash
        && !expected.is_empty()
        && expected != computed
    {
        return Err(
            WorldError::Content("the saved state does not match its hash".to_owned()).into(),
        );
    }
    save.payload_version = WORLD_PAYLOAD_VERSION;
    crate::rivals::upgrade_rivals(&mut save);
    crate::rivals::upgrade_wars(&mut save);
    crate::police::upgrade_police(&mut save);
    crate::run::upgrade_run(&mut save);
    upgrade_business_staff(&mut save)?;
    let upgraded_hash = hash_canonical(&save)
        .map_err(|error| WorldError::Content(error.to_string()))?
        .to_hex();
    Ok((save, upgraded_hash))
}

/// Fill role staff for older saves and keep each business's stored net in
/// line with its definition, roles, tier and district demand.
fn upgrade_business_staff(save: &mut WorldSave) -> Result<(), AppError> {
    let pack = seed_pack();
    for index in 0..save.businesses.len() {
        let Some(def) = pack
            .businesses
            .iter()
            .find(|def| def.id == save.businesses[index].def_id)
            .cloned()
        else {
            continue;
        };
        let id = save.businesses[index].id.clone();
        let counts = if let Some(existing) = save.business_role_staff.get(&id) {
            existing.clone()
        } else {
            let legacy_total = save
                .business_staff
                .get(&id)
                .copied()
                .unwrap_or(def.required_staff)
                .min(def.max_staff);
            starter_role_counts(&def, legacy_total)
        };
        let total = role_total(&counts);
        save.business_role_staff.insert(id.clone(), counts.clone());
        save.business_staff.insert(id, total);
        let opportunity =
            district_opportunity_with_adjacency(&pack, save, &save.businesses[index].district_id);
        let tier = save.businesses[index].tier;
        save.businesses[index].net_cents_per_day =
            business_net_with_roles(&def, tier, &counts, opportunity)?;
    }
    Ok(())
}

fn load_from_main(path: &Path) -> Result<LoadedWorld, AppError> {
    let store = WorldStore::open(path)?;
    store.integrity_check()?;
    let envelope = store.load(WORLD_SAVE_ID)?;
    let stored_hash = store.get_meta("state_hash")?;
    let (save, computed) = parse_saved_world(&envelope, stored_hash.as_deref())?;
    Ok(LoadedWorld {
        store,
        save,
        load: LoadInfo {
            source: "main".to_owned(),
            label: "Loaded from the main save.".to_owned(),
            used_backup: false,
            backup_name: None,
            state_hash: computed,
            advanced_ticks: 0,
            offline_capped: false,
            skipped_ticks: 0,
            catch_up_label: None,
        },
    })
}

fn list_backups(data_dir: &Path) -> Vec<PathBuf> {
    let dir = backup_dir(data_dir);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.is_file()
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("world-backup-") && name.ends_with(".db"))
        })
        .collect();
    // Newest first: names start with a 13-digit millisecond stamp.
    files.sort();
    files.reverse();
    files
}

/// Try the main save, then the newest valid backup.
pub fn load_world(data_dir: &Path) -> Result<Option<LoadedWorld>, AppError> {
    let main = world_path(data_dir);
    let backups = list_backups(data_dir);
    if !main.exists() && backups.is_empty() {
        return Ok(None);
    }
    if main.exists()
        && let Ok(loaded) = load_from_main(&main)
    {
        return Ok(Some(loaded));
    }

    for backup in &backups {
        let snapshot = match read_backup_snapshot(backup, WORLD_SAVE_ID) {
            Ok(snapshot) => snapshot,
            Err(_) => continue,
        };
        let parsed = parse_saved_world(&snapshot.envelope, snapshot.state_hash.as_deref());
        let Ok((save, computed)) = parsed else {
            continue;
        };
        // Move a damaged main file aside (never delete it), then restore the
        // good backup into a fresh main database file.
        if main.exists() {
            let damaged = main.with_extension("db.damaged");
            let _ = std::fs::remove_file(&damaged);
            let _ = std::fs::rename(&main, &damaged);
        }
        for suffix in ["-wal", "-shm"] {
            let mut side = main.as_os_str().to_os_string();
            side.push(suffix);
            let _ = std::fs::remove_file(PathBuf::from(side));
        }
        let mut store = WorldStore::open(&main)?;
        if store.restore_from_backup(backup).is_err() {
            continue;
        }
        let backup_name = backup
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("backup")
            .to_owned();
        return Ok(Some(LoadedWorld {
            store,
            save,
            load: LoadInfo {
                source: "backup".to_owned(),
                label: format!(
                    "The main save was damaged. Restored the newest good backup ({backup_name})."
                ),
                used_backup: true,
                backup_name: Some(backup_name),
                state_hash: computed,
                advanced_ticks: 0,
                offline_capped: false,
                skipped_ticks: 0,
                catch_up_label: None,
            },
        }));
    }

    let detail = if main.exists() {
        "The main save is damaged"
    } else {
        "The main save file is missing"
    };
    Err(AppError::WorldUnloadable(format!(
        "We could not open your world. {detail}, and no good backup was found. \
         Nothing was deleted: your files are still in {}. Run the SQLite proof or start a new world.",
        data_dir.display()
    )))
}

/// One call for the dashboard screen: returns either the live dashboard or
/// the options to create the first world.
pub fn get_dashboard(data_dir: &Path) -> Result<DashboardState, AppError> {
    match load_and_advance(data_dir)? {
        None => Ok(DashboardState::NeedsWorld {
            creation: creation_options()?,
        }),
        Some(loaded) => Ok(DashboardState::Ready {
            dashboard: Box::new(build_dashboard(&loaded)),
            load: loaded.load,
        }),
    }
}

/// Load the world when it exists, advance it to the real clock tick by tick,
/// persist the new time and hash, and return the loaded world with the
/// catch-up details filled into `load`.
pub fn load_and_advance(data_dir: &Path) -> Result<Option<LoadedWorld>, AppError> {
    let Some(mut loaded) = load_world(data_dir)? else {
        return Ok(None);
    };
    let upgraded = loaded.save.payload_version != WORLD_PAYLOAD_VERSION;
    let now_ms = now_utc_ms();
    let info: AdvanceInfo = {
        let conn = loaded.store.connection()?;
        advance_with_conn(conn, &mut loaded.save, now_ms)?
    };
    let hash = if info.advanced_ticks > 0 || upgraded {
        persist_world(&mut loaded.store, &mut loaded.save, data_dir)?
    } else {
        me_core::hash_canonical(&loaded.save)
            .map_err(|error| WorldError::Content(error.to_string()))?
            .to_hex()
    };
    loaded.load.state_hash = hash;
    loaded.load.advanced_ticks = info.advanced_ticks;
    loaded.load.offline_capped = info.offline_capped;
    loaded.load.skipped_ticks = info.skipped_ticks;
    loaded.load.catch_up_label = info.label();
    Ok(Some(loaded))
}

// ---------------------------------------------------------------------------
// Dashboard read model
// ---------------------------------------------------------------------------

fn profile_rows(
    save: &WorldSave,
    cash_display: &str,
    respect: i64,
    crew: u32,
    title: Option<&str>,
) -> Vec<StatView> {
    let rank = CriminalRank::from_xp(save.character.xp);
    let mut rows = vec![
        StatView {
            key: "reputation".to_owned(),
            label: "Reputation".to_owned(),
            value: save.character.reputation.to_string(),
            icon: "star".to_owned(),
            accent: "gold".to_owned(),
        },
        StatView {
            key: "respect".to_owned(),
            label: "Respect".to_owned(),
            value: respect.to_string(),
            icon: "shield".to_owned(),
            accent: "gold".to_owned(),
        },
        StatView {
            key: "money".to_owned(),
            label: "Money".to_owned(),
            value: cash_display.to_owned(),
            icon: "dollar".to_owned(),
            accent: "cash".to_owned(),
        },
        StatView {
            key: "rank".to_owned(),
            label: "Rank".to_owned(),
            value: rank_display(rank),
            icon: "crown".to_owned(),
            accent: "gold".to_owned(),
        },
        StatView {
            key: "crew".to_owned(),
            label: "Crew".to_owned(),
            value: if crew == 1 {
                "1 member".to_owned()
            } else {
                format!("{crew} members")
            },
            icon: "users".to_owned(),
            accent: "neutral".to_owned(),
        },
    ];
    if let Some(title) = title {
        rows.insert(
            0,
            StatView {
                key: "title".to_owned(),
                label: "Title".to_owned(),
                value: title.to_owned(),
                icon: "crown".to_owned(),
                accent: "gold".to_owned(),
            },
        );
    }
    rows
}

/// Stored status text mapped to the rules enum; an operating business with too
/// few staff becomes Understaffed.
pub(crate) fn effective_business_status(
    stored: &str,
    staff: u32,
    required_staff: u32,
) -> BusinessStatus {
    let base = match stored {
        "raided" => BusinessStatus::Raided,
        "closed" => BusinessStatus::Closed,
        "for_sale" => BusinessStatus::ForSale,
        _ => BusinessStatus::Operating,
    };
    me_core::business::effective_status(base, staff, required_staff)
}

/// Add (or subtract) respect on the player crew, never below zero.
pub(crate) fn adjust_respect(save: &mut WorldSave, delta: i64) {
    if let Some(org) = save.organization.as_mut() {
        org.respect = org.respect.saturating_add(delta).max(0);
    }
}

/// Add (or subtract) crew loyalty in basis points, clamped to 0..=100%.
pub(crate) fn adjust_loyalty(save: &mut WorldSave, delta_bps: i32) {
    save.character.loyalty_bps = save
        .character
        .loyalty_bps
        .saturating_add(delta_bps)
        .clamp(0, 10_000);
}

/// Award Empire Tokens earned by play. Tokens are never sold.
pub(crate) fn award_tokens(save: &mut WorldSave, amount: u32) {
    save.character.tokens = save.character.tokens.saturating_add(amount);
}

pub(crate) fn build_dashboard(loaded: &LoadedWorld) -> DashboardView {
    let save = &loaded.save;
    let info_city = save.world_name.clone();
    let home_district_name = save
        .districts
        .iter()
        .find(|d| d.district_id == save.character.district_id)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| save.character.district_id.clone());

    let cash_cents = save
        .ledger
        .balance(&me_core::AccountId::from(
            save.character.cash_account.as_str(),
        ))
        .map(|m| m.cents())
        .unwrap_or(0);
    let bank_cents = save
        .ledger
        .balance(&me_core::AccountId::from(
            save.character.bank_account.as_str(),
        ))
        .map(|m| m.cents())
        .unwrap_or(0);
    let cash_display = format_cents(cash_cents);

    // Businesses you control: your own and your crew's.
    let business_defs = seed_pack();
    let org_id = save.organization.as_ref().map(|o| o.id.as_str());
    let yours: Vec<&BusinessSave> = save
        .businesses
        .iter()
        .filter(|b| {
            (b.owner_type == "character" && b.owner_id == save.character.id)
                || (b.owner_type == "org" && Some(b.owner_id.as_str()) == org_id)
        })
        .collect();
    let daily_income_cents: i64 = yours.iter().map(|b| b.net_cents_per_day).sum();
    let per_hour_total = (daily_income_cents + 12) / 24;
    let respect = save.organization.as_ref().map(|o| o.respect).unwrap_or(0);
    let member_count = save
        .organization
        .as_ref()
        .map(|o| u32::try_from(o.members.len()).unwrap_or(u32::MAX))
        .unwrap_or(0);

    let businesses: Vec<BusinessView> = yours
        .iter()
        .map(|b| {
            let district_name = save
                .districts
                .iter()
                .find(|d| d.district_id == b.district_id)
                .map(|d| d.name.clone())
                .unwrap_or_else(|| b.district_id.clone());
            let def = business_defs
                .businesses
                .iter()
                .find(|def| def.id == b.def_id);
            let required_staff = def.map(|def| def.required_staff).unwrap_or(0);
            let staff = match def {
                Some(def) => role_total(&role_counts_for(save, b, def)),
                None => save
                    .business_staff
                    .get(&b.id)
                    .copied()
                    .unwrap_or(required_staff),
            };
            let status = effective_business_status(&b.status, staff, required_staff);
            let active = !status.earns_nothing();
            let status_label = match status {
                BusinessStatus::Operating => "Active",
                BusinessStatus::Understaffed => "Understaffed",
                BusinessStatus::Raided => "Raided",
                BusinessStatus::Closed => "Closed",
                BusinessStatus::ForSale => "For sale",
            };
            let pending_cents = balance_or_zero(&save.ledger, &business_pending_account(&b.id));
            let income_display = if b.net_cents_per_day > 0 {
                format!("{}/day", format_cents(b.net_cents_per_day))
            } else {
                "No income".to_owned()
            };
            let shutdown_until = save
                .business_shutdowns
                .get(&b.id)
                .copied()
                .filter(|until| *until > save.tick);
            let shutdown_label = shutdown_until.map(|until| {
                format!(
                    "Closed by police · {} left",
                    format_duration(until.saturating_sub(save.tick) * 60)
                )
            });
            let active = active && shutdown_until.is_none();
            BusinessView {
                id: b.id.clone(),
                def_id: b.def_id.clone(),
                name: b.name.clone(),
                district_name,
                owner_label: if b.owner_type == "character" {
                    "Personal".to_owned()
                } else {
                    "Crew".to_owned()
                },
                tier: b.tier,
                status: b.status.clone(),
                status_label: if shutdown_until.is_some() {
                    "Closed by police".to_owned()
                } else {
                    status_label.to_owned()
                },
                active,
                income_per_day_cents: b.net_cents_per_day,
                income_per_day_display: income_display,
                income_per_hour_display: format_cents_per_hour(
                    (b.net_cents_per_day.max(0) + 12) / 24,
                ),
                purchase_display: format_cents(b.purchase_cents),
                thumbnail_id: b.def_id.clone(),
                pending_cents,
                pending_display: format_cents(pending_cents),
                can_collect: active && pending_cents > 0,
                police_shutdown_until_tick: shutdown_until,
                police_shutdown_label: shutdown_label,
            }
        })
        .collect();

    // Properties you own or your crew owns.
    let property_defs = business_defs;
    let properties: Vec<PropertyView> = save
        .properties
        .iter()
        .filter(|p| {
            (p.owner_type == "character" && p.owner_id == save.character.id)
                || (p.owner_type == "org" && Some(p.owner_id.as_str()) == org_id)
        })
        .map(|p| {
            let def = property_defs.properties.iter().find(|d| d.id == p.def_id);
            let district_name = save
                .districts
                .iter()
                .find(|d| d.district_id == p.district_id)
                .map(|d| d.name.clone())
                .unwrap_or_else(|| p.district_id.clone());
            let income = def.map(|d| d.income_cents_per_day).unwrap_or(0);
            let pending_cents = balance_or_zero(&save.ledger, &property_pending_account(&p.id));
            PropertyView {
                id: p.id.clone(),
                def_id: p.def_id.clone(),
                name: p.name.clone(),
                description: def.map(|d| d.description.clone()).unwrap_or_default(),
                district_name,
                owner_label: if p.owner_type == "character" {
                    "Personal".to_owned()
                } else {
                    "Crew".to_owned()
                },
                status_label: "Owned".to_owned(),
                income_per_day_cents: income,
                income_per_day_display: format!("{}/day", format_cents(income)),
                pending_cents,
                pending_display: format_cents(pending_cents),
                can_collect: pending_cents > 0,
                purchase_display: format_cents(p.purchase_cents),
            }
        })
        .collect();

    // Territory: your crew's control share across all districts.
    let total_districts = u32::try_from(save.districts.len()).unwrap_or(0);
    let controlled: u32 = save
        .districts
        .iter()
        .filter(|d| d.controller_type == "org" && d.control_bps >= 5_000)
        .count()
        .try_into()
        .unwrap_or(u32::MAX);
    let player_control: i64 = save
        .districts
        .iter()
        .filter(|d| d.controller_type == "org")
        .map(|d| i64::from(d.control_bps))
        .sum();
    let share_bps =
        i32::try_from(player_control * 10_000 / (i64::from(total_districts.max(1)) * 10_000))
            .unwrap_or(0);
    let pack = seed_pack();
    let district_name = |id: &str| -> String {
        pack.districts
            .iter()
            .find(|def| def.id == id)
            .map(|def| def.name.clone())
            .unwrap_or_else(|| id.to_owned())
    };
    let districts: Vec<DistrictView> = save
        .districts
        .iter()
        .map(|d| {
            let def = pack.districts.iter().find(|def| def.id == d.district_id);
            let share = def.map(|def| def.city_share_bps).unwrap_or(0);
            let base_opportunity_bps = def.map(|def| def.opportunity_bps).unwrap_or(10_000);
            let (adjacency_bonus_bps, adjacent_controlled_names) =
                adjacency_bonus_for_save(&pack, save, &d.district_id);
            let adjacency_label = if adjacent_controlled_names.is_empty() {
                "Your crew controls no bordering district. No adjacency bonus.".to_owned()
            } else {
                let count = adjacent_controlled_names.len();
                format!(
                    "Your crew controls {count} bordering {} ({}): +{} business opportunity.",
                    if count == 1 { "district" } else { "districts" },
                    adjacent_controlled_names.join(", "),
                    format_bps_percent(adjacency_bonus_bps)
                )
            };
            let block_reason = match def {
                Some(def) => claim_block_reason(save, def, d, cash_cents),
                None => Some("This district is not in the content pack.".to_owned()),
            };
            let guards = save.guard_posts.get(&d.district_id).copied().unwrap_or(0);
            let guard_slots = crate::campaign::guard_slots(save);
            let guard_block_reason = if d.controller_type != "org" {
                Some("You can only station guards in a district your crew controls.".to_owned())
            } else if guards >= guard_slots {
                Some(format!(
                    "{} already has the maximum of {} guard posts.",
                    d.name, guard_slots
                ))
            } else {
                None
            };
            let defense = crate::rivals::player_defense(save, &d.district_id);
            let risk = crate::rivals::district_risk(save, &pack, &d.district_id, defense.score);
            let roster_wage_cents: i64 = crate::rivals::guard_roster_views(save, &d.district_id)
                .iter()
                .map(|officer| officer.wage_cents)
                .sum();
            DistrictView {
                id: d.district_id.clone(),
                name: d.name.clone(),
                district_type_label: def
                    .map(|def| format!("{:?}", def.district_type))
                    .unwrap_or_else(|| "District".to_owned()),
                description: def.map(|def| def.description.clone()).unwrap_or_default(),
                control_bps: d.control_bps,
                controller_name: d.controller_name.clone(),
                controlled_by_player: d.controller_type == "org",
                controller_rival_id: if d.controller_type == "ai" {
                    d.controller_org_id.clone()
                } else {
                    None
                },
                controller_crest_color: crate::rivals::controller_crest_color(save, &pack, d),
                claim_cost_cents: def.map(|def| def.claim_cost_cents).unwrap_or(0),
                claim_cost_display: format_cents(def.map(|def| def.claim_cost_cents).unwrap_or(0)),
                city_share_bps: share,
                city_share_display: format!("{}.{}%", share / 100, (share % 100) / 10),
                opportunity_bps: base_opportunity_bps.saturating_add(adjacency_bonus_bps),
                base_output_display: format!(
                    "{}/day",
                    format_cents(def.map(|def| def.base_output_cents_per_day).unwrap_or(0))
                ),
                adjacent_names: def
                    .map(|def| def.adjacent.iter().map(|id| district_name(id)).collect())
                    .unwrap_or_default(),
                base_opportunity_bps,
                adjacency_bonus_bps,
                adjacent_controlled_names,
                adjacency_label,
                can_claim: block_reason.is_none(),
                claim_block_reason: block_reason,
                guards,
                max_guards: guard_slots,
                guard_wage_cents: roster_wage_cents,
                guard_wage_display: format!("{}/day", format_cents(roster_wage_cents)),
                can_guard: guard_block_reason.is_none(),
                guard_block_reason,
                defense_score: defense.score,
                defense_breakdown: defense.breakdown,
                risk_level: risk.level.to_owned(),
                risk_label: risk.label.to_owned(),
                risk_detail: risk.detail,
                top_threat_rival_name: risk.top_rival_name,
                guard_options: crate::rivals::guard_option_views(),
                heat: crate::police::district_heat(save, &d.district_id),
                heat_level: crate::police::heat_level(crate::police::district_heat(
                    save,
                    &d.district_id,
                ))
                .to_owned(),
                heat_label: crate::police::heat_label(crate::police::district_heat(
                    save,
                    &d.district_id,
                )),
            }
        })
        .collect();
    let mut exposure: Vec<ExposureView> = districts
        .iter()
        .filter(|district| district.controlled_by_player)
        .map(|district| ExposureView {
            district_id: district.id.clone(),
            district_name: district.name.clone(),
            guards: district.guards,
            max_guards: district.max_guards,
            guard_wage_display: district.guard_wage_display.clone(),
            defense_score: district.defense_score,
            risk_score: crate::rivals::district_risk_score(
                save,
                &pack,
                &district.id,
                district.defense_score,
            ),
            risk_level: district.risk_level.clone(),
            risk_label: district.risk_label.clone(),
            risk_detail: district.risk_detail.clone(),
            top_threat_rival_name: district.top_threat_rival_name.clone(),
            can_guard: district.can_guard,
            guard_block_reason: district.guard_block_reason.clone(),
        })
        .collect();
    exposure.sort_by(|a, b| {
        b.risk_score
            .cmp(&a.risk_score)
            .then_with(|| a.district_id.cmp(&b.district_id))
    });
    let rivals = crate::rivals::rival_views(save, &pack);
    let war_log = crate::rivals::war_record_views(save);
    let territory = TerritoryView {
        share_bps,
        share_display: {
            let tenths = (share_bps + 5) / 10;
            format!("{}.{}%", tenths / 10, tenths % 10)
        },
        controlled_districts: controlled,
        total_districts,
        summary: format!(
            "Your crew controls {controlled} of {total_districts} districts in {info_city}. The rest are held by rivals or unclaimed."
        ),
        districts,
        rivals,
        exposure,
        war_log,
    };

    // Events and activity, driven by the world clock.
    let now_tick = save.tick;
    let events: Vec<EventView> = save
        .events
        .iter()
        .map(|e| {
            let remaining = e.ends_tick.saturating_sub(now_tick);
            let active = remaining > 0;
            EventView {
                id: e.id,
                def_id: e.def_id.clone(),
                title: e.name.clone(),
                description: e.description.clone(),
                scope_label: e.scope.clone(),
                style: e.style.clone(),
                thumbnail_id: e.thumbnail_id.clone(),
                ends_tick: e.ends_tick,
                ends_in_seconds: remaining.saturating_mul(60),
                ends_in_display: if active {
                    format!("Ends in {}", format_duration(remaining * 60))
                } else {
                    "Ended".to_owned()
                },
                active,
            }
        })
        .collect();
    let activity: Vec<ActivityView> = save
        .activity
        .iter()
        .rev()
        .take(6)
        .map(|a| ActivityView {
            id: a.id,
            kind: a.kind.clone(),
            icon: a.icon.clone(),
            accent: a.accent.clone(),
            title: a.title.clone(),
            detail: a.detail.clone(),
            at_tick: a.at_tick,
            time_label: format_ago(now_tick, a.at_tick),
        })
        .collect();

    let xp_value = save.character.xp;
    let rank = CriminalRank::from_xp(xp_value);
    let next_rank = rank.next();
    let next_rank_xp = next_rank.map(|r| r.min_xp());
    let next_level = (save.character.level + 1).min(me_core::MAX_LEVEL);
    let xp_next_level = xp_for_level(next_level).unwrap_or(save.character.xp);
    let prev_level_xp = xp_for_level(save.character.level).unwrap_or(0);
    let level_progress = if xp_next_level > prev_level_xp {
        bps_of(
            save.character.xp.saturating_sub(prev_level_xp),
            xp_next_level - prev_level_xp,
        )
    } else {
        10_000
    };

    let energy_max = crate::campaign::energy_max(save);
    let active_title = crate::campaign::active_title(save);
    let (next_moves, return_hooks) =
        crate::next_moves::build_next_moves(save, &me_content::seed_pack());
    let campaign_tracks = crate::campaign::track_views(save);
    let loyalty_panel = crate::next_moves::build_loyalty_panel(save);
    let respect_panel = crate::next_moves::build_respect_panel(save);

    let attribute_points = attribute_points_for_level(save.character.level).unwrap_or(0);
    let skill_points = skill_points_for_level(save.character.level).unwrap_or(0);

    let attributes: Vec<AttributeView> = ALL_ATTRIBUTES
        .iter()
        .map(|attribute| {
            let id = attribute_id(*attribute);
            AttributeView {
                id: id.to_owned(),
                label: attribute_label(*attribute).to_owned(),
                value: save
                    .character
                    .attributes
                    .get(id)
                    .copied()
                    .unwrap_or(MIN_ATTRIBUTE),
            }
        })
        .collect();

    let wanted = wanted_level(save.character.heat);
    let net_worth_cents = cash_cents
        + bank_cents
        + yours.iter().map(|b| b.purchase_cents).sum::<i64>()
        + save
            .properties
            .iter()
            .map(|p| p.purchase_cents)
            .sum::<i64>();

    let organization = save.organization.as_ref().map(|org| OrganizationView {
        id: org.id.clone(),
        name: org.name.clone(),
        tag: org.tag.clone(),
        member_count,
        respect: org.respect,
        leader_name: org
            .members
            .iter()
            .find(|m| m.leader)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| save.character.name.clone()),
        crest_id: org.crest_id.clone(),
        home_district: home_district_name.clone(),
        members: org
            .members
            .iter()
            .map(|m| MemberView {
                name: m.name.clone(),
                rank_name: m.rank_name.clone(),
                leader: m.leader,
            })
            .collect(),
    });

    let tokens = save.character.tokens;
    let tokens_goal = TOKENS_GOAL.max(tokens.saturating_add(1));
    let day = day_of(me_core::Tick::from_ticks(save.tick));
    let week = week_of(me_core::Tick::from_ticks(save.tick));
    let season = season_of(me_core::Tick::from_ticks(save.tick));
    // World time moves with the wall clock; the next tick lands on the next
    // whole minute of saved world time.
    let next_tick_seconds = 60 - ((save.now_ms % TICK_MS) / 1000).min(59);
    let next_day_seconds = ticks_until_next_day(Tick::from_ticks(save.tick)) * 60;

    let unread = save.notifications.iter().filter(|n| !n.read).count();
    let notifications = NotificationsView {
        unread: u32::try_from(unread).unwrap_or(u32::MAX),
        items: save
            .notifications
            .iter()
            .map(|n| NotificationView {
                id: n.id.clone(),
                kind: n.kind.clone(),
                title: n.title.clone(),
                read: n.read,
            })
            .collect(),
    };

    let share_display = territory.share_display.clone();
    DashboardView {
        world: WorldView {
            id: save.world_id.clone(),
            name: save.world_name.clone(),
            mode: save.mode.clone(),
            city_id: save.character.city_id.clone(),
            city_name: save.world_name.clone(),
            district_name: home_district_name.clone(),
            tick: save.tick,
            now_ms: save.now_ms,
            day,
            week,
            season,
            season_label: format!("Season {}", season + 1),
            next_tick_seconds,
            next_day_seconds,
            weather: WeatherView {
                code: save.weather.code.clone(),
                label: save.weather.label.clone(),
                temp_c: save.weather.temp_c,
                display: format!("{}, {}°C", save.weather.label, save.weather.temp_c),
            },
        },
        player: PlayerView {
            id: save.player.player_id.clone(),
            display_name: save.player.display_name.clone(),
            role: save.player.role.clone(),
        },
        character: CharacterView {
            id: save.character.id.clone(),
            name: save.character.name.clone(),
            background: save.character.background.clone(),
            background_label: background_label(&save.character.background),
            portrait_id: save.character.portrait_id.clone(),
            rank_id: rank.id().to_owned(),
            rank_name: rank_display(rank),
            rank_index: rank.index(),
            next_rank_name: next_rank.map(rank_display),
            title: active_title.clone(),
            xp: save.character.xp,
            xp_for_next_rank: next_rank_xp,
            level: save.character.level,
            xp_for_next_level: xp_next_level,
            xp_progress_bps: level_progress,
            attribute_points,
            skill_points,
            reputation: save.character.reputation,
            loyalty_bps: save.character.loyalty_bps,
            heat: save.character.heat,
            wanted_level: wanted,
            jailed: save.character.jail_until_tick > save.tick,
            jail_remaining_display: if save.character.jail_until_tick > save.tick {
                Some(format!(
                    "{} left",
                    format_duration((save.character.jail_until_tick - save.tick) * 60)
                ))
            } else {
                None
            },
            home_district: home_district_name,
            attributes,
            profile_rows: profile_rows(
                save,
                &cash_display,
                respect,
                member_count,
                active_title.as_deref(),
            ),
        },
        resources: ResourcesView {
            cash_cents,
            cash_display,
            cash_per_hour_cents: per_hour_total,
            cash_per_hour_display: format_cents_per_hour(per_hour_total),
            tokens,
            tokens_display: tokens.to_string(),
            respect,
            respect_display: respect.to_string(),
            loyalty_bps: save.character.loyalty_bps,
            loyalty_display: format!("{}% Loyalty", save.character.loyalty_bps / 100),
            energy: save.energy,
            energy_max,
            energy_display: format!("{} / {}", save.energy, energy_max),
            energy_regen_display: format!("+{} / min", crate::campaign::ENERGY_PER_TICK),
        },
        progression: ProgressionView {
            title: "Empire Progression".to_owned(),
            blurb: "Earned by playing. Never bought.".to_owned(),
            tokens,
            tokens_goal,
            tokens_display: format!("{tokens} / {tokens_goal}"),
            tokens_progress_bps: bps_of(u64::from(tokens), u64::from(tokens_goal)),
            xp: save.character.xp,
            xp_next_rank: next_rank_xp,
            xp_display: match next_rank_xp {
                Some(next_xp) => format!("{xp_value} / {next_xp} XP"),
                None => format!("{xp_value} XP · top rank"),
            },
            xp_progress_bps: level_progress,
        },
        organization,
        businesses,
        properties: properties.clone(),
        counts: CountsView {
            businesses: u32::try_from(yours.len()).unwrap_or(0),
            properties: u32::try_from(properties.len()).unwrap_or(0),
            crimes_done: save.crimes_done,
            arrests: save.arrests,
        },
        territory,
        police: crate::police::build_police_view(save),
        run: crate::run::build_run_view(save),
        events,
        activity,
        stats: vec![
            StatView {
                key: "cash".to_owned(),
                label: "Cash".to_owned(),
                value: format_cents(cash_cents),
                icon: "dollar".to_owned(),
                accent: "cash".to_owned(),
            },
            StatView {
                key: "net_worth".to_owned(),
                label: "Net worth".to_owned(),
                value: format_cents(net_worth_cents),
                icon: "gem".to_owned(),
                accent: "cyan".to_owned(),
            },
            StatView {
                key: "territory".to_owned(),
                label: "Territory".to_owned(),
                value: format!("{} · {controlled} of {total_districts}", share_display),
                icon: "map".to_owned(),
                accent: "crimson".to_owned(),
            },
            StatView {
                key: "businesses".to_owned(),
                label: "Businesses".to_owned(),
                value: format!(
                    "{} owned · {}",
                    yours.len(),
                    format_cents(daily_income_cents)
                ),
                icon: "briefcase".to_owned(),
                accent: "gold".to_owned(),
            },
            StatView {
                key: "wanted".to_owned(),
                label: "Wanted level".to_owned(),
                value: if wanted == 0 {
                    "Clean · heat 0".to_owned()
                } else {
                    format!("Level {wanted} · heat {}", save.character.heat)
                },
                icon: "shield".to_owned(),
                accent: "police".to_owned(),
            },
            StatView {
                key: "notoriety".to_owned(),
                label: "Notoriety".to_owned(),
                value: format!(
                    "{} · {}",
                    save.notoriety,
                    crate::police::notoriety_label(save.notoriety)
                ),
                icon: "shield".to_owned(),
                accent: "police".to_owned(),
            },
        ],
        chat: ChatView {
            connected: false,
            status_label: "Solo world".to_owned(),
            message: "Chat needs a connected world.".to_owned(),
            hint: "Host or join a multiplayer world to chat.".to_owned(),
        },
        notifications,
        next_moves,
        return_hooks,
        campaign_tracks,
        loyalty_panel,
        respect_panel,
    }
}

impl std::fmt::Debug for LoadedWorld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoadedWorld")
            .field("load", &self.load)
            .finish_non_exhaustive()
    }
}

/// Verify an existing world file, for tests and diagnostics.
pub fn verify_world_file(path: &Path) -> Result<(), StoreError> {
    verify_database(path)
}
