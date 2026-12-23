//! Properties: the property market, buying through the ledger, and the owned
//! property list. Daily income is posted by the tick pipeline into the
//! property holding account and collected through `collect_income`.

use std::path::Path;

use me_content::kinds::{ContentPack, PropertyDef};
use me_content::seed_pack;
use me_core::property::PropertyClass;
use me_core::ranks::CriminalRank;
use me_store::repo::assets::{NewProperty, insert_property};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::businesses::{PropertyManageView, owned_lists};
use crate::jobs::{DistrictOptionView, RequirementView};
use crate::ledger_ops::{
    TransferRequest, balance_or_zero, ensure_pending, persist_world, post_transfer,
    property_pending_account, push_activity, push_notification,
};
use crate::proof::AppError;
use crate::world::{
    CITY_ACCOUNT, CITY_ID, DashboardView, LoadInfo, LoadedWorld, PropertySave, WorldError,
    WorldSave, build_dashboard, format_cents, load_and_advance, rank_display,
};

// ---------------------------------------------------------------------------
// DTOs
// ---------------------------------------------------------------------------

/// What the Properties screen needs in one call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[allow(clippy::large_enum_variant)]
pub enum PropertiesScreen {
    /// No world exists yet; the front end shows the creation screen.
    NeedsWorld,
    /// Live world data, the market list and the owned properties.
    Ready {
        dashboard: Box<DashboardView>,
        load: LoadInfo,
        market: Vec<PropertyListingView>,
        owned: Vec<PropertyManageView>,
        summary: String,
        #[serde(rename = "totalPendingDisplay")]
        total_pending_display: String,
        market_summary: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyListingView {
    pub def_id: String,
    pub name: String,
    pub description: String,
    pub class_label: String,
    pub price_cents: i64,
    pub price_display: String,
    pub income_per_day_cents: i64,
    pub income_per_day_display: String,
    pub income_per_hour_display: String,
    pub pays_income: bool,
    pub district_types_label: String,
    pub districts: Vec<DistrictOptionView>,
    pub requirements: Vec<RequirementView>,
    pub available: bool,
    pub unavailable_reason: Option<String>,
    pub owned_count: u32,
    pub buy_label: String,
}

/// Request body for `buy_property`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuyPropertyRequest {
    pub property_def_id: String,
    /// Optional district choice; the engine picks a valid default when absent.
    #[serde(default)]
    pub district_id: Option<String>,
}

/// What one purchase did, plus the fresh screen state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuyPropertyResult {
    pub notice: PropertyPurchaseNotice,
    pub screen: PropertiesScreen,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyPurchaseNotice {
    pub property_id: String,
    pub def_id: String,
    pub name: String,
    pub district_name: String,
    pub title: String,
    pub message: String,
    pub price_cents: i64,
    pub price_display: String,
    pub income_per_day_display: String,
    pub ledger_tx_id: String,
    pub ledger_memo: String,
    pub state_hash: String,
}

// ---------------------------------------------------------------------------
// Screen read model
// ---------------------------------------------------------------------------

/// One call for the Properties screen.
pub fn get_properties_screen(data_dir: &Path) -> Result<PropertiesScreen, AppError> {
    let Some(loaded) = load_and_advance(data_dir)? else {
        return Ok(PropertiesScreen::NeedsWorld);
    };
    Ok(ready_screen(&loaded))
}

fn ready_screen(loaded: &LoadedWorld) -> PropertiesScreen {
    let view = build_dashboard(loaded);
    let (_, owned, _, total_pending) = owned_lists(&loaded.save, &view);
    let market = build_market(&loaded.save);
    let open = market.iter().filter(|listing| listing.available).count();
    let total = market.len();
    let summary = if owned.is_empty() {
        "You do not own a property yet. Buy one from the market below.".to_owned()
    } else {
        format!(
            "{} {} · {} waiting to collect.",
            owned.len(),
            if owned.len() == 1 {
                "property"
            } else {
                "properties"
            },
            format_cents(total_pending)
        )
    };
    let market_summary = format!("{open} of {total} properties are open to you right now.");
    PropertiesScreen::Ready {
        dashboard: Box::new(view),
        load: loaded.load.clone(),
        market,
        owned,
        summary,
        total_pending_display: format_cents(total_pending),
        market_summary,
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

fn district_type_label(district_type: me_content::kinds::DistrictType) -> String {
    format!("{district_type:?}")
}

/// Districts in the character's city where `def` may be bought.
pub(crate) fn allowed_districts(
    save: &WorldSave,
    pack: &ContentPack,
    def: &PropertyDef,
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

fn build_market(save: &WorldSave) -> Vec<PropertyListingView> {
    let pack = seed_pack();
    let rank = CriminalRank::from_xp(save.character.xp);
    let cash = balance_or_zero(&save.ledger, &save.character.cash_account);
    let mut market: Vec<PropertyListingView> = Vec::new();
    for def in &pack.properties {
        let mut requirements: Vec<RequirementView> = Vec::new();
        let rank_ok = rank.at_least(def.min_rank);
        requirements.push(RequirementView {
            key: "rank".to_owned(),
            label: if rank_ok {
                format!("Rank: {} or higher", rank_display(def.min_rank))
            } else {
                format!(
                    "Rank: needs {} — earn XP from jobs on the Start a Job screen (you are {})",
                    rank_display(def.min_rank),
                    rank_display(rank)
                )
            },
            met: rank_ok,
        });
        let (districts, selected) = allowed_districts(save, &pack, def, None);
        let district_names: Vec<String> = districts.iter().map(|d| d.name.clone()).collect();
        let district_ok = selected.is_some();
        let types: Vec<String> = def
            .district_types
            .iter()
            .map(|t| district_type_label(*t))
            .collect();
        let district_label = if def.district_types.is_empty() {
            if district_ok {
                format!("District: any · {}", district_names.join(", "))
            } else {
                "District: no district available in this city".to_owned()
            }
        } else if district_ok {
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
        };
        requirements.push(RequirementView {
            key: "district".to_owned(),
            label: district_label,
            met: district_ok,
        });
        let cash_ok = cash >= def.purchase_cost_cents;
        requirements.push(RequirementView {
            key: "cash".to_owned(),
            label: if cash_ok {
                format!("Price: {}", format_cents(def.purchase_cost_cents))
            } else {
                format!(
                    "Price: {} — you have {}. Collect income or do jobs first",
                    format_cents(def.purchase_cost_cents),
                    format_cents(cash)
                )
            },
            met: cash_ok,
        });
        let available = rank_ok && district_ok && cash_ok;
        let unavailable_reason = if available {
            None
        } else {
            requirements
                .iter()
                .find(|r| !r.met)
                .map(|r| r.label.clone())
        };
        let owned_count = u32::try_from(
            save.properties
                .iter()
                .filter(|property| property.def_id == def.id)
                .count(),
        )
        .unwrap_or(0);
        let pays_income = def.income_cents_per_day > 0;
        let income_display = if pays_income {
            format!("{}/day", format_cents(def.income_cents_per_day))
        } else {
            "No income".to_owned()
        };
        let income_hour = if pays_income {
            crate::world::format_cents_per_hour((def.income_cents_per_day + 12) / 24)
        } else {
            "—".to_owned()
        };
        market.push(PropertyListingView {
            def_id: def.id.clone(),
            name: def.name.clone(),
            description: def.description.clone(),
            class_label: class_label(def.class).to_owned(),
            price_cents: def.purchase_cost_cents,
            price_display: format_cents(def.purchase_cost_cents),
            income_per_day_cents: def.income_cents_per_day,
            income_per_day_display: income_display,
            income_per_hour_display: income_hour,
            pays_income,
            district_types_label: if types.is_empty() {
                "Any district".to_owned()
            } else {
                types.join(" / ")
            },
            districts,
            requirements,
            available,
            unavailable_reason,
            owned_count,
            buy_label: format!("Buy for {}", format_cents(def.purchase_cost_cents)),
        });
    }
    market.sort_by_key(|listing| !listing.available);
    market
}

// ---------------------------------------------------------------------------
// Buy
// ---------------------------------------------------------------------------

/// Buy one property: validate the rules, post the ledger entry, record the
/// property and persist the world. Returns the real notice and fresh screen.
pub fn buy_property(
    data_dir: &Path,
    request: &BuyPropertyRequest,
) -> Result<BuyPropertyResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let notice = {
        let loaded_ref = &mut loaded;
        let conn = loaded_ref.store.connection()?;
        buy_inner(
            conn,
            &mut loaded_ref.save,
            request.property_def_id.trim(),
            request.district_id.as_deref(),
        )?
    };
    let mut notice = notice;
    let hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    notice.state_hash = hash;
    let screen = ready_screen(&loaded);
    Ok(BuyPropertyResult { notice, screen })
}

fn buy_inner(
    conn: &Connection,
    save: &mut WorldSave,
    def_id: &str,
    requested_district: Option<&str>,
) -> Result<PropertyPurchaseNotice, AppError> {
    let pack = seed_pack();
    let def = pack
        .properties
        .iter()
        .find(|property| property.id == def_id)
        .ok_or_else(|| WorldError::Plain(format!("Unknown property: {def_id}.")))?;
    let rank = CriminalRank::from_xp(save.character.xp);
    if !rank.at_least(def.min_rank) {
        return Err(WorldError::Plain(format!(
            "{} needs {} rank. You are {}. Earn XP from jobs on the Start a Job screen.",
            def.name,
            rank_display(def.min_rank),
            rank_display(rank)
        ))
        .into());
    }
    let (districts, selected) = allowed_districts(save, &pack, def, requested_district);
    let Some(district_id) = selected else {
        let reason = if requested_district.is_some() {
            "That district is not valid for this property.".to_owned()
        } else {
            format!(
                "No district in this city allows {}. It needs {}.",
                def.name,
                def.district_types
                    .iter()
                    .map(|t| district_type_label(*t))
                    .collect::<Vec<_>>()
                    .join(" / ")
            )
        };
        return Err(WorldError::Plain(reason).into());
    };
    let district_name = districts
        .iter()
        .find(|d| d.id == district_id)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| district_id.clone());

    let wallet = save.character.cash_account.clone();
    let cash_before = balance_or_zero(&save.ledger, &wallet);
    if cash_before < def.purchase_cost_cents {
        return Err(WorldError::Plain(format!(
            "{} costs {}. You have {}. Collect income or do jobs first.",
            def.name,
            format_cents(def.purchase_cost_cents),
            format_cents(cash_before)
        ))
        .into());
    }

    let tick = save.tick;
    let now_ms = save.now_ms;
    let counter = save.property_counter.saturating_add(1);
    save.property_counter = counter;
    let property_id = format!("prop-{counter}");
    let tx_id = format!("property-{counter}-buy");
    let memo = format!("Property purchase: {}", def.name);
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: &wallet,
            to: CITY_ACCOUNT,
            cents: def.purchase_cost_cents,
            kind: "property_purchase",
            memo: &memo,
            tick,
            created_utc_ms: now_ms,
            actor_id: &save.character.id,
        },
    )?;
    let pending = property_pending_account(&property_id);
    ensure_pending(&mut save.ledger, conn, &pending)?;
    save.properties.push(PropertySave {
        id: property_id.clone(),
        def_id: def.id.clone(),
        name: def.name.clone(),
        owner_type: "character".to_owned(),
        owner_id: save.character.id.clone(),
        district_id: district_id.clone(),
        status: "owned".to_owned(),
        purchase_cents: def.purchase_cost_cents,
    });
    insert_property(
        conn,
        &NewProperty {
            id: property_id.clone(),
            property_def_id: def.id.clone(),
            owner_type: "character".to_owned(),
            owner_id: save.character.id.clone(),
            city_id: CITY_ID.to_owned(),
            district_id: district_id.clone(),
            name: def.name.clone(),
            purchase_cents: def.purchase_cost_cents,
            created_tick: i64::try_from(tick).unwrap_or(i64::MAX),
        },
    )?;

    let price_display = format_cents(def.purchase_cost_cents);
    let income_display = if def.income_cents_per_day > 0 {
        format!("{}/day", format_cents(def.income_cents_per_day))
    } else {
        "No income".to_owned()
    };
    push_activity(
        save,
        tick,
        "property",
        "home",
        "gold",
        "Property bought",
        &format!(
            "{} in {} for {}.{}",
            def.name,
            district_name,
            price_display,
            if def.income_cents_per_day > 0 {
                format!(" It pays {} at each day boundary.", income_display)
            } else {
                String::new()
            }
        ),
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("property-{property_id}"),
        "property",
        &format!("Property bought: {}", def.name),
    )?;

    Ok(PropertyPurchaseNotice {
        property_id,
        def_id: def.id.clone(),
        name: def.name.clone(),
        district_name: district_name.clone(),
        title: format!("Bought {}", def.name),
        message: format!(
            "{} in {} is yours for {}.{}{}",
            def.name,
            district_name,
            price_display,
            if def.income_cents_per_day > 0 {
                format!(
                    " It pays {} at each day boundary; collect it on Manage Business.",
                    income_display
                )
            } else {
                " This property does not pay income.".to_owned()
            },
            " It is also listed on Manage Business."
        ),
        price_cents: def.purchase_cost_cents,
        price_display,
        income_per_day_display: income_display,
        ledger_tx_id: tx_id,
        ledger_memo: memo,
        state_hash: String::new(),
    })
}
