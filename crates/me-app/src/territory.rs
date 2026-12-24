//! Territory claims and the district detail read model.
//!
//! A claim pays the district claim cost from the wallet to the city account
//! through the ledger, sets the controller to the player crew, raises the
//! district control share to 100%, records the change in the save history and
//! logs the action in the world activity feed.

use std::path::Path;

use me_content::kinds::{DistrictDef, DistrictType, Industry};
use me_content::seed_pack;
use me_core::property::PropertyClass;
use me_store::repo::assets::{DistrictRow, upsert_district};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::ledger_ops::{
    TransferRequest, balance_or_zero, persist_world, post_transfer, push_activity,
    push_notification,
};
use crate::proof::AppError;
use crate::world::{
    CITY_ACCOUNT, DashboardView, DistrictHistorySave, DistrictView, GuardOfficerView, LoadedWorld,
    RivalView, WorldError, WorldSave, build_dashboard, business_net_with_roles, claim_block_reason,
    district_opportunity_with_adjacency, format_ago, format_cents, load_and_advance, rank_display,
    role_counts_for,
};

// ---------------------------------------------------------------------------
// Claim DTOs
// ---------------------------------------------------------------------------

/// Request body for `claim_district`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimDistrictRequest {
    pub district_id: String,
}

/// Result notice of a successful claim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimDistrictNotice {
    /// Always `claim`.
    pub action: String,
    pub district_id: String,
    pub district_name: String,
    pub title: String,
    pub message: String,
    pub cost_cents: i64,
    pub cost_display: String,
    pub ledger_tx_id: String,
    pub ledger_memo: String,
    pub state_hash: String,
}

/// Claim result: the notice and the fresh dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimDistrictResult {
    pub notice: ClaimDistrictNotice,
    pub dashboard: Box<DashboardView>,
}

// ---------------------------------------------------------------------------
// District detail DTOs
// ---------------------------------------------------------------------------

/// Request body for `district_detail`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictDetailRequest {
    pub district_id: String,
}

/// One business that may sit in the district.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictBusinessView {
    pub def_id: String,
    pub name: String,
    pub industry_label: String,
    pub min_rank_label: String,
    pub price_display: String,
    /// True when the player crew owns this business in this district.
    pub owned_here: bool,
}

/// One property that may sit in the district.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictPropertyView {
    pub def_id: String,
    pub name: String,
    pub class_label: String,
    pub price_display: String,
    pub income_display: String,
    /// True when the player crew owns this property in this district.
    pub owned_here: bool,
}

/// One recorded control change for the district.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictHistoryView {
    pub at_tick: u64,
    pub time_label: String,
    pub from_controller: String,
    pub to_controller: String,
    pub cost_display: String,
}

/// Everything the District detail screen needs in one call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictDetailView {
    pub district: DistrictView,
    pub businesses: Vec<DistrictBusinessView>,
    pub properties: Vec<DistrictPropertyView>,
    pub history: Vec<DistrictHistoryView>,
    pub history_summary: String,
    /// All rival crews with colour, holdings and stance.
    pub rivals: Vec<RivalView>,
    /// The rival crew that holds this district, when a rival holds it.
    pub controlling_rival: Option<RivalView>,
    /// Named guard officers posted in this district, in hire order.
    pub guard_officers: Vec<GuardOfficerView>,
    /// Short plain summary of the guard roster.
    pub guard_roster_summary: String,
}

// ---------------------------------------------------------------------------
// Read model
// ---------------------------------------------------------------------------

fn industry_label(industry: Industry) -> &'static str {
    match industry {
        Industry::Hospitality => "Hospitality",
        Industry::Nightlife => "Nightlife",
        Industry::Gambling => "Gambling",
        Industry::Logistics => "Logistics",
        Industry::Construction => "Construction",
        Industry::Retail => "Retail",
        Industry::Protection => "Protection",
        Industry::Contraband => "Contraband",
    }
}

fn class_label(class: PropertyClass) -> &'static str {
    match class {
        PropertyClass::Apartment => "Apartment",
        PropertyClass::House => "House",
        PropertyClass::Mansion => "Mansion",
        PropertyClass::Safehouse => "Safehouse",
        PropertyClass::Warehouse => "Warehouse",
        PropertyClass::Office => "Office",
        PropertyClass::Commercial => "Commercial",
        PropertyClass::Nightclub => "Nightclub",
        PropertyClass::Industrial => "Industrial",
    }
}

fn allows_district(district_types: &[DistrictType], district_type: DistrictType) -> bool {
    district_types.is_empty() || district_types.contains(&district_type)
}

fn owned_by_player(save: &WorldSave, owner_type: &str, owner_id: &str) -> bool {
    if owner_type == "character" {
        return owner_id == save.character.id;
    }
    owner_type == "org"
        && save
            .organization
            .as_ref()
            .is_some_and(|org| org.id == owner_id)
}

/// Build the District detail view from a loaded world. `district_id` must name
/// a district in the save.
pub(crate) fn detail_from_loaded(
    loaded: &LoadedWorld,
    district_id: &str,
) -> Result<DistrictDetailView, AppError> {
    let save = &loaded.save;
    let pack = seed_pack();
    let saved = save
        .districts
        .iter()
        .find(|d| d.district_id == district_id)
        .ok_or_else(|| WorldError::Plain(format!("Unknown district: {district_id}.")))?;
    let def = pack
        .districts
        .iter()
        .find(|d| d.id == saved.district_id)
        .ok_or_else(|| WorldError::Content(format!("district '{district_id}' is missing")))?;

    let dashboard = build_dashboard(loaded);
    let district = dashboard
        .territory
        .districts
        .iter()
        .find(|d| d.id == saved.district_id)
        .cloned()
        .ok_or_else(|| WorldError::Plain(format!("Unknown district: {district_id}.")))?;

    let businesses: Vec<DistrictBusinessView> = pack
        .businesses
        .iter()
        .filter(|business| allows_district(&business.district_types, def.district_type))
        .map(|business| DistrictBusinessView {
            def_id: business.id.clone(),
            name: business.name.clone(),
            industry_label: industry_label(business.industry).to_owned(),
            min_rank_label: rank_display(business.min_rank),
            price_display: format_cents(business.purchase_cost_cents),
            owned_here: save.businesses.iter().any(|b| {
                b.def_id == business.id
                    && b.district_id == saved.district_id
                    && owned_by_player(save, &b.owner_type, &b.owner_id)
            }),
        })
        .collect();

    let properties: Vec<DistrictPropertyView> = pack
        .properties
        .iter()
        .filter(|property| allows_district(&property.district_types, def.district_type))
        .map(|property| DistrictPropertyView {
            def_id: property.id.clone(),
            name: property.name.clone(),
            class_label: class_label(property.class).to_owned(),
            price_display: format_cents(property.purchase_cost_cents),
            income_display: if property.income_cents_per_day > 0 {
                format!("{}/day", format_cents(property.income_cents_per_day))
            } else {
                "No income".to_owned()
            },
            owned_here: save.properties.iter().any(|p| {
                p.def_id == property.id
                    && p.district_id == saved.district_id
                    && owned_by_player(save, &p.owner_type, &p.owner_id)
            }),
        })
        .collect();

    let now_tick = save.tick;
    let history: Vec<DistrictHistoryView> = save
        .district_history
        .iter()
        .rev()
        .filter(|entry| entry.district_id == saved.district_id)
        .map(|entry| DistrictHistoryView {
            at_tick: entry.at_tick,
            time_label: format_ago(now_tick, entry.at_tick),
            from_controller: entry.from_controller_name.clone(),
            to_controller: entry.to_controller_name.clone(),
            cost_display: format_cents(entry.cost_cents),
        })
        .collect();
    let history_summary = if history.is_empty() {
        "No control changes recorded yet.".to_owned()
    } else {
        format!(
            "{} control {} recorded.",
            history.len(),
            if history.len() == 1 {
                "change"
            } else {
                "changes"
            }
        )
    };

    let rivals = dashboard.territory.rivals.clone();
    let controlling_rival = if saved.controller_type == "ai" {
        saved
            .controller_org_id
            .as_deref()
            .and_then(|id| rivals.iter().find(|rival| rival.id == id).cloned())
    } else {
        None
    };

    let guard_officers = crate::rivals::guard_roster_views(save, &saved.district_id);
    let guard_roster_summary = if guard_officers.is_empty() {
        "No guard officers posted here.".to_owned()
    } else {
        let names: Vec<String> = guard_officers
            .iter()
            .map(|officer| format!("{} ({})", officer.name, officer.tier_label))
            .collect();
        format!(
            "{} guard {} posted: {}. Daily wages are paid from your wallet at each day boundary.",
            guard_officers.len(),
            if guard_officers.len() == 1 {
                "officer"
            } else {
                "officers"
            },
            names.join(", ")
        )
    };
    Ok(DistrictDetailView {
        district,
        businesses,
        properties,
        history,
        history_summary,
        rivals,
        controlling_rival,
        guard_officers,
        guard_roster_summary,
    })
}

/// One call for the District detail screen.
pub fn get_district_detail(
    data_dir: &Path,
    request: &DistrictDetailRequest,
) -> Result<DistrictDetailView, AppError> {
    let Some(loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    detail_from_loaded(&loaded, request.district_id.trim())
}

// ---------------------------------------------------------------------------
// Claim action
// ---------------------------------------------------------------------------

/// Claim one district for the player crew: check every guard, pay the claim
/// cost through the ledger, move control to the crew, record the history entry
/// and persist the world.
pub fn claim_district(
    data_dir: &Path,
    request: &ClaimDistrictRequest,
) -> Result<ClaimDistrictResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let district_id = request.district_id.trim().to_owned();
    let notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        claim_inner(conn, &mut loaded_ref.save, &district_id)?
    };
    let mut notice = notice;
    notice.state_hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    let dashboard = build_dashboard(&loaded);
    Ok(ClaimDistrictResult {
        notice,
        dashboard: Box::new(dashboard),
    })
}

pub(crate) fn claim_inner(
    conn: &Connection,
    save: &mut WorldSave,
    district_id: &str,
) -> Result<ClaimDistrictNotice, AppError> {
    let pack = seed_pack();
    let def: &DistrictDef = pack
        .districts
        .iter()
        .find(|def| def.id == district_id)
        .ok_or_else(|| WorldError::Plain(format!("Unknown district: {district_id}.")))?;
    let index = save
        .districts
        .iter()
        .position(|d| d.district_id == district_id)
        .ok_or_else(|| WorldError::Plain(format!("Unknown district: {district_id}.")))?;
    let wallet = save.character.cash_account.clone();
    let cash_before = balance_or_zero(&save.ledger, &wallet);
    if let Some(reason) = claim_block_reason(save, def, &save.districts[index], cash_before) {
        return Err(WorldError::Plain(reason).into());
    }

    let tick = save.tick;
    let now_ms = save.now_ms;
    let tx_id = format!("district-claim-{tick}-{district_id}");
    let memo = format!("District claim: {}", def.name);
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: &wallet,
            to: CITY_ACCOUNT,
            cents: def.claim_cost_cents,
            kind: "district_claim",
            memo: &memo,
            tick,
            created_utc_ms: now_ms,
            actor_id: &save.character.id,
        },
    )?;

    let (org_id, org_name) = match &save.organization {
        Some(org) => (org.id.clone(), org.name.clone()),
        None => (save.character.id.clone(), save.character.name.clone()),
    };
    let from_controller = save.districts[index].controller_name.clone();
    let previous_rival_id = if save.districts[index].controller_type == "ai" {
        save.districts[index].controller_org_id.clone()
    } else {
        None
    };
    save.districts[index].controller_type = "org".to_owned();
    save.districts[index].controller_org_id = Some(org_id.clone());
    save.districts[index].controller_name = org_name.clone();
    save.districts[index].control_bps = me_core::territory::CONTROL_FULL_BPS;
    save.last_claim_tick = Some(tick);
    crate::rivals::record_player_claim(save, tick, previous_rival_id.as_deref(), &def.adjacent);
    crate::rivals::sync_rival_holdings(save);

    // Refresh stored daily income so businesses in newly adjacent districts
    // show and earn the live opportunity bonus.
    for index in 0..save.businesses.len() {
        let business = save.businesses[index].clone();
        let Some(business_def) = pack.businesses.iter().find(|d| d.id == business.def_id) else {
            continue;
        };
        let counts = role_counts_for(save, &business, business_def);
        let opportunity = district_opportunity_with_adjacency(&pack, save, &business.district_id);
        save.businesses[index].net_cents_per_day =
            business_net_with_roles(business_def, business.tier, &counts, opportunity)?;
    }

    let first_takeover = save.district_history.is_empty();
    save.district_history.push(DistrictHistorySave {
        district_id: district_id.to_owned(),
        at_tick: tick,
        from_controller_name: from_controller,
        to_controller_name: org_name.clone(),
        cost_cents: def.claim_cost_cents,
    });
    crate::world::adjust_respect(save, 10);
    if first_takeover {
        crate::world::award_tokens(save, 5);
    }
    upsert_district(
        conn,
        &DistrictRow {
            district_id: district_id.to_owned(),
            city_id: save.districts[index].city_id.clone(),
            owner_org_id: Some(org_id),
            controller_type: "org".to_owned(),
            control_bps: i64::from(me_core::territory::CONTROL_FULL_BPS),
            unrest_bps: 0,
            security_bps: i64::from(def.security_bps),
            tax_bps: 0,
            last_updated_tick: i64::try_from(tick).unwrap_or(i64::MAX),
        },
    )?;

    let cost_display = format_cents(def.claim_cost_cents);
    push_activity(
        save,
        tick,
        "territory",
        "map-pin",
        "crimson",
        "District claimed",
        &format!(
            "{} is now under {}'s control for {}. Control share is 100%.",
            def.name, org_name, cost_display
        ),
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("claim-{tick}-{district_id}"),
        "territory",
        &format!("District claimed: {}", def.name),
    )?;

    let message = format!(
        "{} is now under your crew's control for {}. The claim is paid from your wallet through the ledger.",
        def.name, cost_display
    );
    Ok(ClaimDistrictNotice {
        action: "claim".to_owned(),
        district_id: district_id.to_owned(),
        district_name: def.name.clone(),
        title: "District claimed".to_owned(),
        message,
        cost_cents: def.claim_cost_cents,
        cost_display,
        ledger_tx_id: tx_id,
        ledger_memo: memo,
        state_hash: String::new(),
    })
}
