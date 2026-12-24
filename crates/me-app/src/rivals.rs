//! Rival organizations: read model, daily claim decision and the press action.
//!
//! The roster, crest colours, temperaments, starting cash and preferred
//! district types come from `me-content`. This module applies the pure rules
//! from `me-core::rivals` at day boundaries and records every rival claim in
//! the ledger, district history, tick log and notification list.

use std::collections::BTreeMap;
use std::path::Path;

use me_content::catalogue::{
    CITY_CONTROL_WIN_BPS, GUARD_MAX_PER_DISTRICT, GUARD_OFFICER_NAMES, GUARD_TIER_DEFENSE_BONUS,
    GUARD_TIER_HIRE_COST_CENTS, GUARD_TIER_LABELS, GUARD_TIER_MAX, GUARD_TIER_WAGE_CENTS_PER_DAY,
    GUARD_WAGE_CENTS_PER_DAY, RIVAL_CREW_HELPER_WEIGHT, RIVAL_CREW_INTIMIDATION_WEIGHT,
    RIVAL_CREW_MEMBER_WEIGHT, RIVAL_CREW_MUSCLE_BASE, RIVAL_CREW_STRENGTH_DIVISOR,
    RIVAL_GUARD_DEFENSE_WEIGHT, RIVAL_RAID_ATTACK_JITTER_MAX, RIVAL_RAID_DEFENSE_JITTER_MAX,
    RIVAL_RAID_HELD_CONTROL_LOSS_BPS, RIVAL_RAID_HELD_MARGIN, RIVAL_RAID_MIN_CONTROL_BPS,
    RIVAL_RAID_PLAYER_BIZ_WEIGHT, RIVAL_RAID_PLAYER_TIER_WEIGHT, RIVAL_RAID_PRESSED_BONUS,
    RIVAL_RAID_REPELLED_MARGIN, RIVAL_RAID_RIVAL_BIZ_WEIGHT, RIVAL_RAID_RIVAL_TIER_WEIGHT,
    RIVAL_UPGRADE_AGGRESSIVE_BONUS, RIVAL_UPGRADE_CAUTIOUS_BONUS, RIVAL_UPGRADE_COMMERCIAL_BONUS,
    RIVAL_UPGRADE_RESERVE_CENTS, RIVAL_UPGRADE_SCORE_BASE, RIVAL_UPGRADE_SCORE_JITTER_MAX,
    RIVAL_UPGRADE_TERRITORIAL_BONUS, WAR_ATTACK_COST_CENTS, WAR_ATTACK_JITTER_MAX,
    WAR_DECLARATION_COST_CENTS, WAR_DEFENSE_JITTER_MAX, WAR_MIN_CONTROL_BPS,
    WAR_PLAYER_ATTACK_BASE, WAR_REPELLED_MARGIN, WAR_RIVAL_BIZ_DEF_WEIGHT, WAR_RIVAL_DEFENSE_BASE,
    WAR_RIVAL_DISTRICT_DEF_WEIGHT, WAR_RIVAL_TIER_DEF_WEIGHT, WAR_SOFTENED_CONTROL_LOSS_BPS,
    WAR_SOFTENED_INCOME_PENALTY_BPS, WAR_SOFTENED_MARGIN, WAR_SOFTENED_PENALTY_DAYS,
    WAR_TRIBUTE_CENTS, WAR_TRIBUTE_COOLDOWN_DAYS, WAR_TRUCE_COOLDOWN_DAYS, WAR_TRUCE_DAYS,
    WAR_TRUCE_GIFT_CENTS,
};
use me_content::kinds::{AiOrgTemplateDef, ContentPack, DistrictType};
use me_content::seed_pack;
use me_core::business::MAX_BUSINESS_TIER;
use me_core::rivals::{
    CLAIM_SCORE_BORDERS_OWN, CLAIM_SCORE_MAX_EXTRA_BORDERS, CLAIM_SCORE_PER_EXTRA_BORDER,
    CLAIM_SCORE_PLAYER_TARGET, CLAIM_SCORE_PREFERRED_TYPE, CLAIM_SCORE_PRESSED_PLAYER_TARGET,
    RIVAL_PRESS_DAYS, RIVAL_STANCE_WINDOW_TICKS, RaidOutcome, RivalStance, RivalTemperament,
    WarOutcome, claim_cadence_days, days_until, raid_outcome, recent_claim_count, stance_with_war,
    war_outcome,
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
    GuardOfficerSave, GuardOfficerView, GuardOptionView, RaidHistorySave, RivalStateSave,
    RivalView, RivalWarSave, WarRecordSave, WarRecordView, WorldError, WorldSave, build_dashboard,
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
    pub guard_id: String,
    pub guard_name: String,
    pub tier: u8,
    pub tier_label: String,
    pub hire_cost_cents: i64,
    pub hire_cost_display: String,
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
// Phase 12 DTOs: named guards, war, attacks and peace offers
// ---------------------------------------------------------------------------

/// Request body for `hire_guard`. Tier defaults to 1 (Rookie).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HireGuardRequest {
    pub district_id: String,
    #[serde(default)]
    pub tier: Option<u8>,
}

/// Request body for `dismiss_guard`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DismissGuardRequest {
    pub guard_id: String,
}

/// Result notice of a guard dismissal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DismissGuardNotice {
    pub action: String,
    pub guard_id: String,
    pub guard_name: String,
    pub district_id: String,
    pub district_name: String,
    pub title: String,
    pub message: String,
    pub guards: u32,
    pub max_guards: u32,
    pub defense_score: i32,
    pub state_hash: String,
}

/// Dismiss result: the notice and the fresh dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DismissGuardResult {
    pub notice: DismissGuardNotice,
    pub dashboard: Box<DashboardView>,
}

/// Request body for `declare_war`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeclareWarRequest {
    pub rival_id: String,
}

/// Result notice of a war declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeclareWarNotice {
    pub action: String,
    pub rival_id: String,
    pub rival_name: String,
    pub title: String,
    pub message: String,
    pub cost_cents: i64,
    pub cost_display: String,
    pub state_hash: String,
}

/// War declaration result: the notice and the fresh dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeclareWarResult {
    pub notice: DeclareWarNotice,
    pub dashboard: Box<DashboardView>,
}

/// Request body for `attack_district`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttackDistrictRequest {
    pub district_id: String,
}

/// Result notice of a player attack on a rival-held district.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttackDistrictNotice {
    /// Always `attack`.
    pub action: String,
    pub district_id: String,
    pub district_name: String,
    pub rival_id: String,
    pub rival_name: String,
    /// `repelled`, `softened` or `taken`.
    pub outcome: String,
    pub outcome_label: String,
    pub title: String,
    pub message: String,
    pub reason: String,
    pub attack_score: i32,
    pub defense_score: i32,
    pub cost_cents: i64,
    pub cost_display: String,
    pub state_hash: String,
}

/// Attack result: the notice and the fresh dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttackDistrictResult {
    pub notice: AttackDistrictNotice,
    pub dashboard: Box<DashboardView>,
}

/// Request body for `offer_truce`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferTruceRequest {
    pub rival_id: String,
}

/// Result notice of a truce offer, accepted or refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferTruceNotice {
    /// Always `truce`.
    pub action: String,
    pub rival_id: String,
    pub rival_name: String,
    pub accepted: bool,
    pub title: String,
    pub message: String,
    pub reason: String,
    pub gift_cents: i64,
    pub gift_display: String,
    pub truce_days_left: u32,
    pub truce_until_tick: Option<u64>,
    pub cooldown_days_left: u32,
    pub state_hash: String,
}

/// Truce result: the notice and the fresh dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfferTruceResult {
    pub notice: OfferTruceNotice,
    pub dashboard: Box<DashboardView>,
}

/// Request body for `demand_tribute`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemandTributeRequest {
    pub rival_id: String,
}

/// Result notice of a tribute demand, accepted or refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemandTributeNotice {
    /// Always `tribute`.
    pub action: String,
    pub rival_id: String,
    pub rival_name: String,
    pub accepted: bool,
    pub title: String,
    pub message: String,
    pub reason: String,
    pub amount_cents: i64,
    pub amount_display: String,
    pub cooldown_days_left: u32,
    pub state_hash: String,
}

/// Tribute result: the notice and the fresh dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemandTributeResult {
    pub notice: DemandTributeNotice,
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
    let war_flags: Vec<(String, bool, bool)> = save
        .rival_states
        .iter()
        .map(|state| {
            let at_war = save
                .war_states
                .iter()
                .find(|war| war.rival_id == state.rival_id)
                .is_some_and(|war| war.war_declared);
            let broken = !save.districts.iter().any(|district| {
                district.controller_type == "ai"
                    && district.controller_org_id.as_deref() == Some(state.rival_id.as_str())
            });
            (state.rival_id.clone(), at_war, broken)
        })
        .collect();
    for state in &mut save.rival_states {
        state
            .player_claim_ticks
            .retain(|at| *at >= start && *at <= tick);
        let pressed = state.pressed_until_tick.is_some_and(|until| until > tick);
        let recent = recent_claim_count(&state.player_claim_ticks, tick);
        let (_, at_war, broken) = war_flags
            .iter()
            .find(|(id, _, _)| *id == state.rival_id)
            .cloned()
            .unwrap_or((state.rival_id.clone(), false, false));
        state.stance = stance_with_war(recent, pressed, at_war, broken)
            .id()
            .to_owned();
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

// ---------------------------------------------------------------------------
// Guard officers and war-state migration
// ---------------------------------------------------------------------------

/// Training tiers offered for hire in every player district.
pub(crate) fn guard_option_views() -> Vec<GuardOptionView> {
    (1..=GUARD_TIER_MAX)
        .map(|tier| {
            let index = usize::from(tier.saturating_sub(1));
            GuardOptionView {
                tier,
                tier_label: GUARD_TIER_LABELS
                    .get(index)
                    .copied()
                    .unwrap_or("Guard")
                    .to_owned(),
                defense_bonus: GUARD_TIER_DEFENSE_BONUS.get(index).copied().unwrap_or(0),
                wage_cents: GUARD_TIER_WAGE_CENTS_PER_DAY
                    .get(index)
                    .copied()
                    .unwrap_or(GUARD_WAGE_CENTS_PER_DAY),
                wage_display: format!(
                    "{}/day",
                    format_cents(
                        GUARD_TIER_WAGE_CENTS_PER_DAY
                            .get(index)
                            .copied()
                            .unwrap_or(GUARD_WAGE_CENTS_PER_DAY)
                    )
                ),
                hire_cost_cents: GUARD_TIER_HIRE_COST_CENTS.get(index).copied().unwrap_or(0),
                hire_cost_display: format_cents(
                    GUARD_TIER_HIRE_COST_CENTS.get(index).copied().unwrap_or(0),
                ),
            }
        })
        .collect()
}

fn guard_tier_index(tier: u8) -> Option<usize> {
    if (1..=GUARD_TIER_MAX).contains(&tier) {
        Some(usize::from(tier - 1))
    } else {
        None
    }
}

fn guard_tier_label(tier: u8) -> &'static str {
    guard_tier_index(tier)
        .and_then(|index| GUARD_TIER_LABELS.get(index).copied())
        .unwrap_or("Guard")
}

fn guard_tier_bonus(tier: u8) -> i32 {
    guard_tier_index(tier)
        .and_then(|index| GUARD_TIER_DEFENSE_BONUS.get(index).copied())
        .unwrap_or(RIVAL_GUARD_DEFENSE_WEIGHT)
}

fn guard_tier_wage(tier: u8) -> i64 {
    guard_tier_index(tier)
        .and_then(|index| GUARD_TIER_WAGE_CENTS_PER_DAY.get(index).copied())
        .unwrap_or(GUARD_WAGE_CENTS_PER_DAY)
}

fn guard_tier_hire_cost(tier: u8) -> i64 {
    guard_tier_index(tier)
        .and_then(|index| GUARD_TIER_HIRE_COST_CENTS.get(index).copied())
        .unwrap_or(0)
}

fn guard_officer_name(counter: u64) -> String {
    let index =
        usize::try_from(counter.saturating_sub(1) % GUARD_OFFICER_NAMES.len() as u64).unwrap_or(0);
    let base = GUARD_OFFICER_NAMES.get(index).copied().unwrap_or("Guard");
    let cycle = counter.saturating_sub(1) / GUARD_OFFICER_NAMES.len() as u64;
    if cycle == 0 {
        base.to_owned()
    } else {
        format!("{base} {}", cycle + 1)
    }
}

fn guard_roster<'a>(save: &'a WorldSave, district_id: &str) -> Vec<&'a GuardOfficerSave> {
    save.guard_officers
        .iter()
        .filter(|officer| officer.district_id == district_id)
        .collect()
}

/// Named guard officers in one district, formatted for District detail.
pub(crate) fn guard_roster_views(save: &WorldSave, district_id: &str) -> Vec<GuardOfficerView> {
    guard_roster(save, district_id)
        .into_iter()
        .map(|officer| {
            let wage = guard_tier_wage(officer.tier);
            GuardOfficerView {
                id: officer.id.clone(),
                name: officer.name.clone(),
                tier: officer.tier,
                tier_label: guard_tier_label(officer.tier).to_owned(),
                defense_bonus: guard_tier_bonus(officer.tier),
                wage_cents: wage,
                wage_display: format!("{}/day", format_cents(wage)),
                hired_at_tick: officer.hired_at_tick,
                hired_time_label: format_ago(save.tick, officer.hired_at_tick),
            }
        })
        .collect()
}

/// Keep the old count map in step with the named guard roster.
pub(crate) fn sync_guard_posts(save: &mut WorldSave) {
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    for officer in &save.guard_officers {
        let entry = counts.entry(officer.district_id.clone()).or_insert(0);
        *entry = entry.saturating_add(1);
    }
    save.guard_posts = counts;
}

fn war_state_for<'a>(save: &'a WorldSave, rival_id: &str) -> Option<&'a RivalWarSave> {
    save.war_states.iter().find(|war| war.rival_id == rival_id)
}

fn war_state_mut<'a>(save: &'a mut WorldSave, rival_id: &str) -> Option<&'a mut RivalWarSave> {
    save.war_states
        .iter_mut()
        .find(|war| war.rival_id == rival_id)
}

/// Fill war state for existing saves and turn Phase 11 guard counts into named
/// tier-1 officers. Runs after `upgrade_rivals` and before payroll/net upgrades.
pub(crate) fn upgrade_wars(save: &mut WorldSave) {
    let known: Vec<String> = save
        .war_states
        .iter()
        .map(|war| war.rival_id.clone())
        .collect();
    for ai in &save.ai_organizations {
        if !known.contains(&ai.id) {
            save.war_states.push(RivalWarSave {
                rival_id: ai.id.clone(),
                war_declared: false,
                declared_at_tick: None,
                truce_until_tick: None,
                truce_cooldown_until_tick: None,
                tribute_cooldown_until_tick: None,
                income_penalty_until_tick: None,
            });
        }
    }
    save.war_states
        .retain(|war| save.ai_organizations.iter().any(|ai| ai.id == war.rival_id));
    save.war_states.sort_by_key(|war| {
        save.ai_organizations
            .iter()
            .position(|ai| ai.id == war.rival_id)
            .unwrap_or(usize::MAX)
    });
    if save.guard_officers.is_empty() && !save.guard_posts.is_empty() {
        let legacy = save.guard_posts.clone();
        for (district_id, count) in legacy {
            for _ in 0..count.min(GUARD_MAX_PER_DISTRICT) {
                save.guard_counter = save.guard_counter.saturating_add(1);
                let counter = save.guard_counter;
                save.guard_officers.push(GuardOfficerSave {
                    id: format!("guard-{counter}"),
                    district_id: district_id.clone(),
                    name: guard_officer_name(counter),
                    tier: 1,
                    hired_at_tick: save.tick,
                });
            }
        }
    }
    let valid_districts: Vec<String> = save
        .districts
        .iter()
        .filter(|district| district.controller_type == "org")
        .map(|district| district.district_id.clone())
        .collect();
    save.guard_officers
        .retain(|officer| valid_districts.contains(&officer.district_id));
    sync_guard_posts(save);
}

const HOME_DISTRICT_FOR_SAVE: &str = "lantern_quarter";

// ---------------------------------------------------------------------------
// Raid maths and exposure
// ---------------------------------------------------------------------------

/// Defence inputs for one player-controlled district, before raid rolls.
#[allow(dead_code)]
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
    let roster = guard_roster(save, district_id);
    let guards = u32::try_from(roster.len())
        .unwrap_or(u32::MAX)
        .min(GUARD_MAX_PER_DISTRICT);
    let business_score = i32::try_from(businesses)
        .unwrap_or(i32::MAX)
        .saturating_mul(RIVAL_RAID_PLAYER_BIZ_WEIGHT);
    let tier_score = i32::try_from(tiers)
        .unwrap_or(i32::MAX)
        .saturating_mul(RIVAL_RAID_PLAYER_TIER_WEIGHT);
    let guard_score = roster.iter().fold(0i32, |total, officer| {
        total.saturating_add(guard_tier_bonus(officer.tier))
    });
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

/// Player attack inputs for one attack on a rival-held district.
#[allow(dead_code)]
pub(crate) struct PlayerAttack {
    pub crew_muscle: i32,
    pub guards: u32,
    pub guard_bonus: i32,
    pub businesses: u32,
    pub tiers: u32,
    pub score: i32,
    pub breakdown: String,
}

fn home_district_id(save: &WorldSave) -> String {
    save.organization
        .as_ref()
        .map(|org| org.home_district_id.clone())
        .unwrap_or_else(|| save.character.district_id.clone())
}

/// Player attack before the seeded roll: crew, home guards and business
/// protection. Attack on a rival district uses the same home base as defence.
pub(crate) fn player_attack_base(save: &WorldSave) -> PlayerAttack {
    let home = home_district_id(save);
    let crew_muscle = crew_muscle(save, &home);
    let roster = guard_roster(save, &home);
    let guards = u32::try_from(roster.len())
        .unwrap_or(u32::MAX)
        .min(GUARD_MAX_PER_DISTRICT);
    let guard_bonus = roster.iter().fold(0i32, |total, officer| {
        total.saturating_add(guard_tier_bonus(officer.tier))
    });
    let (businesses, tiers) = player_business_stats(save, &home);
    let business_score = i32::try_from(businesses)
        .unwrap_or(i32::MAX)
        .saturating_mul(RIVAL_RAID_PLAYER_BIZ_WEIGHT);
    let tier_score = i32::try_from(tiers)
        .unwrap_or(i32::MAX)
        .saturating_mul(RIVAL_RAID_PLAYER_TIER_WEIGHT);
    let score = WAR_PLAYER_ATTACK_BASE
        .saturating_add(crew_muscle)
        .saturating_add(guard_bonus)
        .saturating_add(business_score)
        .saturating_add(tier_score);
    let breakdown = format!(
        "leadership {WAR_PLAYER_ATTACK_BASE} + crew muscle {crew_muscle} (home district) + {} ({guard_bonus}) + {} ({business_score}) + {} ({tier_score}) = {score} attack.",
        count_label(guards, "guard", "guards"),
        count_label(businesses, "player business", "player businesses"),
        count_label(tiers, "upgrade tier", "upgrade tiers"),
    );
    PlayerAttack {
        crew_muscle,
        guards,
        guard_bonus,
        businesses,
        tiers,
        score,
        breakdown,
    }
}

/// Rival defence before the seeded roll, from its own holdings.
#[allow(dead_code)]
pub(crate) struct RivalDefense {
    pub temperament_bonus: i32,
    pub businesses: u32,
    pub tiers: u32,
    pub districts: u32,
    pub control_bonus: i32,
    pub score: i32,
    pub breakdown: String,
}

pub(crate) fn rival_defense_base(
    save: &WorldSave,
    ai: &AiOrganizationSave,
    target_control_bps: Option<i32>,
) -> RivalDefense {
    let pack = seed_pack();
    let temperament = temperament_for(&pack, ai);
    let temperament_bonus = temperament.defense_bonus();
    let (businesses, tiers) = rival_business_stats(save, &ai.id);
    let districts = u32::try_from(owned_district_ids(save, &ai.id).len()).unwrap_or(u32::MAX);
    let control_bonus = target_control_bps.unwrap_or(0).max(0).saturating_mul(10) / 10_000;
    let business_score = i32::try_from(businesses)
        .unwrap_or(i32::MAX)
        .saturating_mul(WAR_RIVAL_BIZ_DEF_WEIGHT);
    let tier_score = i32::try_from(tiers)
        .unwrap_or(i32::MAX)
        .saturating_mul(WAR_RIVAL_TIER_DEF_WEIGHT);
    let district_score = i32::try_from(districts)
        .unwrap_or(i32::MAX)
        .saturating_mul(WAR_RIVAL_DISTRICT_DEF_WEIGHT);
    let score = WAR_RIVAL_DEFENSE_BASE
        .saturating_add(temperament_bonus)
        .saturating_add(business_score)
        .saturating_add(tier_score)
        .saturating_add(district_score)
        .saturating_add(control_bonus);
    let breakdown = format!(
        "base {WAR_RIVAL_DEFENSE_BASE} + {} {temperament_bonus} + {} ({business_score}) + {} ({tier_score}) + {} ({district_score}) + control {control_bonus} = {score} defence.",
        temperament.label(),
        count_label(businesses, "rival business", "rival businesses"),
        count_label(tiers, "upgrade tier", "upgrade tiers"),
        count_label(districts, "district", "districts"),
    );
    RivalDefense {
        temperament_bonus,
        businesses,
        tiers,
        districts,
        control_bonus,
        score,
        breakdown,
    }
}

fn player_power_base(save: &WorldSave) -> i32 {
    player_attack_base(save).score
}

fn rival_power_base(save: &WorldSave, ai: &AiOrganizationSave) -> i32 {
    rival_defense_base(save, ai, None).score
}

fn temperament_truce_score(temperament: RivalTemperament) -> i32 {
    match temperament {
        RivalTemperament::Cautious => 25,
        RivalTemperament::Commercial => 15,
        RivalTemperament::Territorial => 5,
        RivalTemperament::Aggressive => -20,
    }
}

fn temperament_tribute_score(temperament: RivalTemperament) -> i32 {
    match temperament {
        RivalTemperament::Cautious => 20,
        RivalTemperament::Commercial => 25,
        RivalTemperament::Territorial => 0,
        RivalTemperament::Aggressive => -30,
    }
}

/// Whether a rival accepts a truce gift. Inputs: temperament, relative
/// strength and the rival's cash pool. Deterministic, no roll.
fn truce_acceptance(
    save: &WorldSave,
    ai: &AiOrganizationSave,
    temperament: RivalTemperament,
) -> (bool, String) {
    let player_power = player_power_base(save);
    let rival_power = rival_power_base(save, ai);
    let treasury = treasury_for(save, ai);
    let gift = WAR_TRUCE_GIFT_CENTS;
    let mut score = 45;
    let temperament_part = temperament_truce_score(temperament);
    score += temperament_part;
    let diff = player_power.saturating_sub(rival_power);
    let strength_part = if diff >= 20 {
        30
    } else if diff >= 0 {
        15
    } else if diff >= -20 {
        0
    } else {
        -25
    };
    score += strength_part;
    let cash_part = if treasury < gift.saturating_mul(2) {
        15
    } else if treasury > gift.saturating_mul(5) {
        -10
    } else {
        0
    };
    score += cash_part;
    let respect = save
        .organization
        .as_ref()
        .map(|org| org.respect)
        .unwrap_or(0);
    let respect_part = i32::try_from(((respect - 10) / 5).clamp(0, 25)).unwrap_or(0);
    score += respect_part;
    let accepted = score >= 50;
    let reason = format!(
        "Truce score {score} (needs 50): base 45 + {} {temperament_part}; your strength {player_power} vs their {rival_power} ({strength_part}); rival cash {} vs gift {} ({cash_part}); your respect {respect} (+{respect_part}).",
        temperament.label(),
        format_cents(treasury),
        format_cents(gift),
    );
    (accepted, reason)
}

/// Whether a rival pays tribute. Inputs: cash pool, temperament and relative
/// strength. A rival that cannot pay is always refused. Deterministic.
fn tribute_acceptance(
    save: &WorldSave,
    ai: &AiOrganizationSave,
    temperament: RivalTemperament,
) -> (bool, String) {
    let player_power = player_power_base(save);
    let rival_power = rival_power_base(save, ai);
    let treasury = treasury_for(save, ai);
    let amount = WAR_TRIBUTE_CENTS;
    if treasury < amount {
        return (
            false,
            format!(
                "Tribute refused: {} holds {} and cannot pay {}.",
                ai.name,
                format_cents(treasury),
                format_cents(amount)
            ),
        );
    }
    let mut score = 40;
    let temperament_part = temperament_tribute_score(temperament);
    score += temperament_part;
    let diff = player_power.saturating_sub(rival_power);
    let strength_part = if diff >= 25 {
        35
    } else if diff >= 10 {
        20
    } else if diff >= 0 {
        5
    } else {
        -35
    };
    score += strength_part;
    let cash_part = if treasury >= amount.saturating_mul(4) {
        15
    } else {
        0
    };
    score += cash_part;
    let accepted = score >= 50;
    let reason = format!(
        "Tribute score {score} (needs 50): base 40 + {} {temperament_part}; your strength {player_power} vs their {rival_power} ({strength_part}); rival cash {} vs demand {} ({cash_part}).",
        temperament.label(),
        format_cents(treasury),
        format_cents(amount),
    );
    (accepted, reason)
}

pub(crate) fn war_kind_label(kind: &str) -> &'static str {
    match kind {
        "declared" => "War declared",
        "attack" => "Player attack",
        "counter_raid" => "Rival counter-raid",
        "raid" => "Rival raid",
        "truce" => "Truce offer",
        "tribute" => "Tribute demand",
        _ => "War event",
    }
}

pub(crate) fn war_outcome_label(outcome: &str) -> &'static str {
    match outcome {
        "declared" => "War declared",
        "repelled" => "Repelled",
        "softened" => "Softened",
        "taken" => "Taken",
        "held" => "Held with damage",
        "lost" => "District lost",
        "accepted" => "Accepted",
        "rejected" => "Refused",
        _ => "Recorded",
    }
}

/// Recent war records, newest first, for the Wars screen.
pub(crate) fn war_record_views(save: &WorldSave) -> Vec<WarRecordView> {
    save.war_history
        .iter()
        .rev()
        .take(30)
        .map(|record| WarRecordView {
            rival_id: record.rival_id.clone(),
            rival_name: record.rival_name.clone(),
            district_id: record.district_id.clone(),
            district_name: record.district_name.clone(),
            at_tick: record.at_tick,
            time_label: format_ago(save.tick, record.at_tick),
            attacker: record.attacker.clone(),
            attacker_label: match record.attacker.as_str() {
                "player" => "Your crew".to_owned(),
                "rival" => record.rival_name.clone(),
                _ => "Nobody".to_owned(),
            },
            kind: record.kind.clone(),
            kind_label: war_kind_label(&record.kind).to_owned(),
            outcome: record.outcome.clone(),
            outcome_label: war_outcome_label(&record.outcome).to_owned(),
            attack_score: record.attack_score,
            defense_score: record.defense_score,
            cost_cents: record.cost_cents,
            cost_display: record.cost_label.clone(),
            reason: record.reason.clone(),
        })
        .collect()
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
        RivalStance::Broken => "Broken: no districts left. It keeps its cash and can rebuild by claiming a district. It cannot make a truce.".to_string(),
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
            let war = war_state_for(save, &ai.id);
            let at_war = war.is_some_and(|war| war.war_declared);
            let broken = owned_ids.is_empty();
            let stance = stance_with_war(recent, pressed, at_war, broken);
            let truce_days_left = war
                .and_then(|war| war.truce_until_tick)
                .map(|until| days_until(until, save.tick))
                .unwrap_or(0);
            let truce_until_tick = war
                .and_then(|war| war.truce_until_tick)
                .filter(|until| *until > save.tick);
            let truce_cooldown_days_left = war
                .and_then(|war| war.truce_cooldown_until_tick)
                .map(|until| days_until(until, save.tick))
                .unwrap_or(0);
            let tribute_cooldown_days_left = war
                .and_then(|war| war.tribute_cooldown_until_tick)
                .map(|until| days_until(until, save.tick))
                .unwrap_or(0);
            let income_penalty_days = war
                .and_then(|war| war.income_penalty_until_tick)
                .map(|until| days_until(until, save.tick))
                .unwrap_or(0);
            let income_penalty_label = if income_penalty_days > 0 {
                Some(format!(
                    "Softened: income down {}% for {} more {}.",
                    WAR_SOFTENED_INCOME_PENALTY_BPS / 100,
                    income_penalty_days,
                    plural_days(income_penalty_days)
                ))
            } else {
                None
            };
            let war_state = if truce_days_left > 0 {
                "truce"
            } else if at_war {
                "war"
            } else {
                "peace"
            };
            let war_state_label = if stance == RivalStance::Broken {
                "Broken · no districts".to_owned()
            } else if truce_days_left > 0 {
                format!(
                    "Truce · {} {} left",
                    truce_days_left,
                    plural_days(truce_days_left)
                )
            } else if at_war {
                "At war".to_owned()
            } else {
                "No war".to_owned()
            };
            let wallet = balance_or_zero(&save.ledger, &save.character.cash_account);
            let declare_war_block_reason = if at_war {
                Some(format!("You are already at war with {}.", ai.name))
            } else if wallet < WAR_DECLARATION_COST_CENTS {
                Some(format!(
                    "Declaring war on {} costs {}. You have {}.",
                    ai.name,
                    format_cents(WAR_DECLARATION_COST_CENTS),
                    format_cents(wallet)
                ))
            } else {
                None
            };
            let can_declare_war = declare_war_block_reason.is_none();
            let offer_truce_block_reason = if stance == RivalStance::Broken {
                Some(format!(
                    "{} has no districts left and cannot make a truce.",
                    ai.name
                ))
            } else if stance != RivalStance::Hostile {
                Some("You can only offer a truce to a hostile rival.".to_owned())
            } else if truce_days_left > 0 {
                Some(format!(
                    "A truce with {} is already active for {} more {}.",
                    ai.name,
                    truce_days_left,
                    plural_days(truce_days_left)
                ))
            } else if truce_cooldown_days_left > 0 {
                Some(format!(
                    "You offered {} a truce recently. You can offer again in {} {}.",
                    ai.name,
                    truce_cooldown_days_left,
                    plural_days(truce_cooldown_days_left)
                ))
            } else if wallet < WAR_TRUCE_GIFT_CENTS {
                Some(format!(
                    "A truce gift for {} costs {}. You have {}.",
                    ai.name,
                    format_cents(WAR_TRUCE_GIFT_CENTS),
                    format_cents(wallet)
                ))
            } else {
                None
            };
            let can_offer_truce = offer_truce_block_reason.is_none();
            let demand_tribute_block_reason = if tribute_cooldown_days_left > 0 {
                Some(format!(
                    "You demanded tribute from {} recently. You can demand again in {} {}.",
                    ai.name,
                    tribute_cooldown_days_left,
                    plural_days(tribute_cooldown_days_left)
                ))
            } else {
                None
            };
            let can_demand_tribute = demand_tribute_block_reason.is_none();
            let next_action = if stance == RivalStance::Broken {
                format!(
                    "{} is broken and can rebuild by claiming a district.",
                    ai.name
                )
            } else if truce_days_left > 0 {
                format!(
                    "Truce holds for {} more {}. Attacks and raids are paused.",
                    truce_days_left,
                    plural_days(truce_days_left)
                )
            } else if at_war {
                "At war: open a rival-held district to attack it.".to_owned()
            } else if can_offer_truce {
                "Hostile: offer a truce or declare war.".to_owned()
            } else {
                "Declare war to unlock attacks on this rival's districts.".to_owned()
            };
            let last_attack = save.war_history.iter().rev().find(|record| {
                record.rival_id == ai.id && record.kind == "attack" && record.attacker == "player"
            });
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
                at_war,
                war_state: war_state.to_owned(),
                war_state_label,
                war_declared_at_tick: war.and_then(|war| war.declared_at_tick),
                war_declared_time_label: war
                    .and_then(|war| war.declared_at_tick)
                    .map(|tick| format_ago(save.tick, tick)),
                truce_days_left,
                truce_until_tick,
                truce_cooldown_days_left,
                tribute_cooldown_days_left,
                income_penalty_label,
                next_action,
                can_declare_war,
                declare_war_block_reason,
                declare_war_cost_cents: WAR_DECLARATION_COST_CENTS,
                declare_war_cost_display: format_cents(WAR_DECLARATION_COST_CENTS),
                can_offer_truce,
                offer_truce_block_reason,
                truce_gift_cents: WAR_TRUCE_GIFT_CENTS,
                truce_gift_display: format_cents(WAR_TRUCE_GIFT_CENTS),
                truce_days: u32::try_from(WAR_TRUCE_DAYS).unwrap_or(5),
                can_demand_tribute,
                demand_tribute_block_reason,
                tribute_amount_cents: WAR_TRIBUTE_CENTS,
                tribute_amount_display: format_cents(WAR_TRIBUTE_CENTS),
                last_attack_tick: last_attack.map(|record| record.at_tick),
                last_attack_time_label: last_attack
                    .map(|record| format_ago(save.tick, record.at_tick)),
                last_attack_outcome: last_attack.map(|record| record.outcome.clone()),
                last_attack_outcome_label: last_attack
                    .map(|record| war_outcome_label(&record.outcome).to_owned()),
                last_attack_district_name: last_attack.map(|record| record.district_name.clone()),
                last_attack_reason: last_attack.map(|record| record.reason.clone()),
                last_attack_cost_display: last_attack.map(|record| record.cost_label.clone()),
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
        let mut posted_for_rival = 0i64;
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
                posted_for_rival = posted_for_rival.saturating_add(income.income_posted_cents);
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
        let softened = war_state_for(save, &rival_id)
            .and_then(|war| war.income_penalty_until_tick)
            .is_some_and(|until| until > tick);
        if softened && posted_for_rival > 0 {
            let penalty = posted_for_rival
                .saturating_mul(i64::from(WAR_SOFTENED_INCOME_PENALTY_BPS))
                / 10_000;
            let balance = balance_or_zero(&save.ledger, &account);
            let pay = balance.min(penalty);
            if pay > 0 {
                ensure_sink(&mut save.ledger, conn)?;
                let tx_id = format!("tick-{tick}-rival-war-damage-{rival_id}");
                let rival_name = save
                    .ai_organizations
                    .iter()
                    .find(|ai| ai.id == rival_id)
                    .map(|ai| ai.name.clone())
                    .unwrap_or_else(|| rival_id.clone());
                let memo = format!("War damage: {rival_name}");
                post_transfer(
                    &mut save.ledger,
                    conn,
                    &TransferRequest {
                        tx_id: &tx_id,
                        key: &tx_id,
                        from: &account,
                        to: SINK_ACCOUNT,
                        cents: pay,
                        kind: "war_damage",
                        memo: &memo,
                        tick,
                        created_utc_ms: now_ms,
                        actor_id: &actor,
                    },
                )?;
            }
        }
    }
    sync_rival_holdings(save);
    Ok(total_posted)
}

/// Charge daily guard officer wages from the player's wallet. An officer whose
/// full wage cannot be paid takes what is left and leaves the roster.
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
    let valid_districts: Vec<String> = save
        .districts
        .iter()
        .filter(|district| district.controller_type == "org")
        .map(|district| district.district_id.clone())
        .collect();
    let mut removed: Vec<String> = Vec::new();
    let officers: Vec<GuardOfficerSave> = save
        .guard_officers
        .iter()
        .filter(|officer| valid_districts.contains(&officer.district_id))
        .cloned()
        .collect();
    for officer in &save.guard_officers {
        if !valid_districts.contains(&officer.district_id) {
            removed.push(officer.id.clone());
        }
    }
    for officer in officers {
        let wage = guard_tier_wage(officer.tier);
        let balance = balance_or_zero(&save.ledger, &wallet);
        let pay = balance.min(wage);
        if pay > 0 {
            ensure_sink(&mut save.ledger, conn)?;
            let district_name = save
                .districts
                .iter()
                .find(|district| district.district_id == officer.district_id)
                .map(|district| district.name.clone())
                .unwrap_or_else(|| officer.district_id.clone());
            let tx_id = format!("tick-{tick}-guard-wage-{}", officer.id);
            let memo = format!("Guard wages: {} ({district_name})", officer.name);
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
        if pay < wage {
            removed.push(officer.id.clone());
            lost_total = lost_total.saturating_add(1);
            let district_name = save
                .districts
                .iter()
                .find(|district| district.district_id == officer.district_id)
                .map(|district| district.name.clone())
                .unwrap_or_else(|| officer.district_id.clone());
            push_activity(
                save,
                tick,
                "territory",
                "shield",
                "crimson",
                "Guard post left",
                &format!(
                    "{district_name}: officer {} left because the {}/day wage could not be paid.",
                    officer.name,
                    format_cents(wage)
                ),
            );
        }
    }
    save.guard_officers
        .retain(|officer| !removed.iter().any(|id| id == &officer.id));
    sync_guard_posts(save);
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
    if crate::police::is_laying_low(save, tick) {
        return None;
    }
    let mut best: Option<RaidPlan> = None;
    for ai in &save.ai_organizations {
        let Some(state) = state_for(save, &ai.id) else {
            continue;
        };
        if state.stance != "hostile" {
            continue;
        }
        if war_state_for(save, &ai.id)
            .and_then(|war| war.truce_until_tick)
            .is_some_and(|until| until > tick)
        {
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
    let at_war = war_state_for(save, &plan.rival_id).is_some_and(|war| war.war_declared);
    save.war_history.push(WarRecordSave {
        rival_id: plan.rival_id.clone(),
        rival_name: plan.rival_name.clone(),
        district_id: plan.district_id.clone(),
        district_name: plan.district_name.clone(),
        at_tick: tick,
        attacker: "rival".to_owned(),
        kind: if at_war { "counter_raid" } else { "raid" }.to_owned(),
        outcome: plan.outcome.id().to_owned(),
        attack_score: plan.attack_score,
        defense_score: plan.defense_score,
        cost_cents: 0,
        cost_label: "No cash moved".to_owned(),
        reason: history.reason.clone(),
    });
    match plan.outcome {
        RaidOutcome::Lost => {
            crate::police::on_district_lost(save, &plan.district_id, tick);
        }
        _ => {
            crate::police::on_rival_raid(save, &plan.district_id, plan.guards, tick);
        }
    }
    match plan.outcome {
        RaidOutcome::Repelled => {
            crate::world::award_tokens(save, 2);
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
    let rebuilding = own_ids.is_empty();
    // Until Boss of the City is earned, rivals stop flipping player districts
    // by claim while the player holds 70%, so the ten-day hold is reachable.
    // Once the milestone is done, rivals come back for their districts and
    // claim normally; a pressed rival can always contest the player.
    let total_districts = save.districts.len().max(1);
    let boss_done = crate::run::boss_city_done(save);
    let player_at_win_share = i64::try_from(player_districts).unwrap_or(0)
        * i64::from(CONTROL_FULL_BPS)
        >= i64::try_from(total_districts).unwrap_or(1) * i64::from(CITY_CONTROL_WIN_BPS);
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
        // A zero-district rival rebuilds only from unclaimed land and never
        // takes the player's last district.
        if rebuilding && (player_owned || district.controller_type == "ai") {
            continue;
        }
        if player_owned && player_districts <= 1 {
            continue;
        }
        if player_owned && player_at_win_share && !pressed && !boss_done {
            continue;
        }
        if !rebuilding && treasury < def.claim_cost_cents {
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
    let rebuilding = owned_district_ids(save, &ai.id).is_empty();
    let claim_cost = if rebuilding { 0 } else { def.claim_cost_cents };
    if treasury < claim_cost {
        return Ok(false);
    }
    if claim_cost > 0 {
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
                cents: claim_cost,
                kind: "district_claim",
                memo: &memo,
                tick,
                created_utc_ms: tick.saturating_mul(TICK_MS),
                actor_id: &save.character.id,
            },
        )?;
    }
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
        cost_cents: claim_cost,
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
    let cost_display = format_cents(claim_cost);
    let detail = if rebuilding {
        format!(
            "{} rebuilt by claiming {} as a zero-district crew (${}). Control share is 100%.",
            ai.name, def.name, "0.00"
        )
    } else if from_controller == "Unclaimed" {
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

/// Station one Rookie guard in a player-controlled district. Kept as the
/// Phase 11 entry point; hiring now charges the Rookie hire cost and records a
/// named officer. The daily wage is paid from the wallet at each day boundary.
pub fn guard_district(
    data_dir: &Path,
    request: &GuardDistrictRequest,
) -> Result<GuardDistrictResult, AppError> {
    hire_guard(
        data_dir,
        &HireGuardRequest {
            district_id: request.district_id.clone(),
            tier: Some(1),
        },
    )
}

/// Hire one named guard officer in a player-controlled district.
pub fn hire_guard(
    data_dir: &Path,
    request: &HireGuardRequest,
) -> Result<GuardDistrictResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let district_id = request.district_id.trim().to_owned();
    let tier = request.tier.unwrap_or(1);
    let notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        hire_inner(conn, &mut loaded_ref.save, &district_id, tier)?
    };
    let mut notice = notice;
    notice.state_hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    let dashboard = build_dashboard(&loaded);
    Ok(GuardDistrictResult {
        notice,
        dashboard: Box::new(dashboard),
    })
}

fn hire_inner(
    conn: &Connection,
    save: &mut WorldSave,
    district_id: &str,
    tier: u8,
) -> Result<GuardDistrictNotice, AppError> {
    if guard_tier_index(tier).is_none() {
        return Err(WorldError::Plain(format!(
            "Guard tier must be between 1 and {GUARD_TIER_MAX}."
        ))
        .into());
    }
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
    let current = u32::try_from(guard_roster(save, district_id).len()).unwrap_or(u32::MAX);
    let max_guards = crate::campaign::guard_slots(save);
    if current >= max_guards {
        return Err(WorldError::Plain(format!(
            "{district_name} already has the maximum of {max_guards} guard posts."
        ))
        .into());
    }
    let hire_cost = guard_tier_hire_cost(tier);
    let wage = guard_tier_wage(tier);
    let wallet = save.character.cash_account.clone();
    let balance = balance_or_zero(&save.ledger, &wallet);
    if balance < hire_cost {
        return Err(WorldError::Plain(format!(
            "Hiring a {} guard costs {}. You have {}.",
            guard_tier_label(tier),
            format_cents(hire_cost),
            format_cents(balance)
        ))
        .into());
    }
    let tick = save.tick;
    let now_ms = tick.saturating_mul(TICK_MS);
    save.guard_counter = save.guard_counter.saturating_add(1);
    let counter = save.guard_counter;
    let guard_id = format!("guard-{counter}");
    let guard_name = guard_officer_name(counter);
    if hire_cost > 0 {
        ensure_sink(&mut save.ledger, conn)?;
        let tx_id = format!("guard-hire-{tick}-{guard_id}");
        let memo = format!("Guard hire: {guard_name} ({})", guard_tier_label(tier));
        post_transfer(
            &mut save.ledger,
            conn,
            &TransferRequest {
                tx_id: &tx_id,
                key: &tx_id,
                from: &wallet,
                to: SINK_ACCOUNT,
                cents: hire_cost,
                kind: "guard_hire",
                memo: &memo,
                tick,
                created_utc_ms: now_ms,
                actor_id: &save.character.id,
            },
        )?;
    }
    save.guard_officers.push(GuardOfficerSave {
        id: guard_id.clone(),
        district_id: district_id.to_owned(),
        name: guard_name.clone(),
        tier,
        hired_at_tick: tick,
    });
    sync_guard_posts(save);
    let guards = u32::try_from(guard_roster(save, district_id).len()).unwrap_or(u32::MAX);
    let defense = player_defense(save, district_id);
    let wage_display = format!("{}/day", format_cents(wage));
    let hire_display = format_cents(hire_cost);
    let tier_label = guard_tier_label(tier);
    push_activity(
        save,
        tick,
        "territory",
        "shield",
        "gold",
        "Guard hired",
        &format!(
            "Hired {guard_name} ({tier_label}) for {district_name} for {hire_display}. Guard posts: {guards} of {max_guards}. Raid defence is now {}.",
            defense.score
        ),
    );
    let message = format!(
        "Hired {guard_name} ({tier_label}) for {district_name} for {hire_display}. Guard posts: {guards} of {max_guards}. The daily wage is {wage_display}, paid from your wallet at each day boundary. Raid defence is now {}.",
        defense.score
    );
    Ok(GuardDistrictNotice {
        action: "guard".to_owned(),
        district_id: district_id.to_owned(),
        district_name,
        title: "Guard hired".to_owned(),
        message,
        guards,
        max_guards,
        defense_score: defense.score,
        guard_wage_cents: wage,
        guard_wage_display: wage_display,
        guard_id,
        guard_name,
        tier,
        tier_label: tier_label.to_owned(),
        hire_cost_cents: hire_cost,
        hire_cost_display: hire_display,
        state_hash: String::new(),
    })
}

/// Dismiss one named guard officer. No hire fee is refunded.
pub fn dismiss_guard(
    data_dir: &Path,
    request: &DismissGuardRequest,
) -> Result<DismissGuardResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let guard_id = request.guard_id.trim().to_owned();
    let notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        dismiss_inner(conn, &mut loaded_ref.save, &guard_id)?
    };
    let mut notice = notice;
    notice.state_hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    let dashboard = build_dashboard(&loaded);
    Ok(DismissGuardResult {
        notice,
        dashboard: Box::new(dashboard),
    })
}

fn dismiss_inner(
    conn: &Connection,
    save: &mut WorldSave,
    guard_id: &str,
) -> Result<DismissGuardNotice, AppError> {
    let max_guards = crate::campaign::guard_slots(save);
    let Some(index) = save
        .guard_officers
        .iter()
        .position(|officer| officer.id == guard_id)
    else {
        return Err(WorldError::Plain(format!("Unknown guard officer: {guard_id}.")).into());
    };
    let officer = save.guard_officers.remove(index);
    sync_guard_posts(save);
    let district_name = save
        .districts
        .iter()
        .find(|district| district.district_id == officer.district_id)
        .map(|district| district.name.clone())
        .unwrap_or_else(|| officer.district_id.clone());
    let guards = u32::try_from(guard_roster(save, &officer.district_id).len()).unwrap_or(0);
    let defense = player_defense(save, &officer.district_id);
    let tick = save.tick;
    let message = format!(
        "Dismissed {} ({}) from {district_name}. Guard posts: {guards} of {max_guards}. Raid defence is now {}.",
        officer.name,
        guard_tier_label(officer.tier),
        defense.score
    );
    push_activity(
        save,
        tick,
        "territory",
        "shield",
        "neutral",
        "Guard dismissed",
        &message,
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("guard-dismiss-{tick}-{guard_id}"),
        "territory",
        &format!("Guard dismissed: {}", officer.name),
    )?;
    Ok(DismissGuardNotice {
        action: "dismiss_guard".to_owned(),
        guard_id: officer.id,
        guard_name: officer.name,
        district_id: officer.district_id,
        district_name,
        title: "Guard dismissed".to_owned(),
        message,
        guards,
        max_guards,
        defense_score: defense.score,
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

// ---------------------------------------------------------------------------
// Phase 12: war declaration, attacks and peace offers
// ---------------------------------------------------------------------------

fn paid_label(cents: i64) -> String {
    format!("{} paid", format_cents(cents))
}

fn received_label(cents: i64) -> String {
    format!("{} received", format_cents(cents))
}

/// Declare war on one rival. Costs cash, makes the rival hostile, unlocks
/// attacks on its districts and allows counter-raids against the player.
pub fn declare_war(
    data_dir: &Path,
    request: &DeclareWarRequest,
) -> Result<DeclareWarResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let rival_id = request.rival_id.trim().to_owned();
    let notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        declare_war_inner(conn, &mut loaded_ref.save, &rival_id)?
    };
    let mut notice = notice;
    notice.state_hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    let dashboard = build_dashboard(&loaded);
    Ok(DeclareWarResult {
        notice,
        dashboard: Box::new(dashboard),
    })
}

fn declare_war_inner(
    conn: &Connection,
    save: &mut WorldSave,
    rival_id: &str,
) -> Result<DeclareWarNotice, AppError> {
    let ai = save
        .ai_organizations
        .iter()
        .find(|ai| ai.id == rival_id)
        .cloned()
        .ok_or_else(|| WorldError::Plain(format!("Unknown rival: {rival_id}.")))?;
    let Some(war) = war_state_for(save, rival_id).cloned() else {
        return Err(WorldError::Plain(format!("Unknown rival: {rival_id}.")).into());
    };
    if war.war_declared {
        return Err(WorldError::Plain(format!("You are already at war with {}.", ai.name)).into());
    }
    let tick = save.tick;
    if save.character.jail_until_tick > tick {
        return Err(WorldError::Plain(
            "You are in jail. You cannot declare war until you are released.".to_owned(),
        )
        .into());
    }
    if crate::police::is_laying_low(save, tick) {
        return Err(WorldError::Plain(format!(
            "You are laying low until Day {}. You cannot declare war while laying low.",
            day_of(Tick::from_ticks(save.lay_low_until_tick)) + 1
        ))
        .into());
    }
    if war.truce_until_tick.is_some_and(|until| until > tick) {
        let left = days_until(war.truce_until_tick.unwrap_or(0), tick);
        return Err(WorldError::Plain(format!(
            "A truce with {} runs for {} more {}. You cannot declare war until it ends.",
            ai.name,
            left,
            plural_days(left)
        ))
        .into());
    }
    let respect = save
        .organization
        .as_ref()
        .map(|org| org.respect)
        .unwrap_or(0);
    if respect < 10 {
        return Err(WorldError::Plain(format!(
            "Declaring war needs 10 respect (you have {respect}). Win jobs, take districts or win wars to earn respect."
        ))
        .into());
    }
    let wallet = save.character.cash_account.clone();
    let balance = balance_or_zero(&save.ledger, &wallet);
    if balance < WAR_DECLARATION_COST_CENTS {
        return Err(WorldError::Plain(format!(
            "Declaring war on {} costs {}. You have {}.",
            ai.name,
            format_cents(WAR_DECLARATION_COST_CENTS),
            format_cents(balance)
        ))
        .into());
    }
    ensure_sink(&mut save.ledger, conn)?;
    let tx_id = format!("war-declare-{tick}-{rival_id}");
    let memo = format!("War declaration: {}", ai.name);
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: &wallet,
            to: SINK_ACCOUNT,
            cents: WAR_DECLARATION_COST_CENTS,
            kind: "war_declaration",
            memo: &memo,
            tick,
            created_utc_ms: tick.saturating_mul(TICK_MS),
            actor_id: &save.character.id,
        },
    )?;
    if let Some(war) = war_state_mut(save, rival_id) {
        war.war_declared = true;
        war.declared_at_tick = Some(tick);
    }
    refresh_stances(save);
    crate::police::on_war_declared(save, tick);
    let cost_display = format_cents(WAR_DECLARATION_COST_CENTS);
    let reason = format!(
        "Your crew declared war on {} for {cost_display}. {} is hostile, may counter-raid one of your districts each day, and its districts can now be attacked from district detail.",
        ai.name, ai.name
    );
    save.war_history.push(WarRecordSave {
        rival_id: rival_id.to_owned(),
        rival_name: ai.name.clone(),
        district_id: String::new(),
        district_name: String::new(),
        at_tick: tick,
        attacker: "player".to_owned(),
        kind: "declared".to_owned(),
        outcome: "declared".to_owned(),
        attack_score: 0,
        defense_score: 0,
        cost_cents: WAR_DECLARATION_COST_CENTS,
        cost_label: paid_label(WAR_DECLARATION_COST_CENTS),
        reason: reason.clone(),
    });
    push_activity(
        save,
        tick,
        "territory",
        "swords",
        "crimson",
        "War declared",
        &reason,
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("war-declare-{tick}-{rival_id}"),
        "territory",
        &format!("War declared: {}", ai.name),
    )?;
    crate::world::adjust_respect(save, 1);
    Ok(DeclareWarNotice {
        action: "declare_war".to_owned(),
        rival_id: rival_id.to_owned(),
        rival_name: ai.name.clone(),
        title: "War declared".to_owned(),
        message: format!(
            "You declared war on {}. {cost_display} paid. Their districts can now be attacked from district detail. They are hostile and may counter-raid one of your districts each day.",
            ai.name
        ),
        cost_cents: WAR_DECLARATION_COST_CENTS,
        cost_display,
        state_hash: String::new(),
    })
}

/// Attack one rival-held district from District detail. Requires declared war,
/// costs cash, and allows at most one player attack per day across all rivals.
pub fn attack_district(
    data_dir: &Path,
    request: &AttackDistrictRequest,
) -> Result<AttackDistrictResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let district_id = request.district_id.trim().to_owned();
    let notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        attack_inner(conn, &mut loaded_ref.save, &district_id)?
    };
    let mut notice = notice;
    notice.state_hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    let dashboard = build_dashboard(&loaded);
    Ok(AttackDistrictResult {
        notice,
        dashboard: Box::new(dashboard),
    })
}

fn attack_inner(
    conn: &Connection,
    save: &mut WorldSave,
    district_id: &str,
) -> Result<AttackDistrictNotice, AppError> {
    let pack = seed_pack();
    let Some(index) = save
        .districts
        .iter()
        .position(|district| district.district_id == district_id)
    else {
        return Err(WorldError::Plain(format!("Unknown district: {district_id}.")).into());
    };
    let district_before = save.districts[index].clone();
    if district_before.controller_type != "ai" {
        return Err(WorldError::Plain(format!(
            "{} is not held by a rival crew.",
            district_before.name
        ))
        .into());
    }
    let rival_id = district_before
        .controller_org_id
        .clone()
        .unwrap_or_default();
    let Some(ai) = save
        .ai_organizations
        .iter()
        .find(|ai| ai.id == rival_id)
        .cloned()
    else {
        return Err(WorldError::Plain(format!(
            "Unknown rival for district {}.",
            district_before.name
        ))
        .into());
    };
    let Some(war) = war_state_for(save, &rival_id).cloned() else {
        return Err(WorldError::Plain(format!("Unknown rival: {rival_id}.")).into());
    };
    if !war.war_declared {
        return Err(WorldError::Plain(format!(
            "Declare war on {} before you can attack {}.",
            ai.name, district_before.name
        ))
        .into());
    }
    let tick = save.tick;
    if save.character.jail_until_tick > tick {
        return Err(WorldError::Plain(
            "You are in jail. You cannot attack until you are released.".to_owned(),
        )
        .into());
    }
    if crate::police::is_laying_low(save, tick) {
        return Err(WorldError::Plain(format!(
            "You are laying low until Day {}. You cannot attack while laying low.",
            day_of(Tick::from_ticks(save.lay_low_until_tick)) + 1
        ))
        .into());
    }
    if war.truce_until_tick.is_some_and(|until| until > tick) {
        let left = days_until(war.truce_until_tick.unwrap_or(0), tick);
        return Err(WorldError::Plain(format!(
            "A truce with {} runs for {} more {}. You cannot attack until it ends.",
            ai.name,
            left,
            plural_days(left)
        ))
        .into());
    }
    let day = day_of(Tick::from_ticks(tick));
    if save
        .last_player_raid_tick
        .is_some_and(|last| day_of(Tick::from_ticks(last)) == day)
    {
        return Err(WorldError::Plain(
            "Your crew can only attack one rival district per day. Wait for the next day."
                .to_owned(),
        )
        .into());
    }
    let wallet = save.character.cash_account.clone();
    let balance = balance_or_zero(&save.ledger, &wallet);
    if balance < WAR_ATTACK_COST_CENTS {
        return Err(WorldError::Plain(format!(
            "Attacking {} costs {}. You have {}.",
            district_before.name,
            format_cents(WAR_ATTACK_COST_CENTS),
            format_cents(balance)
        ))
        .into());
    }
    let attack = player_attack_base(save);
    let defense = rival_defense_base(save, &ai, Some(district_before.control_bps));
    let mut attack_rng = RngStream::keyed(
        save.seed,
        Tick::from_ticks(tick),
        RngDomain::Rival,
        &format!("war-attack:{}:{}", ai.id, district_id),
    );
    let attack_roll = attack_rng.below(WAR_ATTACK_JITTER_MAX);
    let mut defense_rng = RngStream::keyed(
        save.seed,
        Tick::from_ticks(tick),
        RngDomain::Rival,
        &format!("war-defense:{}:{}", ai.id, district_id),
    );
    let defense_roll = defense_rng.below(WAR_DEFENSE_JITTER_MAX);
    let attack_score = attack
        .score
        .saturating_add(i32::try_from(attack_roll).unwrap_or(0));
    let defense_score = defense
        .score
        .saturating_add(i32::try_from(defense_roll).unwrap_or(0));
    let outcome = war_outcome(
        attack_score,
        defense_score,
        WAR_REPELLED_MARGIN,
        WAR_SOFTENED_MARGIN,
    );
    ensure_sink(&mut save.ledger, conn)?;
    let tx_id = format!("war-attack-{tick}-{district_id}");
    let memo = format!("Attack on {}", district_before.name);
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: &wallet,
            to: SINK_ACCOUNT,
            cents: WAR_ATTACK_COST_CENTS,
            kind: "war_attack",
            memo: &memo,
            tick,
            created_utc_ms: tick.saturating_mul(TICK_MS),
            actor_id: &save.character.id,
        },
    )?;
    save.last_player_raid_tick = Some(tick);
    crate::police::on_player_attack(save, district_id, tick);
    if matches!(outcome, WarOutcome::Taken) {
        crate::police::on_district_taken(save, district_id, tick);
    }
    let control_after = match outcome {
        WarOutcome::Softened => {
            (district_before.control_bps - WAR_SOFTENED_CONTROL_LOSS_BPS).max(WAR_MIN_CONTROL_BPS)
        }
        _ => district_before.control_bps,
    };
    let opening = match outcome {
        WarOutcome::Repelled => format!(
            "Your crew attacked {} and was repelled.",
            district_before.name
        ),
        WarOutcome::Softened => format!(
            "Your crew attacked {} and softened it: control fell to {}% and rival income is down 10% for {} days.",
            district_before.name,
            (control_after + 50) / 100,
            WAR_SOFTENED_PENALTY_DAYS
        ),
        WarOutcome::Taken => format!(
            "Your crew attacked {} and took the district.",
            district_before.name
        ),
    };
    let reason = format!(
        "{opening} Attack {attack_score} ({} roll {attack_roll}). Defence {defense_score} ({} roll {defense_roll}).",
        attack.breakdown, defense.breakdown
    );
    let cost_display = format_cents(WAR_ATTACK_COST_CENTS);
    let outcome_label = outcome.label().to_owned();
    save.war_history.push(WarRecordSave {
        rival_id: ai.id.clone(),
        rival_name: ai.name.clone(),
        district_id: district_id.to_owned(),
        district_name: district_before.name.clone(),
        at_tick: tick,
        attacker: "player".to_owned(),
        kind: "attack".to_owned(),
        outcome: outcome.id().to_owned(),
        attack_score,
        defense_score,
        cost_cents: WAR_ATTACK_COST_CENTS,
        cost_label: paid_label(WAR_ATTACK_COST_CENTS),
        reason: reason.clone(),
    });
    match outcome {
        WarOutcome::Repelled => {
            push_activity(
                save,
                tick,
                "territory",
                "shield",
                "crimson",
                "Attack repelled",
                &reason,
            );
            push_notification(
                save,
                conn,
                tick,
                &format!("war-repelled-{tick}-{district_id}"),
                "territory",
                &format!("Attack repelled: {}", district_before.name),
            )?;
        }
        WarOutcome::Softened => {
            save.districts[index].control_bps = control_after;
            if let Some(war) = war_state_mut(save, &ai.id) {
                war.income_penalty_until_tick = Some(
                    tick.saturating_add(WAR_SOFTENED_PENALTY_DAYS.saturating_mul(TICKS_PER_DAY)),
                );
            }
            upsert_district(
                conn,
                &DistrictRow {
                    district_id: district_before.district_id.clone(),
                    city_id: district_before.city_id.clone(),
                    owner_org_id: district_before.controller_org_id.clone(),
                    controller_type: "ai".to_owned(),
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
                "flame",
                "gold",
                "Attack softened district",
                &reason,
            );
            push_notification(
                save,
                conn,
                tick,
                &format!("war-softened-{tick}-{district_id}"),
                "territory",
                &format!("Attack softened: {}", district_before.name),
            )?;
        }
        WarOutcome::Taken => {
            let from_controller = district_before.controller_name.clone();
            let (org_id, org_name) = match &save.organization {
                Some(org) => (org.id.clone(), org.name.clone()),
                None => (save.character.id.clone(), save.character.name.clone()),
            };
            save.guard_officers
                .retain(|officer| officer.district_id != district_id);
            sync_guard_posts(save);
            save.districts[index].controller_type = "org".to_owned();
            save.districts[index].controller_org_id = Some(org_id.clone());
            save.districts[index].controller_name = org_name.clone();
            save.districts[index].control_bps = CONTROL_FULL_BPS;
            if let Some(state) = save
                .rival_states
                .iter_mut()
                .find(|state| state.rival_id == ai.id)
            {
                state.owned_district_ids.retain(|id| id != district_id);
            }
            sync_rival_holdings(save);
            // A war takeover makes the attacked crew hostile through its war
            // state; it does not drag neutral bystander crews into the war.
            if let Some(state) = save
                .rival_states
                .iter_mut()
                .find(|state| state.rival_id == ai.id)
            {
                state.player_claim_ticks.push(tick);
            }
            sync_rival_holdings(save);
            refresh_stances(save);
            refresh_business_nets(save, &pack)?;
            save.district_history.push(DistrictHistorySave {
                district_id: district_id.to_owned(),
                at_tick: tick,
                from_controller_name: from_controller,
                to_controller_name: org_name.clone(),
                cost_cents: 0,
            });
            let security_bps = pack
                .districts
                .iter()
                .find(|def| def.id == district_before.district_id)
                .map(|def| def.security_bps)
                .unwrap_or(0);
            upsert_district(
                conn,
                &DistrictRow {
                    district_id: district_before.district_id.clone(),
                    city_id: district_before.city_id.clone(),
                    owner_org_id: Some(org_id),
                    controller_type: "org".to_owned(),
                    control_bps: i64::from(CONTROL_FULL_BPS),
                    unrest_bps: 0,
                    security_bps: i64::from(security_bps),
                    tax_bps: 0,
                    last_updated_tick: i64::try_from(tick).unwrap_or(i64::MAX),
                },
            )?;
            push_activity(
                save,
                tick,
                "territory",
                "swords",
                "gold",
                "District taken",
                &reason,
            );
            push_notification(
                save,
                conn,
                tick,
                &format!("war-taken-{tick}-{district_id}"),
                "territory",
                &format!("District taken: {}", district_before.name),
            )?;
            crate::world::adjust_respect(save, 5);
        }
    }
    Ok(AttackDistrictNotice {
        action: "attack".to_owned(),
        district_id: district_id.to_owned(),
        district_name: district_before.name.clone(),
        rival_id: ai.id.clone(),
        rival_name: ai.name.clone(),
        outcome: outcome.id().to_owned(),
        outcome_label: outcome_label.clone(),
        title: format!("Attack {outcome_label}"),
        message: format!("{reason} Cost: {cost_display} paid."),
        reason,
        attack_score,
        defense_score,
        cost_cents: WAR_ATTACK_COST_CENTS,
        cost_display,
        state_hash: String::new(),
    })
}

/// Offer a truce gift to a hostile rival. The rival accepts or refuses from
/// temperament, relative strength and its cash pool. The gift is paid only if
/// accepted. A truce stops raids and attacks for a set number of days.
pub fn offer_truce(
    data_dir: &Path,
    request: &OfferTruceRequest,
) -> Result<OfferTruceResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let rival_id = request.rival_id.trim().to_owned();
    let notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        offer_truce_inner(conn, &mut loaded_ref.save, &rival_id)?
    };
    let mut notice = notice;
    notice.state_hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    let dashboard = build_dashboard(&loaded);
    Ok(OfferTruceResult {
        notice,
        dashboard: Box::new(dashboard),
    })
}

fn offer_truce_inner(
    conn: &Connection,
    save: &mut WorldSave,
    rival_id: &str,
) -> Result<OfferTruceNotice, AppError> {
    refresh_stances(save);
    let pack = seed_pack();
    let ai = save
        .ai_organizations
        .iter()
        .find(|ai| ai.id == rival_id)
        .cloned()
        .ok_or_else(|| WorldError::Plain(format!("Unknown rival: {rival_id}.")))?;
    let Some(war) = war_state_for(save, rival_id).cloned() else {
        return Err(WorldError::Plain(format!("Unknown rival: {rival_id}.")).into());
    };
    let tick = save.tick;
    let stance = save
        .rival_states
        .iter()
        .find(|state| state.rival_id == rival_id)
        .map(|state| state.stance.clone())
        .unwrap_or_else(|| "neutral".to_owned());
    if stance == "broken" {
        return Err(WorldError::Plain(format!(
            "{} has no districts left and cannot make a truce.",
            ai.name
        ))
        .into());
    }
    if stance != "hostile" {
        return Err(
            WorldError::Plain("You can only offer a truce to a hostile rival.".to_owned()).into(),
        );
    }
    if war.truce_until_tick.is_some_and(|until| until > tick) {
        let left = days_until(war.truce_until_tick.unwrap_or(0), tick);
        return Err(WorldError::Plain(format!(
            "A truce with {} is already active for {} more {}.",
            ai.name,
            left,
            plural_days(left)
        ))
        .into());
    }
    if war
        .truce_cooldown_until_tick
        .is_some_and(|until| until > tick)
    {
        let left = days_until(war.truce_cooldown_until_tick.unwrap_or(0), tick);
        return Err(WorldError::Plain(format!(
            "You offered {} a truce recently. You can offer again in {} {}.",
            ai.name,
            left,
            plural_days(left)
        ))
        .into());
    }
    let wallet = save.character.cash_account.clone();
    let balance = balance_or_zero(&save.ledger, &wallet);
    if balance < WAR_TRUCE_GIFT_CENTS {
        return Err(WorldError::Plain(format!(
            "A truce gift for {} costs {}. You have {}.",
            ai.name,
            format_cents(WAR_TRUCE_GIFT_CENTS),
            format_cents(balance)
        ))
        .into());
    }
    let temperament = temperament_for(&pack, &ai);
    let (accepted, acceptance_reason) = truce_acceptance(save, &ai, temperament);
    let player_power = player_power_base(save);
    let rival_power = rival_power_base(save, &ai);
    let cooldown_tick = tick.saturating_add(WAR_TRUCE_COOLDOWN_DAYS.saturating_mul(TICKS_PER_DAY));
    let mut gift_paid = 0i64;
    let mut truce_until = None;
    if accepted {
        let account = format!("org:{rival_id}");
        ensure_sink(&mut save.ledger, conn)?;
        let tx_id = format!("truce-gift-{tick}-{rival_id}");
        let memo = format!("Truce gift: {}", ai.name);
        post_transfer(
            &mut save.ledger,
            conn,
            &TransferRequest {
                tx_id: &tx_id,
                key: &tx_id,
                from: &wallet,
                to: &account,
                cents: WAR_TRUCE_GIFT_CENTS,
                kind: "truce_gift",
                memo: &memo,
                tick,
                created_utc_ms: tick.saturating_mul(TICK_MS),
                actor_id: &save.character.id,
            },
        )?;
        gift_paid = WAR_TRUCE_GIFT_CENTS;
        truce_until = Some(tick.saturating_add(WAR_TRUCE_DAYS.saturating_mul(TICKS_PER_DAY)));
    }
    if let Some(war) = war_state_mut(save, rival_id) {
        war.truce_cooldown_until_tick = Some(cooldown_tick);
        if accepted {
            war.truce_until_tick = truce_until;
        }
    }
    let result_text = if accepted {
        format!(
            "{} accepted the truce. {} paid. Raids and attacks stop for {} days.",
            ai.name,
            format_cents(WAR_TRUCE_GIFT_CENTS),
            WAR_TRUCE_DAYS
        )
    } else {
        format!(
            "{} refused the truce. No gift was paid. You can offer again in {} days.",
            ai.name, WAR_TRUCE_COOLDOWN_DAYS
        )
    };
    let reason = format!("{result_text} {acceptance_reason}");
    if accepted {
        crate::world::adjust_respect(save, 3);
    }
    let cost_label = if accepted {
        paid_label(gift_paid)
    } else {
        "No cash moved".to_owned()
    };
    save.war_history.push(WarRecordSave {
        rival_id: rival_id.to_owned(),
        rival_name: ai.name.clone(),
        district_id: String::new(),
        district_name: String::new(),
        at_tick: tick,
        attacker: "player".to_owned(),
        kind: "truce".to_owned(),
        outcome: if accepted { "accepted" } else { "rejected" }.to_owned(),
        attack_score: player_power,
        defense_score: rival_power,
        cost_cents: gift_paid,
        cost_label,
        reason: reason.clone(),
    });
    push_activity(
        save,
        tick,
        "territory",
        "handshake",
        if accepted { "green" } else { "neutral" },
        if accepted {
            "Truce accepted"
        } else {
            "Truce refused"
        },
        &reason,
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("truce-{tick}-{rival_id}"),
        "territory",
        &format!(
            "Truce {}: {}",
            if accepted { "accepted" } else { "refused" },
            ai.name
        ),
    )?;
    let truce_days_left = days_until(truce_until.unwrap_or(0), tick);
    let cooldown_days_left = days_until(cooldown_tick, tick);
    Ok(OfferTruceNotice {
        action: "truce".to_owned(),
        rival_id: rival_id.to_owned(),
        rival_name: ai.name.clone(),
        accepted,
        title: if accepted {
            "Truce accepted".to_owned()
        } else {
            "Truce refused".to_owned()
        },
        message: reason.clone(),
        reason,
        gift_cents: gift_paid,
        gift_display: format_cents(WAR_TRUCE_GIFT_CENTS),
        truce_days_left,
        truce_until_tick: truce_until,
        cooldown_days_left,
        state_hash: String::new(),
    })
}

/// Demand a tribute payment from a rival. The rival accepts or refuses from
/// its cash pool, temperament and relative strength. The demand has a cooldown.
pub fn demand_tribute(
    data_dir: &Path,
    request: &DemandTributeRequest,
) -> Result<DemandTributeResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let rival_id = request.rival_id.trim().to_owned();
    let notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        demand_tribute_inner(conn, &mut loaded_ref.save, &rival_id)?
    };
    let mut notice = notice;
    notice.state_hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    let dashboard = build_dashboard(&loaded);
    Ok(DemandTributeResult {
        notice,
        dashboard: Box::new(dashboard),
    })
}

fn demand_tribute_inner(
    conn: &Connection,
    save: &mut WorldSave,
    rival_id: &str,
) -> Result<DemandTributeNotice, AppError> {
    let pack = seed_pack();
    let ai = save
        .ai_organizations
        .iter()
        .find(|ai| ai.id == rival_id)
        .cloned()
        .ok_or_else(|| WorldError::Plain(format!("Unknown rival: {rival_id}.")))?;
    let Some(war) = war_state_for(save, rival_id).cloned() else {
        return Err(WorldError::Plain(format!("Unknown rival: {rival_id}.")).into());
    };
    let tick = save.tick;
    if war
        .tribute_cooldown_until_tick
        .is_some_and(|until| until > tick)
    {
        let left = days_until(war.tribute_cooldown_until_tick.unwrap_or(0), tick);
        return Err(WorldError::Plain(format!(
            "You demanded tribute from {} recently. You can demand again in {} {}.",
            ai.name,
            left,
            plural_days(left)
        ))
        .into());
    }
    let temperament = temperament_for(&pack, &ai);
    let (accepted, acceptance_reason) = tribute_acceptance(save, &ai, temperament);
    let player_power = player_power_base(save);
    let rival_power = rival_power_base(save, &ai);
    let cooldown_tick =
        tick.saturating_add(WAR_TRIBUTE_COOLDOWN_DAYS.saturating_mul(TICKS_PER_DAY));
    let mut paid = 0i64;
    if accepted {
        let account = format!("org:{rival_id}");
        let wallet = save.character.cash_account.clone();
        let balance = balance_or_zero(&save.ledger, &account);
        let pay = balance.min(WAR_TRIBUTE_CENTS);
        if pay > 0 {
            ensure_sink(&mut save.ledger, conn)?;
            let tx_id = format!("tribute-{tick}-{rival_id}");
            let memo = format!("Tribute from {}", ai.name);
            post_transfer(
                &mut save.ledger,
                conn,
                &TransferRequest {
                    tx_id: &tx_id,
                    key: &tx_id,
                    from: &account,
                    to: &wallet,
                    cents: pay,
                    kind: "tribute",
                    memo: &memo,
                    tick,
                    created_utc_ms: tick.saturating_mul(TICK_MS),
                    actor_id: &save.character.id,
                },
            )?;
            paid = pay;
        }
    }
    if let Some(war) = war_state_mut(save, rival_id) {
        war.tribute_cooldown_until_tick = Some(cooldown_tick);
    }
    let accepted = accepted && paid == WAR_TRIBUTE_CENTS;
    let result_text = if accepted {
        format!("{} paid {} in tribute.", ai.name, format_cents(paid))
    } else {
        format!(
            "{} refused the tribute demand. No cash moved. You can demand again in {} days.",
            ai.name, WAR_TRIBUTE_COOLDOWN_DAYS
        )
    };
    let reason = format!("{result_text} {acceptance_reason}");
    let cost_label = if accepted {
        received_label(paid)
    } else {
        "No cash moved".to_owned()
    };
    save.war_history.push(WarRecordSave {
        rival_id: rival_id.to_owned(),
        rival_name: ai.name.clone(),
        district_id: String::new(),
        district_name: String::new(),
        at_tick: tick,
        attacker: "player".to_owned(),
        kind: "tribute".to_owned(),
        outcome: if accepted { "accepted" } else { "rejected" }.to_owned(),
        attack_score: player_power,
        defense_score: rival_power,
        cost_cents: if accepted { paid } else { 0 },
        cost_label,
        reason: reason.clone(),
    });
    push_activity(
        save,
        tick,
        "territory",
        "coins",
        if accepted { "gold" } else { "neutral" },
        if accepted {
            "Tribute paid"
        } else {
            "Tribute refused"
        },
        &reason,
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("tribute-{tick}-{rival_id}"),
        "territory",
        &format!(
            "Tribute {}: {}",
            if accepted { "paid" } else { "refused" },
            ai.name
        ),
    )?;
    Ok(DemandTributeNotice {
        action: "tribute".to_owned(),
        rival_id: rival_id.to_owned(),
        rival_name: ai.name.clone(),
        accepted,
        title: if accepted {
            "Tribute paid".to_owned()
        } else {
            "Tribute refused".to_owned()
        },
        message: reason.clone(),
        reason,
        amount_cents: if accepted { paid } else { 0 },
        amount_display: format_cents(WAR_TRIBUTE_CENTS),
        cooldown_days_left: days_until(cooldown_tick, tick),
        state_hash: String::new(),
    })
}
