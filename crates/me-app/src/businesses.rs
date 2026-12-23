//! Manage Business: owned businesses and properties, real daily income and the
//! Collect action that moves pending income through the ledger.

use std::path::Path;

use me_content::seed_pack;
use me_core::time::{Tick, ticks_until_next_day};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::ledger_ops::{
    TransferRequest, balance_or_zero, business_pending_account, persist_world, post_transfer,
    property_pending_account, push_activity,
};
use crate::proof::AppError;
use crate::world::{
    DashboardView, LoadInfo, LoadedWorld, WorldError, WorldSave, build_dashboard, format_cents,
    format_duration, load_and_advance,
};

// ---------------------------------------------------------------------------
// DTOs
// ---------------------------------------------------------------------------

/// What the Manage Business screen needs in one call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[allow(clippy::large_enum_variant)]
pub enum BusinessesScreen {
    /// No world exists yet; the front end shows the creation screen.
    NeedsWorld,
    /// Live world data, the owned businesses and properties.
    Ready {
        dashboard: Box<DashboardView>,
        load: LoadInfo,
        businesses: Vec<BusinessManageView>,
        properties: Vec<PropertyManageView>,
        summary: String,
        #[serde(rename = "totalPendingDisplay")]
        total_pending_display: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BusinessManageView {
    pub id: String,
    pub def_id: String,
    pub name: String,
    pub description: String,
    pub district_name: String,
    pub owner_label: String,
    pub tier: u8,
    pub status: String,
    pub status_label: String,
    pub active: bool,
    pub thumbnail_id: String,
    pub income_per_day_cents: i64,
    pub income_per_day_display: String,
    pub income_per_hour_display: String,
    pub purchase_display: String,
    pub pending_cents: i64,
    pub pending_display: String,
    pub can_collect: bool,
    pub collect_label: String,
    pub destination_label: String,
    pub next_income_display: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyManageView {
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
    pub collect_label: String,
    pub destination_label: String,
    pub purchase_display: String,
}

/// Request body for `collect_income`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectIncomeRequest {
    /// `business` or `property`.
    pub target_kind: String,
    pub target_id: String,
}

/// What one collect did, plus the fresh screen state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectResult {
    pub notice: CollectNotice,
    pub screen: BusinessesScreen,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectNotice {
    pub target_id: String,
    pub target_name: String,
    pub title: String,
    pub message: String,
    pub collected_cents: i64,
    pub collected_display: String,
    pub destination_label: String,
    pub ledger_tx_id: String,
    pub ledger_memo: String,
    pub state_hash: String,
}

// ---------------------------------------------------------------------------
// Screen read model
// ---------------------------------------------------------------------------

/// One call for the Manage Business screen.
pub fn get_businesses_screen(data_dir: &Path) -> Result<BusinessesScreen, AppError> {
    let Some(loaded) = load_and_advance(data_dir)? else {
        return Ok(BusinessesScreen::NeedsWorld);
    };
    Ok(ready_screen(&loaded))
}

fn ready_screen(loaded: &LoadedWorld) -> BusinessesScreen {
    let view = build_dashboard(loaded);
    let (businesses, properties, summary, total_pending) = owned_lists(&loaded.save, &view);
    BusinessesScreen::Ready {
        dashboard: Box::new(view),
        load: loaded.load.clone(),
        businesses,
        properties,
        summary,
        total_pending_display: format_cents(total_pending),
    }
}

fn next_income_display(tick: u64) -> String {
    let ticks_left = ticks_until_next_day(Tick::from_ticks(tick));
    format!(
        "Posts at the next day boundary (in {})",
        format_duration(ticks_left * 60)
    )
}

pub(crate) fn owned_lists(
    save: &WorldSave,
    view: &DashboardView,
) -> (
    Vec<BusinessManageView>,
    Vec<PropertyManageView>,
    String,
    i64,
) {
    let pack = seed_pack();
    let mut businesses: Vec<BusinessManageView> = Vec::new();
    for business in &view.businesses {
        let pending_cents = balance_or_zero(&save.ledger, &business_pending_account(&business.id));
        let destination_label = if business.owner_label == "Personal" {
            "Wallet".to_owned()
        } else {
            "Crew treasury".to_owned()
        };
        let description = pack
            .businesses
            .iter()
            .find(|def| def.id == business.def_id)
            .map(|def| def.description.clone())
            .unwrap_or_default();
        businesses.push(BusinessManageView {
            id: business.id.clone(),
            def_id: business.def_id.clone(),
            name: business.name.clone(),
            description,
            district_name: business.district_name.clone(),
            owner_label: business.owner_label.clone(),
            tier: business.tier,
            status: business.status.clone(),
            status_label: business.status_label.clone(),
            active: business.active,
            thumbnail_id: business.thumbnail_id.clone(),
            income_per_day_cents: business.income_per_day_cents,
            income_per_day_display: business.income_per_day_display.clone(),
            income_per_hour_display: business.income_per_hour_display.clone(),
            purchase_display: business.purchase_display.clone(),
            pending_cents,
            pending_display: format_cents(pending_cents),
            can_collect: business.active && pending_cents > 0,
            collect_label: if pending_cents > 0 {
                format!("Collect {}", format_cents(pending_cents))
            } else {
                "Nothing to collect yet".to_owned()
            },
            destination_label,
            next_income_display: next_income_display(save.tick),
        });
    }

    let mut properties: Vec<PropertyManageView> = Vec::new();
    for property in &view.properties {
        let pending_cents = balance_or_zero(&save.ledger, &property_pending_account(&property.id));
        let destination_label = if property.owner_label == "Personal" {
            "Wallet".to_owned()
        } else {
            "Crew treasury".to_owned()
        };
        properties.push(PropertyManageView {
            id: property.id.clone(),
            def_id: property.def_id.clone(),
            name: property.name.clone(),
            description: property.description.clone(),
            district_name: property.district_name.clone(),
            owner_label: property.owner_label.clone(),
            status_label: property.status_label.clone(),
            income_per_day_cents: property.income_per_day_cents,
            income_per_day_display: property.income_per_day_display.clone(),
            pending_cents,
            pending_display: format_cents(pending_cents),
            can_collect: pending_cents > 0,
            collect_label: if pending_cents > 0 {
                format!("Collect {}", format_cents(pending_cents))
            } else if property.income_per_day_cents > 0 {
                "Nothing to collect yet".to_owned()
            } else {
                "No income".to_owned()
            },
            destination_label,
            purchase_display: property.purchase_display.clone(),
        });
    }
    let total_pending: i64 = businesses.iter().map(|b| b.pending_cents).sum::<i64>()
        + properties.iter().map(|p| p.pending_cents).sum::<i64>();
    let summary = if businesses.is_empty() && properties.is_empty() {
        "You do not own a business or property yet.".to_owned()
    } else {
        format!(
            "{} {} · {} {} · {} waiting to collect.",
            businesses.len(),
            if businesses.len() == 1 {
                "business"
            } else {
                "businesses"
            },
            properties.len(),
            if properties.len() == 1 {
                "property"
            } else {
                "properties"
            },
            format_cents(total_pending)
        )
    };
    (businesses, properties, summary, total_pending)
}

// ---------------------------------------------------------------------------
// Collect
// ---------------------------------------------------------------------------

/// Move a business's or property's pending income to its owner through the
/// ledger. Fails with a plain sentence when there is nothing to collect.
pub fn collect_income(
    data_dir: &Path,
    request: &CollectIncomeRequest,
) -> Result<CollectResult, AppError> {
    let Some(mut loaded) = load_and_advance(data_dir)? else {
        return Err(WorldError::NoWorld.into());
    };
    let notice = {
        let conn = loaded.store.connection()?;
        collect_inner(conn, &mut loaded.save, request)?
    };
    let mut notice = notice;
    let hash = persist_world(&mut loaded.store, &mut loaded.save, data_dir)?;
    notice.state_hash = hash;
    Ok(CollectResult {
        notice,
        screen: ready_screen(&loaded),
    })
}

fn collect_inner(
    conn: &Connection,
    save: &mut WorldSave,
    request: &CollectIncomeRequest,
) -> Result<CollectNotice, AppError> {
    let org_id = save.organization.as_ref().map(|org| org.id.clone());
    let tick = save.tick;
    let now_ms = save.now_ms;

    let (target_name, pending_account, destination, destination_label): (
        String,
        String,
        String,
        String,
    ) = match request.target_kind.as_str() {
        "business" => {
            let Some(business) = save.businesses.iter().find(|b| b.id == request.target_id) else {
                return Err(WorldError::Plain(format!(
                    "Business {} was not found.",
                    request.target_id
                ))
                .into());
            };
            if business.status != "operating" {
                return Err(WorldError::Plain(format!(
                    "{} is not operating, so it has no income to collect.",
                    business.name
                ))
                .into());
            }
            let (destination, label) = if business.owner_type == "character"
                && business.owner_id == save.character.id
            {
                (save.character.cash_account.clone(), "Wallet".to_owned())
            } else if business.owner_type == "org" && Some(&business.owner_id) == org_id.as_ref() {
                (
                    format!("org:{}", business.owner_id),
                    "Crew treasury".to_owned(),
                )
            } else {
                return Err(WorldError::Plain(format!(
                    "{} belongs to someone else.",
                    business.name
                ))
                .into());
            };
            (
                business.name.clone(),
                business_pending_account(&business.id),
                destination,
                label,
            )
        }
        "property" => {
            let Some(property) = save.properties.iter().find(|p| p.id == request.target_id) else {
                return Err(WorldError::Plain(format!(
                    "Property {} was not found.",
                    request.target_id
                ))
                .into());
            };
            let (destination, label) = if property.owner_type == "character"
                && property.owner_id == save.character.id
            {
                (save.character.cash_account.clone(), "Wallet".to_owned())
            } else if property.owner_type == "org" && Some(&property.owner_id) == org_id.as_ref() {
                (
                    format!("org:{}", property.owner_id),
                    "Crew treasury".to_owned(),
                )
            } else {
                return Err(WorldError::Plain(format!(
                    "{} belongs to someone else.",
                    property.name
                ))
                .into());
            };
            (
                property.name.clone(),
                property_pending_account(&property.id),
                destination,
                label,
            )
        }
        other => {
            return Err(WorldError::Plain(format!(
                "Unknown income type: {other}. Use business or property."
            ))
            .into());
        }
    };

    let pending_cents = balance_or_zero(&save.ledger, &pending_account);
    if pending_cents <= 0 {
        return Err(WorldError::Plain(format!(
            "There is no income to collect from {target_name} yet. \
             Daily income posts at the day boundary (00:00 UTC) and waits here until you collect it."
        ))
        .into());
    }
    let tx_id = format!("collect-{tick}-{}-{pending_cents}", request.target_id);
    let memo = format!("Collect income: {target_name}");
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: &pending_account,
            to: &destination,
            cents: pending_cents,
            kind: "collect_income",
            memo: &memo,
            tick,
            created_utc_ms: now_ms,
            actor_id: &save.character.id,
        },
    )?;

    let collected_display = format_cents(pending_cents);
    push_activity(
        save,
        tick,
        "business",
        "dollar",
        "green",
        "Income collected",
        &format!(
            "{target_name}: {collected_display} moved to {}.",
            destination_label.to_lowercase()
        ),
    );
    let existing = me_store::repo::players::get_record(conn, &save.character.id)?;
    me_store::repo::players::upsert_record(
        conn,
        &save.character.id,
        &me_store::repo::players::RecordRow {
            crimes_done: existing.crimes_done,
            crimes_failed: existing.crimes_failed,
            money_earned: existing.money_earned + pending_cents,
            money_lost: existing.money_lost,
            wars_won: existing.wars_won,
            wars_lost: existing.wars_lost,
            arrests: existing.arrests,
            elections_won: existing.elections_won,
        },
    )?;

    Ok(CollectNotice {
        target_id: request.target_id.clone(),
        target_name: target_name.clone(),
        title: format!("Collected {collected_display}"),
        message: format!(
            "{collected_display} from {target_name} moved to {} through the ledger.",
            destination_label.to_lowercase()
        ),
        collected_cents: pending_cents,
        collected_display,
        destination_label,
        ledger_tx_id: tx_id,
        ledger_memo: memo,
        state_hash: String::new(),
    })
}
