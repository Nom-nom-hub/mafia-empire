//! Rival organizations: read model, daily claim decision and the press action.
//!
//! The roster, crest colours, temperaments, starting cash and preferred
//! district types come from `me-content`. This module applies the pure rules
//! from `me-core::rivals` at day boundaries and records every rival claim in
//! the ledger, district history, tick log and notification list.

use std::path::Path;

use me_content::kinds::{AiOrgTemplateDef, ContentPack, DistrictType};
use me_content::seed_pack;
use me_core::rivals::{
    CLAIM_SCORE_BORDERS_OWN, CLAIM_SCORE_MAX_EXTRA_BORDERS, CLAIM_SCORE_PER_EXTRA_BORDER,
    CLAIM_SCORE_PLAYER_TARGET, CLAIM_SCORE_PREFERRED_TYPE, CLAIM_SCORE_PRESSED_PLAYER_TARGET,
    RIVAL_PRESS_DAYS, RIVAL_STANCE_WINDOW_TICKS, RivalStance, RivalTemperament, claim_cadence_days,
    days_until, recent_claim_count, stance_for,
};
use me_core::rng::{RngDomain, RngStream};
use me_core::territory::CONTROL_FULL_BPS;
use me_core::time::{TICK_MS, TICKS_PER_DAY, Tick, day_of};
use me_store::repo::assets::{DistrictRow, upsert_district};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::ledger_ops::{
    TransferRequest, balance_or_zero, persist_world, post_transfer, push_activity,
    push_notification,
};
use crate::proof::AppError;
use crate::world::{
    AiOrganizationSave, CITY_ACCOUNT, DashboardView, DistrictHistorySave, RivalStateSave,
    RivalView, WorldError, WorldSave, build_dashboard, business_net_with_roles,
    district_opportunity_with_adjacency, district_type_label, format_cents, load_and_advance,
    role_counts_for,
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
    let counts: Vec<(String, u32, i64)> = save
        .ai_organizations
        .iter()
        .map(|ai| {
            (
                ai.id.clone(),
                u32::try_from(owned_district_ids(save, &ai.id).len()).unwrap_or(u32::MAX),
                treasury_for(save, ai),
            )
        })
        .collect();
    for ai in &mut save.ai_organizations {
        if let Some((_, count, treasury)) = counts.iter().find(|(id, _, _)| *id == ai.id) {
            ai.districts_controlled = *count;
            ai.treasury_cents = *treasury;
        }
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
    refresh_stances(save);
    sync_rival_holdings(save);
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
            "Pressed: hostile for {} more {}. They claim every day and target your districts first.",
            pressed_days,
            plural_days(pressed_days)
        );
    }
    match stance {
        RivalStance::Neutral => format!(
            "Neutral: no recent claims against {rival_name}. They claim at their normal rate."
        ),
        RivalStance::Wary => {
            "Wary: your crew made 1 recent claim against or beside their land.".to_owned()
        }
        RivalStance::Hostile => {
            if pressed_days > 0 {
                format!(
                    "Hostile: pressed for {} more {} and {} recent {} by your crew against or beside their land.",
                    pressed_days,
                    plural_days(pressed_days),
                    recent,
                    if recent == 1 { "claim" } else { "claims" }
                )
            } else {
                format!(
                    "Hostile: {recent} recent {} by your crew against or beside their land.",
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
            }
        })
        .collect()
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

/// Run the rival decision for one day boundary. At most one rival claims per
/// day and no rival may take the player's last district. Deterministic from
/// the world seed and tick.
pub(crate) fn run_rival_day(
    conn: &Connection,
    save: &mut WorldSave,
    tick: u64,
) -> Result<bool, AppError> {
    let pack = seed_pack();
    refresh_stances(save);
    let day = day_of(Tick::from_ticks(tick));
    if save
        .last_rival_claim_tick
        .is_some_and(|last| day_of(Tick::from_ticks(last)) == day)
    {
        return Ok(false);
    }
    let player_districts = save
        .districts
        .iter()
        .filter(|district| district.controller_type == "org")
        .count();
    let mut candidates: Vec<Candidate> = Vec::new();
    for rival_index in 0..save.ai_organizations.len() {
        let ai = &save.ai_organizations[rival_index];
        let state = state_for(save, &ai.id);
        let pressed = state
            .and_then(|state| state.pressed_until_tick)
            .is_some_and(|until| until > tick);
        let temperament = temperament_for(&pack, ai);
        let cadence = claim_cadence_days(temperament, pressed);
        if !pressed && !day.is_multiple_of(cadence) {
            continue;
        }
        if let Some(candidate) = best_candidate(&pack, save, rival_index, tick, player_districts) {
            candidates.push(candidate);
        }
    }
    if candidates.is_empty() {
        return Ok(false);
    }
    let pressed: Vec<&Candidate> = candidates.iter().filter(|c| c.pressed).collect();
    let pool: Vec<&Candidate> = if pressed.is_empty() {
        candidates.iter().collect()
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
    let Some(chosen) = pool.get(pick) else {
        return Ok(false);
    };
    let chosen = **chosen;
    apply_rival_claim(conn, save, &pack, chosen, tick)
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
        "{} is pressed. They are hostile and will claim every day for {} days, targeting your districts first. Your last district is still safe.",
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
            "You pressed {}. They claim every day for {} days and target your districts first.",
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
