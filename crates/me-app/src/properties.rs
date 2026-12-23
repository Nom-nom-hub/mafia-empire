//! Properties: the property market, buying through the ledger, and the owned
//! property list. Daily income is posted by the tick pipeline into the
//! property holding account and collected through `collect_income`.

use std::path::Path;

use me_content::kinds::{ContentPack, PropertyDef};
use me_content::seed_pack;
use me_core::property::PropertyClass;
use me_core::ranks::CriminalRank;
use me_core::time::TICKS_PER_DAY;
use me_store::repo::assets::{NewProperty, delete_property, insert_property};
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
    CITY_ACCOUNT, CITY_ID, DashboardView, LoadInfo, LoadedWorld, PropertyLeaseSave, PropertySave,
    WorldError, WorldSave, build_dashboard, format_cents, format_duration, load_and_advance,
};

/// Share of the purchase price paid back when a property is sold.
pub const PROPERTY_RESALE_PERCENT: i64 = 75;
/// Length of one property lease contract, in days.
pub const LEASE_DAYS: u64 = 7;

/// Engine fair value paid back for a property sale.
pub(crate) fn property_sale_value(purchase_cents: i64) -> i64 {
    purchase_cents.saturating_mul(PROPERTY_RESALE_PERCENT) / 100
}

/// Rent per day for a leased property: its daily income when it has one, or
/// 1% of the purchase price per day for a no-income asset.
pub(crate) fn property_lease_rent(def: &PropertyDef) -> i64 {
    def.income_cents_per_day.max(def.purchase_cost_cents / 100)
}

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

/// Request body for `sell_property`, `lease_property` and `end_property_lease`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyActionRequest {
    pub property_id: String,
}

/// Plain result of one property action, with the ledger posting when money moved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyActionNotice {
    /// `sell`, `lease` or `end_lease`.
    pub action: String,
    pub property_id: String,
    pub title: String,
    pub message: String,
    pub amount_display: Option<String>,
    pub ledger_tx_id: Option<String>,
    pub ledger_memo: Option<String>,
    pub state_hash: String,
}

/// One property action result: the notice and the fresh screen state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyActionResult {
    pub notice: PropertyActionNotice,
    pub screen: PropertiesScreen,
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
            label: crate::wording::rank_requirement(def.min_rank, rank),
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
            label: crate::wording::cost_requirement("Price", def.purchase_cost_cents, cash),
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
            "{} can not be bought yet. {}",
            def.name,
            crate::wording::rank_requirement(def.min_rank, rank)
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
            "{} can not be bought yet. {}",
            def.name,
            crate::wording::cost_requirement("Price", def.purchase_cost_cents, cash_before)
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

// ---------------------------------------------------------------------------
// Sell and lease
// ---------------------------------------------------------------------------

fn run_property_action(
    data_dir: &Path,
    action: impl FnOnce(&Connection, &mut WorldSave) -> Result<PropertyActionNotice, AppError>,
) -> Result<PropertyActionResult, AppError> {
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
    Ok(PropertyActionResult { notice, screen })
}

fn property_owner_payer(save: &WorldSave, index: usize) -> Result<(String, String), AppError> {
    let property = &save.properties[index];
    let org_id = save.organization.as_ref().map(|org| org.id.clone());
    if property.owner_type == "character" && property.owner_id == save.character.id {
        Ok((save.character.cash_account.clone(), "wallet".to_owned()))
    } else if property.owner_type == "org" && Some(&property.owner_id) == org_id.as_ref() {
        Ok((
            format!("org:{}", property.owner_id),
            "crew treasury".to_owned(),
        ))
    } else {
        Err(WorldError::Plain(format!("{} belongs to someone else.", property.name)).into())
    }
}

/// Sell one owned property back to the city for its engine fair value. Pending
/// income is swept to the owner first. A leased property must end its lease.
pub fn sell_property(
    data_dir: &Path,
    request: &PropertyActionRequest,
) -> Result<PropertyActionResult, AppError> {
    let property_id = request.property_id.trim().to_owned();
    run_property_action(data_dir, move |conn, save| {
        sell_property_inner(conn, save, &property_id)
    })
}

fn sell_property_inner(
    conn: &Connection,
    save: &mut WorldSave,
    property_id: &str,
) -> Result<PropertyActionNotice, AppError> {
    let index = save
        .properties
        .iter()
        .position(|property| property.id == property_id)
        .ok_or_else(|| WorldError::Plain(format!("Property {property_id} was not found.")))?;
    let (payer, payer_label) = property_owner_payer(save, index)?;
    let property = save.properties[index].clone();
    let tick = save.tick;
    if let Some(lease) = save.property_leases.get(property_id)
        && lease.ends_tick > tick
    {
        let ticks_left = lease.ends_tick.saturating_sub(tick);
        let remaining = format_duration(ticks_left * 60);
        return Err(
            WorldError::Plain(crate::wording::property_leased_sell_error(
                &property.name,
                &remaining,
            ))
            .into(),
        );
    }
    let sale_cents = property_sale_value(property.purchase_cents);
    let city_balance = balance_or_zero(&save.ledger, CITY_ACCOUNT);
    if city_balance < sale_cents {
        return Err(WorldError::Plain(format!(
            "The city account can not cover the {} sale value for {} yet.",
            format_cents(sale_cents),
            property.name
        ))
        .into());
    }
    let now_ms = save.now_ms;
    let actor = save.character.id.clone();
    let pending_account = property_pending_account(property_id);
    let pending_cents = balance_or_zero(&save.ledger, &pending_account);
    if pending_cents > 0 {
        let pending_tx = format!("property-{property_id}-sell-pending");
        let pending_memo = format!("Property sale pending income: {}", property.name);
        post_transfer(
            &mut save.ledger,
            conn,
            &TransferRequest {
                tx_id: &pending_tx,
                key: &pending_tx,
                from: &pending_account,
                to: &payer,
                cents: pending_cents,
                kind: "property_sale_pending",
                memo: &pending_memo,
                tick,
                created_utc_ms: now_ms,
                actor_id: &actor,
            },
        )?;
    }
    let tx_id = format!("property-{property_id}-sell");
    let memo = format!("Property sale: {}", property.name);
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: CITY_ACCOUNT,
            to: &payer,
            cents: sale_cents,
            kind: "property_sale",
            memo: &memo,
            tick,
            created_utc_ms: now_ms,
            actor_id: &actor,
        },
    )?;
    save.properties.remove(index);
    save.property_leases.remove(property_id);
    delete_property(conn, property_id)?;
    let sale_display = format_cents(sale_cents);
    let pending_note = if pending_cents > 0 {
        format!(
            " Pending income of {} was paid out too.",
            format_cents(pending_cents)
        )
    } else {
        String::new()
    };
    push_activity(
        save,
        tick,
        "property",
        "home",
        "gold",
        "Property sold",
        &format!(
            "{} sold for {sale_display} into the {payer_label}.{pending_note}",
            property.name
        ),
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("property-sold-{property_id}"),
        "property",
        &format!("Property sold: {}", property.name),
    )?;
    Ok(PropertyActionNotice {
        action: "sell".to_owned(),
        property_id: property_id.to_owned(),
        title: format!("Sold {}", property.name),
        message: format!(
            "{} sold for {sale_display} into the {payer_label} through the city account.{pending_note}",
            property.name
        ),
        amount_display: Some(sale_display),
        ledger_tx_id: Some(tx_id),
        ledger_memo: Some(memo),
        state_hash: String::new(),
    })
}

/// Start a 7-day lease on one owned property. Rent posts to the property
/// holding account at each day boundary through the tick pipeline.
pub fn lease_property(
    data_dir: &Path,
    request: &PropertyActionRequest,
) -> Result<PropertyActionResult, AppError> {
    let property_id = request.property_id.trim().to_owned();
    run_property_action(data_dir, move |conn, save| {
        lease_property_inner(conn, save, &property_id)
    })
}

fn lease_property_inner(
    conn: &Connection,
    save: &mut WorldSave,
    property_id: &str,
) -> Result<PropertyActionNotice, AppError> {
    let pack = seed_pack();
    let index = save
        .properties
        .iter()
        .position(|property| property.id == property_id)
        .ok_or_else(|| WorldError::Plain(format!("Property {property_id} was not found.")))?;
    let _ = property_owner_payer(save, index)?;
    let property = save.properties[index].clone();
    let def = pack
        .properties
        .iter()
        .find(|def| def.id == property.def_id)
        .ok_or_else(|| WorldError::Plain(format!("Unknown property type: {}.", property.def_id)))?;
    let tick = save.tick;
    if let Some(lease) = save.property_leases.get(property_id)
        && lease.ends_tick > tick
    {
        let ticks_left = lease.ends_tick.saturating_sub(tick);
        let remaining = format_duration(ticks_left * 60);
        return Err(
            WorldError::Plain(crate::wording::property_already_leased_error(
                &property.name,
                &remaining,
            ))
            .into(),
        );
    }
    let rent_cents = property_lease_rent(def);
    let ends_tick = tick.saturating_add(LEASE_DAYS * TICKS_PER_DAY);
    save.property_leases.insert(
        property_id.to_owned(),
        PropertyLeaseSave {
            property_id: property_id.to_owned(),
            rent_cents_per_day: rent_cents,
            started_tick: tick,
            ends_tick,
        },
    );
    let rent_display = format!("{}/day", format_cents(rent_cents));
    push_activity(
        save,
        tick,
        "property",
        "home",
        "gold",
        "Property leased",
        &format!(
            "{} is leased out for {LEASE_DAYS} days at {rent_display}. Rent posts at each day boundary.",
            property.name
        ),
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("property-leased-{property_id}"),
        "property",
        &format!("Property leased: {}", property.name),
    )?;
    Ok(PropertyActionNotice {
        action: "lease".to_owned(),
        property_id: property_id.to_owned(),
        title: format!("Leased {}", property.name),
        message: format!(
            "{} is leased out for {LEASE_DAYS} days at {rent_display}. Rent posts to its holding account at each day boundary through the ledger; collect it on this screen or Manage Business.",
            property.name
        ),
        amount_display: Some(rent_display),
        ledger_tx_id: None,
        ledger_memo: None,
        state_hash: String::new(),
    })
}

/// End an active lease early. Rent stops from the next day boundary.
pub fn end_property_lease(
    data_dir: &Path,
    request: &PropertyActionRequest,
) -> Result<PropertyActionResult, AppError> {
    let property_id = request.property_id.trim().to_owned();
    run_property_action(data_dir, move |conn, save| {
        end_lease_inner(conn, save, &property_id)
    })
}

fn end_lease_inner(
    conn: &Connection,
    save: &mut WorldSave,
    property_id: &str,
) -> Result<PropertyActionNotice, AppError> {
    let index = save
        .properties
        .iter()
        .position(|property| property.id == property_id)
        .ok_or_else(|| WorldError::Plain(format!("Property {property_id} was not found.")))?;
    let _ = property_owner_payer(save, index)?;
    let property = save.properties[index].clone();
    let tick = save.tick;
    let Some(lease) = save.property_leases.get(property_id) else {
        return Err(WorldError::Plain(format!(
            "{} is not leased, so there is no lease to end.",
            property.name
        ))
        .into());
    };
    let active = lease.ends_tick > tick;
    save.property_leases.remove(property_id);
    if active {
        push_activity(
            save,
            tick,
            "property",
            "home",
            "neutral",
            "Property lease ended",
            &format!("The lease on {} ended early. Rent stops.", property.name),
        );
        push_notification(
            save,
            conn,
            tick,
            &format!("property-lease-ended-{property_id}"),
            "property",
            &format!("Lease ended: {}", property.name),
        )?;
    }
    Ok(PropertyActionNotice {
        action: "end_lease".to_owned(),
        property_id: property_id.to_owned(),
        title: format!("Lease ended for {}", property.name),
        message: if active {
            format!(
                "The lease on {} ended. Rent stops at the next day boundary and you can sell or lease it again.",
                property.name
            )
        } else {
            format!("The lease on {} had already ended.", property.name)
        },
        amount_display: None,
        ledger_tx_id: None,
        ledger_memo: None,
        state_hash: String::new(),
    })
}
