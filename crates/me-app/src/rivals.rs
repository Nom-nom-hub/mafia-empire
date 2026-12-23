//! Rival organizations: read model, daily claim decision and the press action.
//!
//! The roster, crest colours, temperaments, starting cash and preferred
//! district types come from `me-content`. This module applies the pure rules
//! from `me-core::rivals` at day boundaries and records every rival claim in
//! the ledger, district history, tick log and notification list.

use std::path::Path;

use me_content::catalogue::{
    GUARD_MAX_PER_DISTRICT, GUARD_WAGE_CENTS_PER_DAY, RIVAL_CREW_HELPER_WEIGHT,
    RIVAL_CREW_INTIMIDATION_WEIGHT, RIVAL_CREW_MEMBER_WEIGHT, RIVAL_CREW_MUSCLE_BASE,
    RIVAL_CREW_STRENGTH_DIVISOR, RIVAL_GUARD_DEFENSE_WEIGHT, RIVAL_RAID_ATTACK_JITTER_MAX,
    RIVAL_RAID_DEFENSE_JITTER_MAX, RIVAL_RAID_HELD_CONTROL_LOSS_BPS, RIVAL_RAID_HELD_MARGIN,
    RIVAL_RAID_MIN_CONTROL_BPS, RIVAL_RAID_PLAYER_BIZ_WEIGHT, RIVAL_RAID_PLAYER_TIER_WEIGHT,
    RIVAL_RAID_PRESSED_BONUS, RIVAL_RAID_REPELLED_MARGIN, RIVAL_RAID_RIVAL_BIZ_WEIGHT,
    RIVAL_RAID_RIVAL_TIER_WEIGHT, RIVAL_UPGRADE_AGGRESSIVE_BONUS, RIVAL_UPGRADE_CAUTIOUS_BONUS,
    RIVAL_UPGRADE_COMMERCIAL_BONUS, RIVAL_UPGRADE_RESERVE_CENTS, RIVAL_UPGRADE_SCORE_BASE,
    RIVAL_UPGRADE_SCORE_JITTER_MAX, RIVAL_UPGRADE_TERRITORIAL_BONUS,
};
use me_content::kinds::{AiOrgTemplateDef, ContentPack, DistrictType};
use me_content::seed_pack;
use me_core::business::MAX_BUSINESS_TIER;
use me_core::rivals::{
    CLAIM_SCORE_BORDERS_OWN, CLAIM_SCORE_MAX_EXTRA_BORDERS, CLAIM_SCORE_PER_EXTRA_BORDER,
    CLAIM_SCORE_PLAYER_TARGET, CLAIM_SCORE_PREFERRED_TYPE, CLAIM_SCORE_PRESSED_PLAYER_TARGET,
    RIVAL_PRESS_DAYS, RIVAL_STANCE_WINDOW_TICKS, RaidOutcome, RivalStance, RivalTemperament,
    claim_cadence_days, days_until, raid_outcome, recent_claim_count, stance_for,
};
use me_core::rng::{RngDomain, RngStream};
use me_core::territory::CONTROL_FULL_BPS;
use me_core::time::{TICK_MS, TICKS_PER_DAY, Tick, day_of};
use me_store::repo::assets::{DistrictRow, upsert_district};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::ledger_ops::{
    INCOME_SOURCE, SINK_ACCOUNT, TransferRequest, balance_or_zero, ensure_income_source,
    ensure_sink, persist_world, post_transfer, push_activity, push_notification,
};
use crate::proof::AppError;
use crate::world::{
    AiOrganizationSave, BusinessSave, CITY_ACCOUNT, DashboardView, DistrictHistorySave,
    RaidHistorySave, RivalStateSave, RivalView, WorldError, WorldSave, build_dashboard,
    business_net_with_roles, business_role_income, business_upgrade_cost,
    district_opportunity_with_adjacency, district_type_label, format_ago, format_cents,
    load_and_advance, role_counts_for, role_total,
};

// ---------------------------------------------------------------------------
// Press DTOs
// ---------------------------------------------------------------------------

/// Request body for `press_rival`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PressRivalRequest {
    pub rival_id: String,
}

/// Result notice of a successful press.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PressRivalNotice {
    /// Always `press`.
    pub action: String,
    pub rival_id: String,
    pub rival_name: String,
    pub title: String,
    pub message: String,
    pub pressed_until_tick: u64,
    pub pressed_days: u32,
    pub state_hash: String,
}

/// Press result: the notice and the fresh dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PressRivalResult {
    pub notice: PressRivalNotice,
    pub dashboard: Box<DashboardView>,
}

// ---------------------------------------------------------------------------
// Guard DTOs
// ---------------------------------------------------------------------------

/// Request body for `guard_district`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardDistrictRequest {
    pub district_id: String,
}

/// Result notice of a successful guard posting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardDistrictNotice {
    /// Always `guard`.
    pub action: String,
    pub district_id: String,
    pub district_name: String,
    pub title: String,
    pub message: String,
    pub guards: u32,
    pub max_guards: u32,
    pub defense_score: i32,
    pub guard_wage_cents: i64,
    pub guard_wage_display: String,
    pub state_hash: String,
}

/// Guard result: the notice and the fresh dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardDistrictResult {
    pub notice: GuardDistrictNotice,
    pub dashboard: Box<DashboardView>,
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn district_type_from_id(id: &str) -> Option<DistrictType> {
    DistrictType::ALL
        .into_iter()
        .find(|item| district_type_id(*item) == id)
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

fn template_for<'a>(
    pack: &'a ContentPack,
    ai: &AiOrganizationSave,
) -> Option<&'a AiOrgTemplateDef> {
    pack.ai_org_templates
        .iter()
        .find(|template| template.id == ai.template_id)
}

fn state_for<'a>(save: &'a WorldSave, rival_id: &str) -> Option<&'a RivalStateSave> {
    save.rival_states
        .iter()
        .find(|state| state.rival_id == rival_id)
}

fn temperament_for(pack: &ContentPack, ai: &AiOrganizationSave) -> RivalTemperament {
    template_for(pack, ai)
        .map(|template| template.temperament)
        .or_else(|| RivalTemperament::from_id(&ai.personality))
        .unwrap_or(RivalTemperament::Cautious)
}

fn preferred_type_for(
    pack: &ContentPack,
    ai: &AiOrganizationSave,
    state: Option<&RivalStateSave>,
) -> Option<DistrictType> {
    state
        .and_then(|state| district_type_from_id(&state.preferred_district_type))
        .or_else(|| template_for(pack, ai).map(|template| template.preferred_district_type))
}

fn crest_for(
    pack: &ContentPack,
    ai: &AiOrganizationSave,
    state: Option<&RivalStateSave>,
) -> String {
    state
        .map(|state| state.crest_color.clone())
        .filter(|color| !color.is_empty())
        .or_else(|| template_for(pack, ai).map(|template| template.crest_color.clone()))
        .unwrap_or_else(|| "#b22234".to_owned())
}

fn treasury_for(save: &WorldSave, ai: &AiOrganizationSave) -> i64 {
    let account = format!("org:{}", ai.id);
    let balance = balance_or_zero(&save.ledger, &account);
    if save
        .ledger
        .has_account(&me_core::AccountId::from(account.as_str()))
    {
        balance
    } else {
        ai.treasury_cents
    }
}

fn owned_district_ids(save: &WorldSave, rival_id: &str) -> Vec<String> {
    save.districts
        .iter()
        .filter(|district| {
            district.controller_type == "ai"
                && district.controller_org_id.as_deref() == Some(rival_id)
        })
        .map(|district| district.district_id.clone())
        .collect()
}

/// Crest colour of the rival that holds a district, if a rival holds it.
pub(crate) fn controller_crest_color(
    save: &WorldSave,
    pack: &ContentPack,
    district: &crate::world::DistrictSave,
) -> Option<String> {
    if district.controller_type != "ai" {
        return None;
    }
    let rival_id = district.controller_org_id.as_deref()?;
    let ai = save.ai_organizations.iter().find(|ai| ai.id == rival_id)?;
    Some(crest_for(pack, ai, state_for(save, rival_id)))
}

/// Sync each rival's saved holdings list, district count and cash.
pub(crate) fn sync_rival_holdings(save: &mut WorldSave) {
    let owned: Vec<(String, Vec<String>)> = save
        .rival_states
        .iter()
        .map(|state| {
            (
                state.rival_id.clone(),
                owned_district_ids(save, &state.rival_id),
            )
        })
        .collect();
    for state in &mut save.rival_states {
        if let Some((_, ids)) = owned.iter().find(|(id, _)| *id == state.rival_id) {
            state.owned_district_ids = ids.clone();
        }
    }
    let counts: Vec<(String, u32, i64, u32)> = save
        .ai_organizations
        .iter()
        .map(|ai| {
            (
                ai.id.clone(),
                u32::try_from(owned_district_ids(save, &ai.id).len()).unwrap_or(u32::MAX),
                treasury_for(save, ai),
                rival_business_stats(save, &ai.id).0,
            )
        })
        .collect();
    for ai in &mut save.ai_organizations {
        if let Some((_, count, treasury, businesses)) =
            counts.iter().find(|(id, _, _, _)| *id == ai.id)
        {
            ai.districts_controlled = *count;
            ai.treasury_cents = *treasury;
            ai.businesses_owned = *businesses;
        }
    }
}

/// Count and total upgrade tiers of the businesses a rival owns.
pub(crate) fn rival_business_stats(save: &WorldSave, rival_id: &str) -> (u32, u32) {
    let mut count = 0u32;
    let mut tiers = 0u32;
    for business in &save.businesses {
        if business.owner_type == "org"
            && business.owner_id == rival_id
            && business.status == "operating"
        {
            count += 1;
            tiers = tiers.saturating_add(u32::from(business.tier));
        }
    }
    (count, tiers)
}

fn rival_business_summary(save: &WorldSave, rival_id: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    for business in &save.businesses {
        if business.owner_type == "org"
            && business.owner_id == rival_id
            && business.status == "operating"
        {
            parts.push(format!("{} · Tier {}", business.name, business.tier));
        }
    }
    if parts.is_empty() {
        "No businesses".to_owned()
    } else {
        parts.join(", ")
    }
}

fn outcome_label(id: &str) -> &'static str {
    match id {
        "repelled" => "Repelled",
        "held" => "Held with damage",
        "lost" => "District lost",
        _ => "Raid",
    }
}

/// Refresh every rival's short stance from recent player claims and presses.
pub(crate) fn refresh_stances(save: &mut WorldSave) {
    let tick = save.tick;
    let start = tick.saturating_sub(RIVAL_STANCE_WINDOW_TICKS);
    for state in &mut save.rival_states {
        state
            .player_claim_ticks
            .retain(|at| *at >= start && *at <= tick);
        let pressed = state.pressed_until_tick.is_some_and(|until| until > tick);
        let recent = recent_claim_count(&state.player_claim_ticks, tick);
        state.stance = stance_for(recent, pressed).id().to_owned();
    }
}

/// Record a player claim against rivals: taking their district or claiming
/// beside their holdings adds one recent claim mark.
pub(crate) fn record_player_claim(
    save: &mut WorldSave,
    tick: u64,
    previous_rival_id: Option<&str>,
    adjacent_ids: &[String],
) {
    let rival_ids: Vec<String> = save
        .rival_states
        .iter()
        .map(|s| s.rival_id.clone())
        .collect();
    for rival_id in rival_ids {
        let mut aggrieved = previous_rival_id == Some(rival_id.as_str());
        if !aggrieved {
            aggrieved = adjacent_ids.iter().any(|adjacent| {
                save.districts.iter().any(|district| {
                    district.district_id == *adjacent
                        && district.controller_type == "ai"
                        && district.controller_org_id.as_deref() == Some(rival_id.as_str())
                })
            });
        }
        if aggrieved
            && let Some(state) = save
                .rival_states
                .iter_mut()
                .find(|state| state.rival_id == rival_id)
        {
            state.player_claim_ticks.push(tick);
        }
    }
    refresh_stances(save);
}

/// Fill rival state for older saves from the AI organizations and districts.
pub(crate) fn upgrade_rivals(save: &mut WorldSave) {
    let pack = seed_pack();
    // Drop state entries that no longer match an AI organization.
    save.rival_states.retain(|state| {
        save.ai_organizations
            .iter()
            .any(|ai| ai.id == state.rival_id)
    });
    let known: Vec<String> = save
        .rival_states
        .iter()
        .map(|state| state.rival_id.clone())
        .collect();
    let additions: Vec<RivalStateSave> = save
        .ai_organizations
        .iter()
        .filter(|ai| !known.contains(&ai.id))
        .map(|ai| {
            let template = template_for(&pack, ai);
            let preferred = template
                .map(|template| template.preferred_district_type)
                .unwrap_or(DistrictType::Docks);
            RivalStateSave {
                rival_id: ai.id.clone(),
                crest_color: template
                    .map(|template| template.crest_color.clone())
                    .unwrap_or_else(|| "#b22234".to_owned()),
                preferred_district_type: district_type_id(preferred).to_owned(),
                owned_district_ids: owned_district_ids(save, &ai.id),
                player_claim_ticks: Vec::new(),
                pressed_until_tick: None,
                stance: "neutral".to_owned(),
            }
        })
        .collect();
    if !additions.is_empty() {
        // Keep template order when the AI organizations are in template order.
        let mut combined = save.rival_states.clone();
        combined.extend(additions);
        combined.sort_by_key(|state| {
            save.ai_organizations
                .iter()
                .position(|ai| ai.id == state.rival_id)
                .unwrap_or(usize::MAX)
        });
        save.rival_states = combined;
    }
    // Old saves did not store rival businesses in the save. Add them so the
    // rival economy works after upgrade; business staff and net are filled by
    // the loader after this step.
    for (index, ai) in save.ai_organizations.iter().enumerate() {
        let biz_id = format!("biz-ai-{}", index + 1);
        if save.businesses.iter().any(|business| business.id == biz_id) || ai.businesses_owned == 0
        {
            continue;
        }
        let Some(template) = template_for(&pack, ai) else {
            continue;
        };
        let Some(def) = template.preferred_industries.iter().find_map(|industry| {
            pack.businesses.iter().find(|b| {
                b.industry == *industry
                    && b.id != "corner_bar"
                    && template.starting_cash_cents >= b.purchase_cost_cents
            })
        }) else {
            continue;
        };
        let district_id = save
            .districts
            .iter()
            .find(|district| {
                district.controller_type == "ai"
                    && district.controller_org_id.as_deref() == Some(ai.id.as_str())
            })
            .map(|district| district.district_id.clone())
            .unwrap_or_else(|| HOME_DISTRICT_FOR_SAVE.to_owned());
        save.businesses.push(BusinessSave {
            id: biz_id,
            def_id: def.id.clone(),
            name: def.name.clone(),
            owner_type: "org".to_owned(),
            owner_id: ai.id.clone(),
            district_id,
            tier: 0,
            status: "operating".to_owned(),
            purchase_cents: def.purchase_cost_cents,
            net_cents_per_day: 0,
            acquired_tick: 0,
        });
    }
    let player_district_ids: Vec<String> = save
        .districts
        .iter()
        .filter(|district| district.controller_type == "org")
        .map(|district| district.district_id.clone())
        .collect();
    save.guard_posts
        .retain(|district_id, guards| *guards > 0 && player_district_ids.contains(district_id));
    refresh_stances(save);
    sync_rival_holdings(save);
}

const HOME_DISTRICT_FOR_SAVE: &str = "lantern_quarter";

// ---------------------------------------------------------------------------
// Raid maths and exposure
// ---------------------------------------------------------------------------

/// Defence inputs for one player-controlled district, before raid rolls.
pub(crate) struct PlayerDefense {
    pub crew_muscle: i32,
    pub businesses: u32,
    pub tiers: u32,
    pub guards: u32,
    pub score: i32,
    pub breakdown: String,
}

fn count_label(count: u32, one: &str, many: &str) -> String {
    if count == 1 {
        format!("{count} {one}")
    } else {
        format!("{count} {many}")
    }
}

/// Crew muscle in a district: only the crew's home district has crew on hand.
fn crew_muscle(save: &WorldSave, district_id: &str) -> i32 {
    let home = save.character.district_id == district_id
        || save
            .organization
            .as_ref()
            .is_some_and(|org| org.home_district_id == district_id);
    if !home {
        return 0;
    }
    let strength = i32::from(
        save.character
            .attributes
            .get("strength")
            .copied()
            .unwrap_or(0),
    ) / RIVAL_CREW_STRENGTH_DIVISOR.max(1);
    let intimidation = i32::from(save.skills.get("intimidation").copied().unwrap_or(0));
    let helpers = i32::try_from(save.helpers.len()).unwrap_or(i32::MAX);
    let members = i32::try_from(
        save.organization
            .as_ref()
            .map(|org| org.members.len())
            .unwrap_or(0),
    )
    .unwrap_or(i32::MAX);
    RIVAL_CREW_MUSCLE_BASE
        + strength
        + intimidation * RIVAL_CREW_INTIMIDATION_WEIGHT
        + helpers * RIVAL_CREW_HELPER_WEIGHT
        + members * RIVAL_CREW_MEMBER_WEIGHT
}

fn player_business_stats(save: &WorldSave, district_id: &str) -> (u32, u32) {
    let org_id = save.organization.as_ref().map(|org| org.id.as_str());
    let mut count = 0u32;
    let mut tiers = 0u32;
    for business in &save.businesses {
        let owned = (business.owner_type == "character" && business.owner_id == save.character.id)
            || (business.owner_type == "org" && Some(business.owner_id.as_str()) == org_id);
        if owned && business.district_id == district_id {
            count += 1;
            tiers = tiers.saturating_add(u32::from(business.tier));
        }
    }
    (count, tiers)
}

/// Raid defence of one district before the seeded defence roll.
pub(crate) fn player_defense(save: &WorldSave, district_id: &str) -> PlayerDefense {
    let crew_muscle = crew_muscle(save, district_id);
    let (businesses, tiers) = player_business_stats(save, district_id);
    let guards = save
        .guard_posts
        .get(district_id)
        .copied()
        .unwrap_or(0)
        .min(GUARD_MAX_PER_DISTRICT);
    let business_score = i32::try_from(businesses)
        .unwrap_or(i32::MAX)
        .saturating_mul(RIVAL_RAID_PLAYER_BIZ_WEIGHT);
    let tier_score = i32::try_from(tiers)
        .unwrap_or(i32::MAX)
        .saturating_mul(RIVAL_RAID_PLAYER_TIER_WEIGHT);
    let guard_score = i32::try_from(guards)
        .unwrap_or(i32::MAX)
        .saturating_mul(RIVAL_GUARD_DEFENSE_WEIGHT);
    let score = crew_muscle
        .saturating_add(business_score)
        .saturating_add(tier_score)
        .saturating_add(guard_score);
    let home = save.character.district_id == district_id
        || save
            .organization
            .as_ref()
            .is_some_and(|org| org.home_district_id == district_id);
    let crew_text = if home {
        format!("crew muscle {crew_muscle} (home district)")
    } else {
        "crew muscle 0 (crew is based in another district)".to_owned()
    };
    let breakdown = format!(
        "{crew_text} + {} ({business_score}) + {} ({tier_score}) + {} ({guard_score}) = {score} defence.",
        count_label(businesses, "player business", "player businesses"),
        count_label(tiers, "upgrade tier", "upgrade tiers"),
        count_label(guards, "guard", "guards"),
    );
    PlayerDefense {
        crew_muscle,
        businesses,
        tiers,
        guards,
        score,
        breakdown,
    }
}

fn rival_attack_base(
    save: &WorldSave,
    ai: &AiOrganizationSave,
    temperament: RivalTemperament,
) -> (i32, u32, u32) {
    let (businesses, tiers) = rival_business_stats(save, &ai.id);
    let score = temperament
        .aggression()
        .saturating_add(
            i32::try_from(businesses)
                .unwrap_or(i32::MAX)
                .saturating_mul(RIVAL_RAID_RIVAL_BIZ_WEIGHT),
        )
        .saturating_add(
            i32::try_from(tiers)
                .unwrap_or(i32::MAX)
                .saturating_mul(RIVAL_RAID_RIVAL_TIER_WEIGHT),
        );
    (score, businesses, tiers)
}

fn strongest_threat(
    save: &WorldSave,
    pack: &ContentPack,
) -> Option<(String, i32, RivalTemperament)> {
    let mut best: Option<(String, i32, RivalTemperament)> = None;
    for ai in &save.ai_organizations {
        let temperament = temperament_for(pack, ai);
        let (attack, _, _) = rival_attack_base(save, ai, temperament);
        if best.as_ref().is_none_or(|current| attack > current.1) {
            best = Some((ai.name.clone(), attack, temperament));
        }
    }
    best
}

/// Risk score: the strongest rival attack minus this district's defence.
pub(crate) fn district_risk_score(
    save: &WorldSave,
    pack: &ContentPack,
    _district_id: &str,
    defense_score: i32,
) -> i32 {
    strongest_threat(save, pack)
        .map(|(_, attack, _)| attack.saturating_sub(defense_score))
        .unwrap_or(0)
}

/// Plain risk assessment for one player district before raid rolls.
pub(crate) struct DistrictRisk {
    pub level: &'static str,
    pub label: &'static str,
    pub detail: String,
    pub top_rival_name: Option<String>,
}

pub(crate) fn district_risk(
    save: &WorldSave,
    pack: &ContentPack,
    _district_id: &str,
    defense_score: i32,
) -> DistrictRisk {
    let Some((name, attack, temperament)) = strongest_threat(save, pack) else {
        return DistrictRisk {
            level: "low",
            label: "Low risk",
            detail: "No rival crews are active in this city.".to_owned(),
            top_rival_name: None,
        };
    };
    let outcome = raid_outcome(
        attack,
        defense_score,
        RIVAL_RAID_REPELLED_MARGIN,
        RIVAL_RAID_HELD_MARGIN,
    );
    let (level, label, phrase) = match outcome {
        RaidOutcome::Lost => (
            "high",
            "High risk",
            "A raid would likely take the district.",
        ),
        RaidOutcome::Held => (
            "medium",
            "Some risk",
            "A raid would likely hold with damage.",
        ),
        RaidOutcome::Repelled => ("low", "Low risk", "A raid would likely be repelled."),
    };
    let detail = format!(
        "Top threat: {name} ({}, attack {attack}) against your defence {defense_score}. {phrase}",
        temperament.label()
    );
    DistrictRisk {
        level,
        label,
        detail,
        top_rival_name: Some(name),
    }
}

// ---------------------------------------------------------------------------
// Read model
// ---------------------------------------------------------------------------

fn plural_days(days: u32) -> &'static str {
    if days == 1 { "day" } else { "days" }
}

fn stance_detail(rival_name: &str, stance: RivalStance, recent: u32, pressed_days: u32) -> String {
    if stance == RivalStance::Hostile && pressed_days > 0 && recent == 0 {
        return format!(
            "Pressed: hostile for {} more {}. They claim every day and target your districts first. Hostile rivals may raid one of your districts each day.",
            pressed_days,
            plural_days(pressed_days)
        );
    }
    match stance {
        RivalStance::Neutral => format!(
            "Neutral: no recent claims against {rival_name}. They claim at their normal rate and do not raid."
        ),
        RivalStance::Wary => {
            "Wary: your crew made 1 recent claim against or beside their land. They do not raid while wary.".to_owned()
        }
        RivalStance::Hostile => {
            if pressed_days > 0 {
                format!(
                    "Hostile: pressed for {} more {} and {} recent {} by your crew against or beside their land. Hostile rivals may raid one of your districts each day.",
                    pressed_days,
                    plural_days(pressed_days),
                    recent,
                    if recent == 1 { "claim" } else { "claims" }
                )
            } else {
                format!(
                    "Hostile: {recent} recent {} by your crew against or beside their land. Hostile rivals may raid one of your districts each day.",
                    if recent == 1 { "claim" } else { "claims" }
                )
            }
        }
    }
}

/// Build the rival list shown on the City Map, District detail and Wars.
pub(crate) fn rival_views(save: &WorldSave, pack: &ContentPack) -> Vec<RivalView> {
    save.ai_organizations
        .iter()
        .map(|ai| {
            let state = state_for(save, &ai.id);
            let temperament = temperament_for(pack, ai);
            let owned_ids = owned_district_ids(save, &ai.id);
            let owned_names: Vec<String> = owned_ids
                .iter()
                .map(|id| {
                    save.districts
                        .iter()
                        .find(|district| district.district_id == *id)
                        .map(|district| district.name.clone())
                        .unwrap_or_else(|| id.clone())
                })
                .collect();
            let preferred = preferred_type_for(pack, ai, state);
            let claim_ticks = state
                .map(|s| s.player_claim_ticks.as_slice())
                .unwrap_or(&[]);
            let recent = recent_claim_count(claim_ticks, save.tick);
            let until = state.and_then(|state| state.pressed_until_tick);
            let pressed = until.is_some_and(|until| until > save.tick);
            let pressed_days_left = days_until(until.unwrap_or(0), save.tick);
            let stance = stance_for(recent, pressed);
            let treasury = treasury_for(save, ai);
            let cadence_label = if pressed {
                "Pressed: claims every day".to_owned()
            } else {
                match temperament {
                    RivalTemperament::Aggressive => "Claims every day".to_owned(),
                    RivalTemperament::Cautious => "Claims every 2 days".to_owned(),
                    RivalTemperament::Commercial => "Claims every 2 days".to_owned(),
                    RivalTemperament::Territorial => {
                        "Claims every day next to its own land".to_owned()
                    }
                }
            };
            let (biz_owned, biz_tiers) = rival_business_stats(save, &ai.id);
            let businesses_summary = rival_business_summary(save, &ai.id);
            let last_raid = save
                .raid_history
                .iter()
                .rev()
                .find(|raid| raid.rival_id == ai.id);
            let press_block_reason = if pressed {
                Some(format!(
                    "You are already pressing {}. Pressure ends in {} {}.",
                    ai.name,
                    pressed_days_left,
                    plural_days(pressed_days_left)
                ))
            } else {
                None
            };
            RivalView {
                id: ai.id.clone(),
                template_id: ai.template_id.clone(),
                name: ai.name.clone(),
                crest_color: crest_for(pack, ai, state),
                temperament: temperament.id().to_owned(),
                temperament_label: temperament.label().to_owned(),
                preferred_district_type_label: preferred
                    .map(|district_type| district_type_label(district_type).to_owned())
                    .unwrap_or_else(|| "Any".to_owned()),
                treasury_cents: treasury,
                treasury_display: format_cents(treasury),
                districts_held: u32::try_from(owned_ids.len()).unwrap_or(u32::MAX),
                owned_district_ids: owned_ids,
                owned_district_names: owned_names,
                stance: stance.id().to_owned(),
                stance_label: stance.label().to_owned(),
                stance_detail: stance_detail(&ai.name, stance, recent, pressed_days_left),
                pressed,
                pressed_days_left,
                claim_cadence_label: cadence_label,
                can_press: !pressed,
                press_block_reason,
                businesses_owned: biz_owned,
                business_tiers: biz_tiers,
                businesses_summary,
                last_raid_tick: last_raid.map(|raid| raid.at_tick),
                last_raid_time_label: last_raid.map(|raid| format_ago(save.tick, raid.at_tick)),
                last_raid_outcome: last_raid.map(|raid| raid.outcome.clone()),
                last_raid_outcome_label: last_raid
                    .map(|raid| outcome_label(&raid.outcome).to_owned()),
                last_raid_district_name: last_raid.map(|raid| raid.district_name.clone()),
                last_raid_reason: last_raid.map(|raid| raid.reason.clone()),
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Rival income, upgrades and guard wages
// ---------------------------------------------------------------------------

/// Post daily income for every operating rival business through the ledger
/// into the rival's pool, then charge its payroll from that pool. Deterministic
/// from the save state and tick.
pub(crate) fn post_rival_income(
    conn: &Connection,
    save: &mut WorldSave,
    tick: u64,
) -> Result<i64, AppError> {
    let pack = seed_pack();
    let day = me_core::time::day_of(Tick::from_ticks(tick));
    let now_ms = tick.saturating_mul(TICK_MS);
    let actor = save.character.id.clone();
    let rival_ids: Vec<String> = save
        .ai_organizations
        .iter()
        .map(|ai| ai.id.clone())
        .collect();
    let mut total_posted = 0i64;
    for rival_id in rival_ids {
        let account = format!("org:{rival_id}");
        let business_indices: Vec<usize> = save
            .businesses
            .iter()
            .enumerate()
            .filter(|(_, business)| {
                business.owner_type == "org"
                    && business.owner_id == rival_id
                    && business.status == "operating"
            })
            .map(|(index, _)| index)
            .collect();
        for index in business_indices {
            let business = save.businesses[index].clone();
            let Some(def) = pack
                .businesses
                .iter()
                .find(|def| def.id == business.def_id)
                .cloned()
            else {
                continue;
            };
            let mut counts = role_counts_for(save, &business, &def);
            if role_total(&counts) == 0 {
                continue;
            }
            let opportunity =
                district_opportunity_with_adjacency(&pack, save, &business.district_id);
            let income = business_role_income(&def, business.tier, &counts, opportunity)?;
            save.businesses[index].net_cents_per_day = income.net_cents;
            if income.income_posted_cents > 0 {
                ensure_income_source(&mut save.ledger, conn)?;
                let tx_id = format!("tick-{tick}-rival-biz-{}", business.id);
                let memo = format!("{} daily income", business.name);
                post_transfer(
                    &mut save.ledger,
                    conn,
                    &TransferRequest {
                        tx_id: &tx_id,
                        key: &tx_id,
                        from: INCOME_SOURCE,
                        to: &account,
                        cents: income.income_posted_cents,
                        kind: "business_income",
                        memo: &memo,
                        tick,
                        created_utc_ms: now_ms,
                        actor_id: &actor,
                    },
                )?;
                total_posted = total_posted.saturating_add(income.income_posted_cents);
            }
            // Payroll leaves the rival pool through the ledger.
            let mut changed = false;
            for role in &def.roles {
                let wage = role.wage_cents_per_day;
                if wage <= 0 {
                    continue;
                }
                let mut staff = counts.get(&role.id).copied().unwrap_or(0);
                let original = staff;
                for member in 1..=original {
                    let balance = balance_or_zero(&save.ledger, &account);
                    let pay = balance.min(wage);
                    if pay > 0 {
                        ensure_sink(&mut save.ledger, conn)?;
                        let tx_id = format!(
                            "tick-{tick}-rival-payroll-{}-{}-{member}",
                            business.id, role.id
                        );
                        let memo = format!("Business payroll: {} — {}", business.name, role.name);
                        post_transfer(
                            &mut save.ledger,
                            conn,
                            &TransferRequest {
                                tx_id: &tx_id,
                                key: &tx_id,
                                from: &account,
                                to: SINK_ACCOUNT,
                                cents: pay,
                                kind: "business_payroll",
                                memo: &memo,
                                tick,
                                created_utc_ms: now_ms,
                                actor_id: &actor,
                            },
                        )?;
                    }
                    if pay < wage {
                        staff = staff.saturating_sub(1);
                        changed = true;
                    }
                }
                if staff == 0 {
                    counts.remove(&role.id);
                } else {
                    counts.insert(role.id.clone(), staff);
                }
            }
            if changed {
                save.business_staff
                    .insert(business.id.clone(), role_total(&counts));
                save.business_role_staff.insert(business.id.clone(), counts);
            }
            conn.execute(
                "INSERT OR REPLACE INTO business_ledger_daily (
                    business_id, day, gross_cents, upkeep_cents, wages_cents, tax_cents, net_cents
                 ) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)",
                rusqlite::params![
                    business.id,
                    i64::try_from(day).unwrap_or(i64::MAX),
                    income.gross_cents,
                    income.upkeep_cents,
                    income.wages_cents,
                    income.net_cents
                ],
            )
            .map_err(me_store::StoreError::from)?;
        }
    }
    sync_rival_holdings(save);
    Ok(total_posted)
}

/// Charge daily guard wages from the player's wallet. A guard whose full wage
/// cannot be paid takes what is left and leaves the post.
pub(crate) fn pay_guard_wages(
    conn: &Connection,
    save: &mut WorldSave,
    tick: u64,
) -> Result<(i64, u32), AppError> {
    let wallet = save.character.cash_account.clone();
    let actor = save.character.id.clone();
    let now_ms = tick.saturating_mul(TICK_MS);
    let mut paid_total = 0i64;
    let mut lost_total = 0u32;
    let district_ids: Vec<String> = save.guard_posts.keys().cloned().collect();
    for district_id in district_ids {
        let guards = save.guard_posts.get(&district_id).copied().unwrap_or(0);
        if guards == 0 {
            save.guard_posts.remove(&district_id);
            continue;
        }
        let Some(district) = save
            .districts
            .iter()
            .find(|district| district.district_id == district_id)
        else {
            save.guard_posts.remove(&district_id);
            continue;
        };
        if district.controller_type != "org" {
            save.guard_posts.remove(&district_id);
            continue;
        }
        let name = district.name.clone();
        let mut remaining = guards;
        for guard_number in 1..=guards {
            let balance = balance_or_zero(&save.ledger, &wallet);
            let pay = balance.min(GUARD_WAGE_CENTS_PER_DAY);
            if pay > 0 {
                ensure_sink(&mut save.ledger, conn)?;
                let tx_id = format!("tick-{tick}-guard-wage-{district_id}-{guard_number}");
                let memo = format!("Guard wages: {name}");
                post_transfer(
                    &mut save.ledger,
                    conn,
                    &TransferRequest {
                        tx_id: &tx_id,
                        key: &tx_id,
                        from: &wallet,
                        to: SINK_ACCOUNT,
                        cents: pay,
                        kind: "guard_wage",
                        memo: &memo,
                        tick,
                        created_utc_ms: now_ms,
                        actor_id: &actor,
                    },
                )?;
                paid_total = paid_total.saturating_add(pay);
            }
            if pay < GUARD_WAGE_CENTS_PER_DAY {
                remaining = remaining.saturating_sub(1);
                lost_total = lost_total.saturating_add(1);
                push_activity(
                    save,
                    tick,
                    "territory",
                    "shield",
                    "crimson",
                    "Guard post left",
                    &format!(
                        "{}: a guard left because the {}/day wage could not be paid.",
                        name,
                        format_cents(GUARD_WAGE_CENTS_PER_DAY)
                    ),
                );
            }
        }
        if remaining == 0 {
            save.guard_posts.remove(&district_id);
        } else {
            save.guard_posts.insert(district_id, remaining);
        }
    }
    if paid_total > 0 {
        push_activity(
            save,
            tick,
            "territory",
            "shield",
            "gold",
            "Guard wages paid",
            &format!(
                "{} paid for guard posts at the day boundary.",
                format_cents(paid_total)
            ),
        );
    }
    Ok((paid_total, lost_total))
}

fn upgrade_temperament_bonus(temperament: RivalTemperament) -> i32 {
    match temperament {
        RivalTemperament::Commercial => RIVAL_UPGRADE_COMMERCIAL_BONUS,
        RivalTemperament::Cautious => RIVAL_UPGRADE_CAUTIOUS_BONUS,
        RivalTemperament::Territorial => RIVAL_UPGRADE_TERRITORIAL_BONUS,
        RivalTemperament::Aggressive => RIVAL_UPGRADE_AGGRESSIVE_BONUS,
    }
}

#[derive(Debug, Clone, Copy)]
struct UpgradeCandidate {
    rival_index: usize,
    business_index: usize,
    score: i32,
}

fn best_upgrade_candidate(
    pack: &ContentPack,
    save: &WorldSave,
    rival_index: usize,
    tick: u64,
    treasury: i64,
) -> Option<UpgradeCandidate> {
    let ai = save.ai_organizations.get(rival_index)?;
    let temperament = temperament_for(pack, ai);
    let mut best: Option<UpgradeCandidate> = None;
    for (business_index, business) in save.businesses.iter().enumerate() {
        if business.owner_type != "org"
            || business.owner_id != ai.id
            || business.status != "operating"
        {
            continue;
        }
        let Some(def) = pack.businesses.iter().find(|def| def.id == business.def_id) else {
            continue;
        };
        if business.tier >= MAX_BUSINESS_TIER {
            continue;
        }
        let next_tier = business.tier + 1;
        let Some(cost) = business_upgrade_cost(def, next_tier) else {
            continue;
        };
        if treasury < cost.saturating_add(RIVAL_UPGRADE_RESERVE_CENTS) {
            continue;
        }
        let mut rng = RngStream::keyed(
            save.seed,
            Tick::from_ticks(tick),
            RngDomain::Rival,
            &format!("upgrade:{}:{}", ai.id, business.id),
        );
        let jitter = i32::try_from(rng.below(RIVAL_UPGRADE_SCORE_JITTER_MAX)).unwrap_or(0);
        let score = RIVAL_UPGRADE_SCORE_BASE
            .saturating_add(upgrade_temperament_bonus(temperament))
            .saturating_add(jitter);
        if best.as_ref().is_none_or(|current| score > current.score) {
            let _ = cost;
            best = Some(UpgradeCandidate {
                rival_index,
                business_index,
                score,
            });
        }
    }
    best
}

fn apply_rival_upgrade(
    conn: &Connection,
    save: &mut WorldSave,
    pack: &ContentPack,
    candidate: UpgradeCandidate,
    tick: u64,
) -> Result<bool, AppError> {
    let Some(ai) = save.ai_organizations.get(candidate.rival_index).cloned() else {
        return Ok(false);
    };
    let Some(business) = save.businesses.get(candidate.business_index).cloned() else {
        return Ok(false);
    };
    let Some(def) = pack
        .businesses
        .iter()
        .find(|def| def.id == business.def_id)
        .cloned()
    else {
        return Ok(false);
    };
    if business.tier >= MAX_BUSINESS_TIER {
        return Ok(false);
    }
    let next_tier = business.tier + 1;
    let Some(cost) = business_upgrade_cost(&def, next_tier) else {
        return Ok(false);
    };
    let account = format!("org:{}", ai.id);
    let treasury = balance_or_zero(&save.ledger, &account);
    if treasury < cost.saturating_add(RIVAL_UPGRADE_RESERVE_CENTS) {
        return Ok(false);
    }
    let now_ms = tick.saturating_mul(TICK_MS);
    let actor = save.character.id.clone();
    let tx_id = format!("rival-upgrade-{tick}-{}-{next_tier}", business.id);
    let memo = format!(
        "Rival business upgrade: {} to Tier {next_tier}",
        business.name
    );
    ensure_sink(&mut save.ledger, conn)?;
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: &account,
            to: SINK_ACCOUNT,
            cents: cost,
            kind: "business_upgrade",
            memo: &memo,
            tick,
            created_utc_ms: now_ms,
            actor_id: &actor,
        },
    )?;
    save.businesses[candidate.business_index].tier = next_tier;
    let counts = role_counts_for(save, &business, &def);
    let opportunity = district_opportunity_with_adjacency(pack, save, &business.district_id);
    save.businesses[candidate.business_index].net_cents_per_day =
        business_net_with_roles(&def, next_tier, &counts, opportunity)?;
    sync_rival_holdings(save);
    push_activity(
        save,
        tick,
        "territory",
        "briefcase",
        "gold",
        "Rival business upgraded",
        &format!(
            "{} upgraded {} to Tier {} for {}.",
            ai.name,
            business.name,
            next_tier,
            format_cents(cost)
        ),
    );
    Ok(true)
}

// ---------------------------------------------------------------------------
// Daily rival decision
// ---------------------------------------------------------------------------

fn refresh_business_nets(save: &mut WorldSave, pack: &ContentPack) -> Result<(), AppError> {
    for index in 0..save.businesses.len() {
        let business = save.businesses[index].clone();
        let Some(def) = pack.businesses.iter().find(|def| def.id == business.def_id) else {
            continue;
        };
        let counts = role_counts_for(save, &business, def);
        let opportunity = district_opportunity_with_adjacency(pack, save, &business.district_id);
        save.businesses[index].net_cents_per_day =
            business_net_with_roles(def, business.tier, &counts, opportunity)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Daily raids
// ---------------------------------------------------------------------------

struct RaidPlan {
    district_index: usize,
    rival_id: String,
    rival_name: String,
    district_id: String,
    district_name: String,
    attack_score: i32,
    defense_score: i32,
    attack_roll: u32,
    defense_roll: u32,
    aggression: i32,
    rival_businesses: u32,
    rival_tiers: u32,
    crew_muscle: i32,
    player_businesses: u32,
    player_tiers: u32,
    guards: u32,
    outcome: RaidOutcome,
    score: i32,
}

fn plan_raid(
    pack: &ContentPack,
    save: &WorldSave,
    tick: u64,
    player_districts: usize,
) -> Option<RaidPlan> {
    let mut best: Option<RaidPlan> = None;
    for ai in &save.ai_organizations {
        let Some(state) = state_for(save, &ai.id) else {
            continue;
        };
        if state.stance != "hostile" {
            continue;
        }
        let pressed = state.pressed_until_tick.is_some_and(|until| until > tick);
        let temperament = temperament_for(pack, ai);
        let aggression = temperament.aggression();
        let (rival_businesses, rival_tiers) = rival_business_stats(save, &ai.id);
        for (district_index, district) in save.districts.iter().enumerate() {
            if district.controller_type != "org" {
                continue;
            }
            if player_districts <= 1 {
                continue;
            }
            let defense = player_defense(save, &district.district_id);
            let mut attack_rng = RngStream::keyed(
                save.seed,
                Tick::from_ticks(tick),
                RngDomain::Rival,
                &format!("raid-attack:{}:{}", ai.id, district.district_id),
            );
            let attack_roll = attack_rng.below(RIVAL_RAID_ATTACK_JITTER_MAX);
            let mut defense_rng = RngStream::keyed(
                save.seed,
                Tick::from_ticks(tick),
                RngDomain::Rival,
                &format!("raid-defense:{}:{}", ai.id, district.district_id),
            );
            let defense_roll = defense_rng.below(RIVAL_RAID_DEFENSE_JITTER_MAX);
            let attack_score = aggression
                .saturating_add(
                    i32::try_from(rival_businesses)
                        .unwrap_or(i32::MAX)
                        .saturating_mul(RIVAL_RAID_RIVAL_BIZ_WEIGHT),
                )
                .saturating_add(
                    i32::try_from(rival_tiers)
                        .unwrap_or(i32::MAX)
                        .saturating_mul(RIVAL_RAID_RIVAL_TIER_WEIGHT),
                )
                .saturating_add(i32::try_from(attack_roll).unwrap_or(0));
            let defense_score = defense
                .score
                .saturating_add(i32::try_from(defense_roll).unwrap_or(0));
            let outcome = raid_outcome(
                attack_score,
                defense_score,
                RIVAL_RAID_REPELLED_MARGIN,
                RIVAL_RAID_HELD_MARGIN,
            );
            let mut score = attack_score.saturating_sub(defense_score);
            if pressed {
                score = score.saturating_add(RIVAL_RAID_PRESSED_BONUS);
            }
            let plan = RaidPlan {
                district_index,
                rival_id: ai.id.clone(),
                rival_name: ai.name.clone(),
                district_id: district.district_id.clone(),
                district_name: district.name.clone(),
                attack_score,
                defense_score,
                attack_roll,
                defense_roll,
                aggression,
                rival_businesses,
                rival_tiers,
                crew_muscle: defense.crew_muscle,
                player_businesses: defense.businesses,
                player_tiers: defense.tiers,
                guards: defense.guards,
                outcome,
                score,
            };
            if best
                .as_ref()
                .is_none_or(|current| plan.score > current.score)
            {
                best = Some(plan);
            }
        }
    }
    best
}

fn raid_reason(plan: &RaidPlan, district_control_after: i32) -> String {
    let opening = match plan.outcome {
        RaidOutcome::Repelled => format!(
            "{} raided {} and was repelled.",
            plan.rival_name, plan.district_name
        ),
        RaidOutcome::Held => format!(
            "{} raided {} and the district held with damage: control fell to {}%.",
            plan.rival_name,
            plan.district_name,
            (district_control_after + 50) / 100
        ),
        RaidOutcome::Lost => format!(
            "{} raided {} and took the district.",
            plan.rival_name, plan.district_name
        ),
    };
    format!(
        "{opening} Attack {} (aggression {} + {} ({}) + {} ({}) + roll {}). Defence {} (crew muscle {} + {} ({}) + {} ({}) + {} ({}) + roll {}).",
        plan.attack_score,
        plan.aggression,
        count_label(plan.rival_businesses, "rival business", "rival businesses"),
        i32::try_from(plan.rival_businesses)
            .unwrap_or(i32::MAX)
            .saturating_mul(RIVAL_RAID_RIVAL_BIZ_WEIGHT),
        count_label(plan.rival_tiers, "upgrade tier", "upgrade tiers"),
        i32::try_from(plan.rival_tiers)
            .unwrap_or(i32::MAX)
            .saturating_mul(RIVAL_RAID_RIVAL_TIER_WEIGHT),
        plan.attack_roll,
        plan.defense_score,
        plan.crew_muscle,
        count_label(
            plan.player_businesses,
            "player business",
            "player businesses"
        ),
        i32::try_from(plan.player_businesses)
            .unwrap_or(i32::MAX)
            .saturating_mul(RIVAL_RAID_PLAYER_BIZ_WEIGHT),
        count_label(plan.player_tiers, "upgrade tier", "upgrade tiers"),
        i32::try_from(plan.player_tiers)
            .unwrap_or(i32::MAX)
            .saturating_mul(RIVAL_RAID_PLAYER_TIER_WEIGHT),
        count_label(plan.guards, "guard", "guards"),
        i32::try_from(plan.guards)
            .unwrap_or(i32::MAX)
            .saturating_mul(RIVAL_GUARD_DEFENSE_WEIGHT),
        plan.defense_roll,
    )
}

fn run_rival_raid(
    conn: &Connection,
    save: &mut WorldSave,
    pack: &ContentPack,
    tick: u64,
) -> Result<bool, AppError> {
    let day = day_of(Tick::from_ticks(tick));
    if save
        .last_rival_raid_tick
        .is_some_and(|last| day_of(Tick::from_ticks(last)) == day)
    {
        return Ok(false);
    }
    let player_districts = save
        .districts
        .iter()
        .filter(|district| district.controller_type == "org")
        .count();
    if player_districts <= 1 {
        return Ok(false);
    }
    let Some(plan) = plan_raid(pack, save, tick, player_districts) else {
        return Ok(false);
    };
    save.last_rival_raid_tick = Some(tick);
    let now_tick = tick;
    let mut history = RaidHistorySave {
        rival_id: plan.rival_id.clone(),
        rival_name: plan.rival_name.clone(),
        district_id: plan.district_id.clone(),
        district_name: plan.district_name.clone(),
        at_tick: tick,
        outcome: plan.outcome.id().to_owned(),
        attack_score: plan.attack_score,
        defense_score: plan.defense_score,
        crew_muscle: plan.crew_muscle,
        rival_businesses: plan.rival_businesses,
        rival_tiers: plan.rival_tiers,
        player_businesses: plan.player_businesses,
        player_tiers: plan.player_tiers,
        guards: plan.guards,
        reason: String::new(),
    };
    let district_before = save.districts[plan.district_index].clone();
    let control_after = match plan.outcome {
        RaidOutcome::Held => (district_before.control_bps - RIVAL_RAID_HELD_CONTROL_LOSS_BPS)
            .max(RIVAL_RAID_MIN_CONTROL_BPS),
        _ => district_before.control_bps,
    };
    history.reason = raid_reason(&plan, control_after);
    save.raid_history.push(history.clone());
    match plan.outcome {
        RaidOutcome::Repelled => {
            push_activity(
                save,
                tick,
                "territory",
                "shield",
                "green",
                "Rival raid repelled",
                &history.reason,
            );
        }
        RaidOutcome::Held => {
            save.districts[plan.district_index].control_bps = control_after;
            upsert_district(
                conn,
                &DistrictRow {
                    district_id: district_before.district_id.clone(),
                    city_id: district_before.city_id.clone(),
                    owner_org_id: district_before.controller_org_id.clone(),
                    controller_type: "org".to_owned(),
                    control_bps: i64::from(control_after),
                    unrest_bps: 0,
                    security_bps: i64::from(
                        pack.districts
                            .iter()
                            .find(|def| def.id == district_before.district_id)
                            .map(|def| def.security_bps)
                            .unwrap_or(0),
                    ),
                    tax_bps: 0,
                    last_updated_tick: i64::try_from(tick).unwrap_or(i64::MAX),
                },
            )?;
            push_activity(
                save,
                tick,
                "territory",
                "shield",
                "crimson",
                "Rival raid held",
                &history.reason,
            );
            push_notification(
                save,
                conn,
                tick,
                &format!("raid-held-{tick}-{}", plan.district_id),
                "territory",
                &format!("Raid held: {}", plan.district_name),
            )?;
        }
        RaidOutcome::Lost => {
            let from_controller = district_before.controller_name.clone();
            save.guard_posts.remove(&plan.district_id);
            let target = &mut save.districts[plan.district_index];
            target.controller_type = "ai".to_owned();
            target.controller_org_id = Some(plan.rival_id.clone());
            target.controller_name = plan.rival_name.clone();
            target.control_bps = CONTROL_FULL_BPS;
            if let Some(state) = save
                .rival_states
                .iter_mut()
                .find(|state| state.rival_id == plan.rival_id)
                && !state.owned_district_ids.contains(&plan.district_id)
            {
                state.owned_district_ids.push(plan.district_id.clone());
            }
            sync_rival_holdings(save);
            refresh_business_nets(save, pack)?;
            save.district_history.push(DistrictHistorySave {
                district_id: plan.district_id.clone(),
                at_tick: now_tick,
                from_controller_name: from_controller,
                to_controller_name: plan.rival_name.clone(),
                cost_cents: 0,
            });
            upsert_district(
                conn,
                &DistrictRow {
                    district_id: plan.district_id.clone(),
                    city_id: district_before.city_id.clone(),
                    owner_org_id: Some(plan.rival_id.clone()),
                    controller_type: "ai".to_owned(),
                    control_bps: i64::from(CONTROL_FULL_BPS),
                    unrest_bps: 0,
                    security_bps: i64::from(
                        pack.districts
                            .iter()
                            .find(|def| def.id == plan.district_id)
                            .map(|def| def.security_bps)
                            .unwrap_or(0),
                    ),
                    tax_bps: 0,
                    last_updated_tick: i64::try_from(tick).unwrap_or(i64::MAX),
                },
            )?;
            push_activity(
                save,
                tick,
                "territory",
                "swords",
                "crimson",
                "Rival raid took district",
                &history.reason,
            );
            push_notification(
                save,
                conn,
                tick,
                &format!("rival-raid-{tick}-{}", plan.district_id),
                "territory",
                &format!("Rival raid: {}", plan.district_name),
            )?;
        }
    }
    Ok(true)
}

#[derive(Debug, Clone, Copy)]
struct Candidate {
    rival_index: usize,
    district_index: usize,
    score: i32,
    pressed: bool,
}

fn best_candidate(
    pack: &ContentPack,
    save: &WorldSave,
    rival_index: usize,
    tick: u64,
    player_districts: usize,
) -> Option<Candidate> {
    let ai = save.ai_organizations.get(rival_index)?;
    let state = state_for(save, &ai.id);
    let pressed = state
        .and_then(|state| state.pressed_until_tick)
        .is_some_and(|until| until > tick);
    let temperament = temperament_for(pack, ai);
    let preferred = preferred_type_for(pack, ai, state);
    let treasury = treasury_for(save, ai);
    let own_ids = owned_district_ids(save, &ai.id);
    let mut best: Option<Candidate> = None;
    for (district_index, district) in save.districts.iter().enumerate() {
        let Some(def) = pack
            .districts
            .iter()
            .find(|def| def.id == district.district_id)
        else {
            continue;
        };
        let own_here = district.controller_type == "ai"
            && district.controller_org_id.as_deref() == Some(ai.id.as_str());
        if own_here {
            continue;
        }
        let player_owned = district.controller_type == "org";
        // No rival may take the player's last district.
        if player_owned && player_districts <= 1 {
            continue;
        }
        if treasury < def.claim_cost_cents {
            continue;
        }
        let preferred_hit = preferred == Some(def.district_type);
        let border_count = def
            .adjacent
            .iter()
            .filter(|adjacent| own_ids.iter().any(|id| id == *adjacent))
            .count();
        let borders_own = border_count > 0;
        let mut score = 0;
        if preferred_hit {
            score += CLAIM_SCORE_PREFERRED_TYPE;
        }
        if borders_own {
            score += CLAIM_SCORE_BORDERS_OWN;
            let extra = i32::try_from(border_count.saturating_sub(1))
                .unwrap_or(0)
                .clamp(0, CLAIM_SCORE_MAX_EXTRA_BORDERS);
            score += extra * CLAIM_SCORE_PER_EXTRA_BORDER;
        }
        if player_owned {
            score += if pressed {
                CLAIM_SCORE_PRESSED_PLAYER_TARGET
            } else {
                CLAIM_SCORE_PLAYER_TARGET
            };
        }
        score += temperament.score_bonus(preferred_hit, borders_own, player_owned);
        let mut rng = RngStream::keyed(
            save.seed,
            Tick::from_ticks(tick),
            RngDomain::Rival,
            &format!("{}:{}", ai.id, district.district_id),
        );
        score += i32::try_from(rng.below(10)).unwrap_or(0);
        if best.as_ref().is_none_or(|current| score > current.score) {
            best = Some(Candidate {
                rival_index,
                district_index,
                score,
                pressed,
            });
        }
    }
    best
}

fn apply_rival_claim(
    conn: &Connection,
    save: &mut WorldSave,
    pack: &ContentPack,
    candidate: Candidate,
    tick: u64,
) -> Result<bool, AppError> {
    let Some(ai) = save.ai_organizations.get(candidate.rival_index).cloned() else {
        return Ok(false);
    };
    let Some(district) = save.districts.get(candidate.district_index).cloned() else {
        return Ok(false);
    };
    let Some(def) = pack
        .districts
        .iter()
        .find(|def| def.id == district.district_id)
    else {
        return Ok(false);
    };
    let account = format!("org:{}", ai.id);
    let treasury = balance_or_zero(&save.ledger, &account);
    if treasury < def.claim_cost_cents {
        return Ok(false);
    }
    let tx_id = format!("rival-claim-{tick}-{}", def.id);
    let memo = format!("District claim: {}", def.name);
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: &account,
            to: CITY_ACCOUNT,
            cents: def.claim_cost_cents,
            kind: "district_claim",
            memo: &memo,
            tick,
            created_utc_ms: tick.saturating_mul(TICK_MS),
            actor_id: &save.character.id,
        },
    )?;
    let from_controller = district.controller_name.clone();
    let previous_rival = if district.controller_type == "ai" {
        district.controller_org_id.clone()
    } else {
        None
    };
    let target = &mut save.districts[candidate.district_index];
    target.controller_type = "ai".to_owned();
    target.controller_org_id = Some(ai.id.clone());
    target.controller_name = ai.name.clone();
    target.control_bps = CONTROL_FULL_BPS;
    save.last_rival_claim_tick = Some(tick);

    // Taking a district from another rival changes both holdings lists.
    if let Some(previous) = previous_rival.as_deref()
        && previous != ai.id
        && let Some(state) = save
            .rival_states
            .iter_mut()
            .find(|state| state.rival_id == previous)
    {
        state.owned_district_ids.retain(|id| id != &def.id);
    }
    if let Some(state) = save
        .rival_states
        .iter_mut()
        .find(|state| state.rival_id == ai.id)
        && !state.owned_district_ids.contains(&def.id)
    {
        state.owned_district_ids.push(def.id.clone());
    }
    sync_rival_holdings(save);
    refresh_business_nets(save, pack)?;
    save.district_history.push(DistrictHistorySave {
        district_id: def.id.clone(),
        at_tick: tick,
        from_controller_name: from_controller.clone(),
        to_controller_name: ai.name.clone(),
        cost_cents: def.claim_cost_cents,
    });
    upsert_district(
        conn,
        &DistrictRow {
            district_id: def.id.clone(),
            city_id: CITY_ID_FOR_SAVE.to_owned(),
            owner_org_id: Some(ai.id.clone()),
            controller_type: "ai".to_owned(),
            control_bps: i64::from(CONTROL_FULL_BPS),
            unrest_bps: 0,
            security_bps: i64::from(def.security_bps),
            tax_bps: 0,
            last_updated_tick: i64::try_from(tick).unwrap_or(i64::MAX),
        },
    )?;
    let cost_display = format_cents(def.claim_cost_cents);
    let detail = if from_controller == "Unclaimed" {
        format!(
            "{} claimed {} for {}. Control share is 100%.",
            ai.name, def.name, cost_display
        )
    } else {
        format!(
            "{} took {} from {} for {}. Control share is 100%.",
            ai.name, def.name, from_controller, cost_display
        )
    };
    push_activity(
        save,
        tick,
        "territory",
        "map-pin",
        "crimson",
        "Rival district claimed",
        &detail,
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("rival-claim-{tick}-{}", def.id),
        "territory",
        &format!("Rival claim: {}", def.name),
    )?;
    Ok(true)
}

const CITY_ID_FOR_SAVE: &str = "vesper_bay";

/// Run the rival decisions for one day boundary. Each due rival chooses
/// between claiming a district and upgrading a business. At most one rival
/// claims per day, no rival may take the player's last district, and hostile
/// rivals may then make at most one raid attempt across all rivals. All of it
/// is deterministic from the world seed and tick.
pub(crate) fn run_rival_day(
    conn: &Connection,
    save: &mut WorldSave,
    tick: u64,
) -> Result<bool, AppError> {
    let pack = seed_pack();
    refresh_stances(save);
    let day = day_of(Tick::from_ticks(tick));
    let claim_already = save
        .last_rival_claim_tick
        .is_some_and(|last| day_of(Tick::from_ticks(last)) == day);
    let player_districts = save
        .districts
        .iter()
        .filter(|district| district.controller_type == "org")
        .count();
    let mut claim_candidates: Vec<Candidate> = Vec::new();
    let mut upgrades: Vec<UpgradeCandidate> = Vec::new();
    for rival_index in 0..save.ai_organizations.len() {
        let ai = save.ai_organizations[rival_index].clone();
        let state = state_for(save, &ai.id);
        let pressed = state
            .and_then(|state| state.pressed_until_tick)
            .is_some_and(|until| until > tick);
        let temperament = temperament_for(&pack, &ai);
        let cadence = claim_cadence_days(temperament, pressed);
        if !pressed && !day.is_multiple_of(cadence) {
            continue;
        }
        let treasury = treasury_for(save, &ai);
        let claim = if claim_already {
            None
        } else {
            best_candidate(&pack, save, rival_index, tick, player_districts)
        };
        let upgrade = best_upgrade_candidate(&pack, save, rival_index, tick, treasury);
        let choose_upgrade = match (&claim, &upgrade) {
            (None, Some(_)) => true,
            (Some(_), None) => false,
            (Some(claim), Some(upgrade)) => !pressed && upgrade.score > claim.score,
            (None, None) => continue,
        };
        if choose_upgrade {
            if let Some(upgrade) = upgrade {
                upgrades.push(upgrade);
            }
        } else if let Some(claim) = claim {
            claim_candidates.push(claim);
        }
    }
    for upgrade in upgrades {
        apply_rival_upgrade(conn, save, &pack, upgrade, tick)?;
    }
    let mut claimed = false;
    if !claim_candidates.is_empty() {
        let pressed: Vec<&Candidate> = claim_candidates.iter().filter(|c| c.pressed).collect();
        let pool: Vec<&Candidate> = if pressed.is_empty() {
            claim_candidates.iter().collect()
        } else {
            pressed
        };
        let mut rng = RngStream::keyed(
            save.seed,
            Tick::from_ticks(tick),
            RngDomain::Rival,
            "day-rival",
        );
        let pick = rng.below(u32::try_from(pool.len()).unwrap_or(1)) as usize;
        if let Some(chosen) = pool.get(pick) {
            claimed = apply_rival_claim(conn, save, &pack, **chosen, tick)?;
        }
    }
    run_rival_raid(conn, save, &pack, tick)?;
    Ok(claimed)
}

// ---------------------------------------------------------------------------
// Player response: station guards
// ---------------------------------------------------------------------------

/// Station one guard in a player-controlled district. The daily wage is paid
/// from the wallet at each day boundary; the guard raises raid defence.
pub fn guard_district(
    data_dir: &Path,
    request: &GuardDistrictRequest,
) -> Result<GuardDistrictResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let district_id = request.district_id.trim().to_owned();
    let notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        guard_inner(conn, &mut loaded_ref.save, &district_id)?
    };
    let mut notice = notice;
    notice.state_hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    let dashboard = build_dashboard(&loaded);
    Ok(GuardDistrictResult {
        notice,
        dashboard: Box::new(dashboard),
    })
}

fn guard_inner(
    conn: &Connection,
    save: &mut WorldSave,
    district_id: &str,
) -> Result<GuardDistrictNotice, AppError> {
    let _ = conn;
    let Some(index) = save
        .districts
        .iter()
        .position(|district| district.district_id == district_id)
    else {
        return Err(WorldError::Plain(format!("Unknown district: {district_id}.")).into());
    };
    let district_name = save.districts[index].name.clone();
    if save.districts[index].controller_type != "org" {
        return Err(WorldError::Plain(
            "You can only station guards in a district your crew controls.".to_owned(),
        )
        .into());
    }
    let current = save.guard_posts.get(district_id).copied().unwrap_or(0);
    if current >= GUARD_MAX_PER_DISTRICT {
        return Err(WorldError::Plain(format!(
            "{district_name} already has the maximum of {GUARD_MAX_PER_DISTRICT} guard posts."
        ))
        .into());
    }
    let guards = current + 1;
    save.guard_posts.insert(district_id.to_owned(), guards);
    let defense = player_defense(save, district_id);
    let tick = save.tick;
    let wage_display = format!("{}/day", format_cents(GUARD_WAGE_CENTS_PER_DAY));
    push_activity(
        save,
        tick,
        "territory",
        "shield",
        "gold",
        "Guard stationed",
        &format!(
            "Stationed a guard in {district_name}. Guard posts: {guards} of {GUARD_MAX_PER_DISTRICT}. Raid defence is now {}.",
            defense.score
        ),
    );
    let message = format!(
        "Stationed a guard in {district_name}. Guard posts: {guards} of {GUARD_MAX_PER_DISTRICT}. Each guard costs {wage_display}, paid from your wallet at each day boundary. Raid defence is now {}.",
        defense.score
    );
    Ok(GuardDistrictNotice {
        action: "guard".to_owned(),
        district_id: district_id.to_owned(),
        district_name,
        title: "Guard stationed".to_owned(),
        message,
        guards,
        max_guards: GUARD_MAX_PER_DISTRICT,
        defense_score: defense.score,
        guard_wage_cents: GUARD_WAGE_CENTS_PER_DAY,
        guard_wage_display: wage_display,
        state_hash: String::new(),
    })
}

// ---------------------------------------------------------------------------
// Player response: press a rival
// ---------------------------------------------------------------------------

/// Press one rival: raises their hostility and claim priority for a few days.
/// Does not take a district by itself.
pub fn press_rival(
    data_dir: &Path,
    request: &PressRivalRequest,
) -> Result<PressRivalResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let rival_id = request.rival_id.trim().to_owned();
    let notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        press_inner(conn, &mut loaded_ref.save, &rival_id)?
    };
    let mut notice = notice;
    notice.state_hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    let dashboard = build_dashboard(&loaded);
    Ok(PressRivalResult {
        notice,
        dashboard: Box::new(dashboard),
    })
}

fn press_inner(
    conn: &Connection,
    save: &mut WorldSave,
    rival_id: &str,
) -> Result<PressRivalNotice, AppError> {
    let ai = save
        .ai_organizations
        .iter()
        .find(|ai| ai.id == rival_id)
        .cloned()
        .ok_or_else(|| WorldError::Plain(format!("Unknown rival: {rival_id}.")))?;
    let pressed_until = {
        let Some(state) = save
            .rival_states
            .iter()
            .find(|state| state.rival_id == rival_id)
        else {
            return Err(WorldError::Plain(format!("Unknown rival: {rival_id}.")).into());
        };
        if state
            .pressed_until_tick
            .is_some_and(|until| until > save.tick)
        {
            let left = days_until(state.pressed_until_tick.unwrap_or(0), save.tick);
            return Err(WorldError::Plain(format!(
                "You are already pressing {}. Pressure ends in {} {}.",
                ai.name,
                left,
                plural_days(left)
            ))
            .into());
        }
        save.tick
            .saturating_add(RIVAL_PRESS_DAYS.saturating_mul(TICKS_PER_DAY))
    };
    if let Some(state) = save
        .rival_states
        .iter_mut()
        .find(|state| state.rival_id == rival_id)
    {
        state.pressed_until_tick = Some(pressed_until);
        state.stance = RivalStance::Hostile.id().to_owned();
    }
    let tick = save.tick;
    let message = format!(
        "{} is pressed. They are hostile and will claim every day for {} days, targeting your districts first. Hostile rivals may raid one of your districts each day, at most one raid in total per day. Your last district is still safe.",
        ai.name, RIVAL_PRESS_DAYS
    );
    push_activity(
        save,
        tick,
        "territory",
        "swords",
        "crimson",
        "Rival pressed",
        &format!(
            "You pressed {}. They claim every day for {} days and target your districts first. Hostile rivals may raid one of your districts each day.",
            ai.name, RIVAL_PRESS_DAYS
        ),
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("press-{tick}-{rival_id}"),
        "territory",
        &format!("Rival pressed: {}", ai.name),
    )?;
    Ok(PressRivalNotice {
        action: "press".to_owned(),
        rival_id: rival_id.to_owned(),
        rival_name: ai.name,
        title: "Rival pressed".to_owned(),
        message,
        pressed_until_tick: pressed_until,
        pressed_days: u32::try_from(RIVAL_PRESS_DAYS).unwrap_or(3),
        state_hash: String::new(),
    })
}
