//! Manage Business: owned businesses and properties, buying, role staffing,
//! upgrading, selling and closing through the ledger, real daily income and
//! the Collect action.
//!
//! Daily income is posted by the tick pipeline into each holding account and
//! collected through `collect_income`. Buying, hiring a role, upgrading,
//! selling and closing move money through the ledger at once. Payroll is
//! charged at the day boundary by the tick pipeline.

use std::path::Path;

use me_content::kinds::{
    BusinessDef, BusinessRoleDef, BusinessRoleEffect, ContentPack, DistrictType,
};
use me_content::seed_pack;
use me_core::business::{BusinessStatus, MAX_BUSINESS_TIER};
use me_core::ranks::CriminalRank;
use me_core::time::{Tick, ticks_until_next_day};
use me_store::repo::assets::{NewBusiness, delete_business, insert_business};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::jobs::{DistrictOptionView, RequirementView};
use crate::ledger_ops::{
    SINK_ACCOUNT, TransferRequest, balance_or_zero, business_pending_account, ensure_sink,
    persist_world, post_transfer, property_pending_account, push_activity, push_notification,
};
use crate::proof::AppError;
use crate::properties::{property_lease_rent, property_sale_value};
use crate::wording::{
    cost_requirement, cost_shortfall, rank_requirement, role_full, role_slots_full,
    staff_cap_error, staff_cap_reached,
};
use crate::world::{
    CITY_ACCOUNT, CITY_ID, DashboardView, LoadInfo, LoadedWorld, WorldError, WorldSave,
    build_dashboard, business_net_with_roles, business_role_income, business_tier_bps,
    business_upgrade_cost, business_wages_for_roles, district_opportunity_with_adjacency,
    effective_business_status, format_cents, format_duration, load_and_advance, role_counts_for,
    role_total, starter_role_counts,
};

/// Days of wages paid once as a signing fee when one staff member is hired.
pub const STAFF_SIGNING_DAYS: i64 = 5;
/// Share of the tier-adjusted purchase price paid back when a business is sold.
pub const BUSINESS_RESALE_PERCENT: i64 = 75;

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
    /// Live world data, the owned businesses, properties and the market.
    Ready {
        dashboard: Box<DashboardView>,
        load: LoadInfo,
        businesses: Vec<BusinessManageView>,
        properties: Vec<PropertyManageView>,
        market: Vec<BusinessListingView>,
        summary: String,
        #[serde(rename = "totalPendingDisplay")]
        total_pending_display: String,
        #[serde(rename = "marketSummary")]
        market_summary: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BusinessRoleView {
    pub role_id: String,
    pub name: String,
    pub description: String,
    pub effect_display: String,
    pub wage_cents_per_day: i64,
    pub wage_display: String,
    pub staff: u32,
    pub max_staff: u32,
    pub signing_fee_cents: i64,
    pub signing_fee_display: String,
    pub can_hire: bool,
    pub hire_label: String,
    pub blocked_reason: Option<String>,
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
    pub staff: u32,
    pub required_staff: u32,
    pub max_staff: u32,
    pub staff_display: String,
    pub understaffed: bool,
    pub status_detail: String,
    pub payroll_display: String,
    pub roles: Vec<BusinessRoleView>,
    pub next_tier: Option<u8>,
    pub tier_multiplier_display: String,
    pub upgrade_cost_cents: Option<i64>,
    pub upgrade_cost_display: Option<String>,
    pub can_upgrade: bool,
    pub upgrade_label: String,
    pub upgrade_blocked_reason: Option<String>,
    pub sale_value_cents: i64,
    pub sale_value_display: String,
    pub can_sell: bool,
    pub sell_label: String,
    pub sell_blocked_reason: Option<String>,
    pub can_close: bool,
    pub close_label: String,
    pub close_blocked_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BusinessListingView {
    pub def_id: String,
    pub name: String,
    pub description: String,
    pub industry_label: String,
    pub price_cents: i64,
    pub price_display: String,
    pub income_per_day_cents: i64,
    pub income_per_day_display: String,
    pub full_staff: u32,
    pub staff_note: String,
    pub district_types_label: String,
    pub districts: Vec<DistrictOptionView>,
    pub requirements: Vec<RequirementView>,
    pub available: bool,
    pub unavailable_reason: Option<String>,
    pub owned_count: u32,
    pub buy_label: String,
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
    pub leased: bool,
    pub lease_rent_cents_per_day: i64,
    pub lease_rent_display: String,
    pub lease_detail: String,
    pub sale_value_cents: i64,
    pub sale_value_display: String,
    pub can_sell: bool,
    pub sell_label: String,
    pub sell_blocked_reason: Option<String>,
    pub can_lease: bool,
    pub lease_label: String,
    pub lease_blocked_reason: Option<String>,
    pub can_end_lease: bool,
    pub end_lease_label: String,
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

/// Request body for `buy_business`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuyBusinessRequest {
    pub business_def_id: String,
    /// Optional district choice; the engine picks a valid default when absent.
    #[serde(default)]
    pub district_id: Option<String>,
}

/// Request body for `staff_business`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffBusinessRequest {
    pub business_id: String,
    pub role_id: String,
}

/// Request body for `upgrade_business`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpgradeBusinessRequest {
    pub business_id: String,
}

/// Request body for `sell_business` and `close_business`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BusinessIdRequest {
    pub business_id: String,
}

/// Plain result of one business action, with the ledger posting when money moved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BusinessNotice {
    /// `buy`, `staff`, `upgrade`, `sell` or `close`.
    pub action: String,
    pub business_id: String,
    pub title: String,
    pub message: String,
    pub amount_display: Option<String>,
    pub ledger_tx_id: Option<String>,
    pub ledger_memo: Option<String>,
    pub state_hash: String,
}

/// One business action result: the notice and the fresh screen state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BusinessActionResult {
    pub notice: BusinessNotice,
    pub screen: BusinessesScreen,
}

// ---------------------------------------------------------------------------
// Shared rules
// ---------------------------------------------------------------------------

/// Fair value the engine pays back when a business is sold: the tier-adjusted
/// purchase price times the resale share.
pub(crate) fn business_sale_value(purchase_cents: i64, tier_bps: i32) -> i64 {
    let bps = i64::from(tier_bps);
    let numerator =
        i128::from(purchase_cents) * i128::from(bps) * i128::from(BUSINESS_RESALE_PERCENT);
    let denominator: i128 = 10_000 * 100;
    i64::try_from((numerator + denominator / 2) / denominator).unwrap_or(0)
}

/// Role effect description shown on screen, for example "+5% revenue per hire".
pub(crate) fn role_effect_display(role: &BusinessRoleDef) -> String {
    match role.effect {
        BusinessRoleEffect::Revenue => {
            format!("+{} revenue per hire", percent_bps(role.effect_bps))
        }
        BusinessRoleEffect::Upkeep => {
            format!("-{} upkeep per hire", percent_bps(role.effect_bps))
        }
    }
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
    let market = build_market(&loaded.save);
    let open = market.iter().filter(|listing| listing.available).count();
    let total = market.len();
    let market_summary = if total == 0 {
        "No business is for sale yet.".to_owned()
    } else {
        format!("{open} of {total} businesses are open to you right now.")
    };
    BusinessesScreen::Ready {
        dashboard: Box::new(view),
        load: loaded.load.clone(),
        businesses,
        properties,
        market,
        summary,
        total_pending_display: format_cents(total_pending),
        market_summary,
    }
}

fn next_income_display(tick: u64) -> String {
    let ticks_left = ticks_until_next_day(Tick::from_ticks(tick));
    format!(
        "Posts at the next day boundary (in {})",
        format_duration(ticks_left * 60)
    )
}

fn percent_bps(bps: i32) -> String {
    let whole = bps / 100;
    let tenths = (bps % 100) / 10;
    if tenths == 0 {
        format!("{whole}%")
    } else {
        format!("{whole}.{tenths}%")
    }
}

fn industry_label(industry: me_content::kinds::Industry) -> &'static str {
    use me_content::kinds::Industry;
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

fn district_type_label(district_type: DistrictType) -> String {
    format!("{district_type:?}")
}

fn multiplier_display(bps: i32) -> String {
    format!("{}.{:02}", bps / 10_000, (bps % 10_000) / 100)
}

/// Districts in the character's city where `def` may be opened.
fn allowed_business_districts(
    save: &WorldSave,
    pack: &ContentPack,
    def: &BusinessDef,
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

fn payer_for_business(save: &WorldSave, index: usize) -> Result<(String, String), AppError> {
    let business = &save.businesses[index];
    let org_id = save.organization.as_ref().map(|org| org.id.clone());
    if business.owner_type == "character" && business.owner_id == save.character.id {
        Ok((save.character.cash_account.clone(), "wallet".to_owned()))
    } else if business.owner_type == "org" && Some(&business.owner_id) == org_id.as_ref() {
        Ok((
            format!("org:{}", business.owner_id),
            "crew treasury".to_owned(),
        ))
    } else {
        Err(WorldError::Plain(format!("{} belongs to someone else.", business.name)).into())
    }
}

fn build_market(save: &WorldSave) -> Vec<BusinessListingView> {
    let pack = seed_pack();
    let rank = CriminalRank::from_xp(save.character.xp);
    let cash = balance_or_zero(&save.ledger, &save.character.cash_account);
    let org_id = save.organization.as_ref().map(|org| org.id.as_str());
    let mut market: Vec<BusinessListingView> = Vec::new();
    for def in &pack.businesses {
        let mut requirements: Vec<RequirementView> = Vec::new();
        let rank_ok = rank.at_least(def.min_rank);
        requirements.push(RequirementView {
            key: "rank".to_owned(),
            label: rank_requirement(def.min_rank, rank),
            met: rank_ok,
        });
        let (districts, selected) = allowed_business_districts(save, &pack, def, None);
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
            label: cost_requirement("Price", def.purchase_cost_cents, cash),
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
        let opportunity = selected
            .as_deref()
            .map(|id| district_opportunity_with_adjacency(&pack, save, id))
            .unwrap_or(10_000);
        let full_counts = starter_role_counts(def, def.required_staff);
        let full_income = business_net_with_roles(def, 0, &full_counts, opportunity).unwrap_or(0);
        let income_display = if full_income > 0 {
            format!("{}/day at full staff", format_cents(full_income))
        } else {
            "No income yet".to_owned()
        };
        let owned_count = u32::try_from(
            save.businesses
                .iter()
                .filter(|business| {
                    business.def_id == def.id
                        && ((business.owner_type == "character"
                            && business.owner_id == save.character.id)
                            || (business.owner_type == "org"
                                && Some(business.owner_id.as_str()) == org_id))
                })
                .count(),
        )
        .unwrap_or(0);
        market.push(BusinessListingView {
            def_id: def.id.clone(),
            name: def.name.clone(),
            description: def.description.clone(),
            industry_label: industry_label(def.industry).to_owned(),
            price_cents: def.purchase_cost_cents,
            price_display: format_cents(def.purchase_cost_cents),
            income_per_day_cents: full_income,
            income_per_day_display: income_display,
            full_staff: def.required_staff,
            staff_note: format!(
                "Needs {} staff · max {} · opens with 0 staff",
                def.required_staff, def.max_staff
            ),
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
    let org_id = save.organization.as_ref().map(|org| org.id.clone());
    let wallet = save.character.cash_account.clone();
    let tick = save.tick;

    let mut businesses: Vec<BusinessManageView> = Vec::new();
    for business in &view.businesses {
        let pending_cents = balance_or_zero(&save.ledger, &business_pending_account(&business.id));
        let destination_label = if business.owner_label == "Personal" {
            "Wallet".to_owned()
        } else {
            "Crew treasury".to_owned()
        };
        let stored = save
            .businesses
            .iter()
            .find(|candidate| candidate.id == business.id);
        let def = pack
            .businesses
            .iter()
            .find(|def| def.id == business.def_id)
            .cloned();
        let description = def
            .as_ref()
            .map(|def| def.description.clone())
            .unwrap_or_default();
        let required_staff = def.as_ref().map(|def| def.required_staff).unwrap_or(0);
        let max_staff = def
            .as_ref()
            .map(|def| def.max_staff)
            .unwrap_or(required_staff);
        let role_counts = match (stored, def.as_ref()) {
            (Some(stored), Some(def)) => role_counts_for(save, stored, def),
            _ => std::collections::BTreeMap::new(),
        };
        let staff = role_total(&role_counts);
        let status_enum = effective_business_status(&business.status, staff, required_staff);
        let operating = !status_enum.earns_nothing();
        let understaffed = status_enum == BusinessStatus::Understaffed;

        // Payer: the wallet for personal businesses, the crew treasury for crew ones.
        let (payer_account, payer_label) = stored
            .map(|b| {
                if b.owner_type == "character" && b.owner_id == save.character.id {
                    (wallet.clone(), "wallet")
                } else if b.owner_type == "org" && Some(&b.owner_id) == org_id.as_ref() {
                    (format!("org:{}", b.owner_id), "crew treasury")
                } else {
                    (String::new(), "wallet")
                }
            })
            .unwrap_or_else(|| (wallet.clone(), "wallet"));
        let payer_balance = if payer_account.is_empty() {
            0
        } else {
            balance_or_zero(&save.ledger, &payer_account)
        };

        let payroll_cents = def
            .as_ref()
            .map(|def| business_wages_for_roles(def, &role_counts))
            .unwrap_or(0);

        let mut roles: Vec<BusinessRoleView> = Vec::new();
        if let Some(def) = def.as_ref() {
            for role in &def.roles {
                let role_staff = role_counts.get(&role.id).copied().unwrap_or(0);
                let signing_fee = role.wage_cents_per_day.saturating_mul(STAFF_SIGNING_DAYS);
                let blocked_reason = if !operating {
                    Some("This business is not operating, so it can not hire staff.".to_owned())
                } else if staff >= max_staff {
                    Some(staff_cap_reached(max_staff))
                } else if role_staff >= role.max_staff {
                    Some(role_full(role.max_staff))
                } else if payer_balance < signing_fee {
                    Some(cost_requirement("Cost", signing_fee, payer_balance))
                } else {
                    None
                };
                let can_hire = blocked_reason.is_none();
                roles.push(BusinessRoleView {
                    role_id: role.id.clone(),
                    name: role.name.clone(),
                    description: role.description.clone(),
                    effect_display: role_effect_display(role),
                    wage_cents_per_day: role.wage_cents_per_day,
                    wage_display: format!("{}/day", format_cents(role.wage_cents_per_day)),
                    staff: role_staff,
                    max_staff: role.max_staff,
                    signing_fee_cents: signing_fee,
                    signing_fee_display: format!(
                        "{} signing fee · paid from {}",
                        format_cents(signing_fee),
                        payer_label
                    ),
                    can_hire,
                    hire_label: format!("Hire {}", role.name),
                    blocked_reason,
                });
            }
        }

        let next_tier = (business.tier < MAX_BUSINESS_TIER).then_some(business.tier + 1);
        let upgrade_cost_cents = match (next_tier, def.as_ref()) {
            (Some(next), Some(def)) => business_upgrade_cost(def, next),
            _ => None,
        };
        let upgrade_blocked_reason = match (next_tier, upgrade_cost_cents) {
            (None, _) => Some(format!(
                "Already at the highest tier ({MAX_BUSINESS_TIER} of {MAX_BUSINESS_TIER})."
            )),
            (_, Some(_cost)) if !operating => {
                Some("This business is not operating, so it can not be upgraded.".to_owned())
            }
            (_, Some(cost)) if payer_balance < cost => {
                Some(cost_requirement("Cost", cost, payer_balance))
            }
            (_, Some(_)) => None,
            (_, None) => Some("No upgrade is available for this business.".to_owned()),
        };
        let can_upgrade = upgrade_blocked_reason.is_none();
        let upgrade_label = match next_tier {
            Some(next) => format!("Upgrade to Tier {next}"),
            None => "Max tier reached".to_owned(),
        };

        let current_tier_bps = def
            .as_ref()
            .map(|def| business_tier_bps(def, business.tier))
            .unwrap_or(10_000);
        let sale_value_cents = business_sale_value(
            stored.map(|b| b.purchase_cents).unwrap_or(0),
            current_tier_bps,
        );

        let status_detail = if !operating {
            "This business is not operating, so it pays no income.".to_owned()
        } else if staff == 0 {
            "No staff hired yet, so it pays no income. Hire a role below to open it.".to_owned()
        } else if understaffed {
            let staffing_bps = if required_staff == 0 {
                10_000
            } else {
                i32::try_from(i64::from(staff) * 10_000 / i64::from(required_staff))
                    .unwrap_or(10_000)
                    .clamp(0, 10_000)
            };
            format!(
                "Understaffed: {staff} of {required_staff} staff. Output is {} of full. Hire staff to raise income.",
                percent_bps(staffing_bps)
            )
        } else if business.income_per_day_cents <= 0 {
            "Income does not cover upkeep and wages at this staff level, so no daily income posts."
                .to_owned()
        } else if staff < max_staff {
            format!(
                "Fully staffed for full output: {staff} of {max_staff} staff, with {required_staff} needed. Daily income posts at the day boundary. You can hire up to {max_staff} staff for role effects."
            )
        } else {
            "Fully staffed at max staff. Daily income posts at the day boundary.".to_owned()
        };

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
            staff,
            required_staff,
            max_staff,
            staff_display: format!("{staff} of {max_staff} staff"),
            understaffed,
            status_detail,
            payroll_display: format!("{}/day wages", format_cents(payroll_cents)),
            roles,
            next_tier,
            tier_multiplier_display: format!(
                "Tier {} · x{} output",
                business.tier,
                multiplier_display(current_tier_bps)
            ),
            upgrade_cost_cents,
            upgrade_cost_display: upgrade_cost_cents.map(format_cents),
            can_upgrade,
            upgrade_label,
            upgrade_blocked_reason,
            sale_value_cents,
            sale_value_display: format_cents(sale_value_cents),
            can_sell: true,
            sell_label: format!("Sell for {}", format_cents(sale_value_cents)),
            sell_blocked_reason: None,
            can_close: true,
            close_label: "Close business".to_owned(),
            close_blocked_reason: None,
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
        let stored = save
            .properties
            .iter()
            .find(|candidate| candidate.id == property.id);
        let purchase_cents = stored.map(|p| p.purchase_cents).unwrap_or(0);
        let def = pack.properties.iter().find(|def| def.id == property.def_id);
        let lease = save.property_leases.get(&property.id);
        let leased = lease.is_some_and(|contract| contract.ends_tick > tick);
        let lease_rent_cents_per_day = lease
            .map(|contract| contract.rent_cents_per_day)
            .or_else(|| def.map(property_lease_rent))
            .unwrap_or(0);
        let lease_detail = if let Some(contract) = lease.filter(|_| leased) {
            let ticks_left = contract.ends_tick.saturating_sub(tick);
            format!(
                "Leased at {}/day rent · ends in {}",
                format_cents(contract.rent_cents_per_day),
                format_duration(ticks_left * 60)
            )
        } else if property.income_per_day_cents > 0 {
            format!(
                "{}/day income · not leased",
                format_cents(property.income_per_day_cents)
            )
        } else {
            "Not leased · no self-run income".to_owned()
        };
        let sale_value_cents = property_sale_value(purchase_cents);
        let sell_blocked_reason = if leased {
            Some(crate::wording::property_leased_sell_block())
        } else {
            None
        };
        let can_sell = sell_blocked_reason.is_none();
        let lease_blocked_reason = if leased {
            Some(crate::wording::property_already_leased_block())
        } else {
            None
        };
        let can_lease = lease_blocked_reason.is_none();
        properties.push(PropertyManageView {
            id: property.id.clone(),
            def_id: property.def_id.clone(),
            name: property.name.clone(),
            description: property.description.clone(),
            district_name: property.district_name.clone(),
            owner_label: property.owner_label.clone(),
            status_label: if leased {
                "Leased".to_owned()
            } else {
                property.status_label.clone()
            },
            income_per_day_cents: property.income_per_day_cents,
            income_per_day_display: property.income_per_day_display.clone(),
            pending_cents,
            pending_display: format_cents(pending_cents),
            can_collect: pending_cents > 0,
            collect_label: if pending_cents > 0 {
                format!("Collect {}", format_cents(pending_cents))
            } else if property.income_per_day_cents > 0 || leased {
                "Nothing to collect yet".to_owned()
            } else {
                "No income".to_owned()
            },
            destination_label,
            purchase_display: property.purchase_display.clone(),
            leased,
            lease_rent_cents_per_day,
            lease_rent_display: if lease_rent_cents_per_day > 0 {
                format!("{}/day", format_cents(lease_rent_cents_per_day))
            } else {
                "No rent".to_owned()
            },
            lease_detail,
            sale_value_cents,
            sale_value_display: format_cents(sale_value_cents),
            can_sell,
            sell_label: format!("Sell for {}", format_cents(sale_value_cents)),
            sell_blocked_reason,
            can_lease,
            lease_label: "Lease out".to_owned(),
            lease_blocked_reason,
            can_end_lease: leased,
            end_lease_label: "End lease".to_owned(),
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
// Actions: buy, staff, upgrade, sell, close
// ---------------------------------------------------------------------------

fn run_action(
    data_dir: &Path,
    action: impl FnOnce(&Connection, &mut WorldSave) -> Result<BusinessNotice, AppError>,
) -> Result<BusinessActionResult, AppError> {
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
    Ok(BusinessActionResult { notice, screen })
}

/// Buy one business: validate the rules, post the ledger entry, record the
/// business and persist the world. A new business opens with 0 staff.
pub fn buy_business(
    data_dir: &Path,
    request: &BuyBusinessRequest,
) -> Result<BusinessActionResult, AppError> {
    let def_id = request.business_def_id.trim().to_owned();
    let district_id = request.district_id.clone();
    run_action(data_dir, move |conn, save| {
        buy_inner(conn, save, &def_id, district_id.as_deref())
    })
}

pub(crate) fn buy_inner(
    conn: &Connection,
    save: &mut WorldSave,
    def_id: &str,
    requested_district: Option<&str>,
) -> Result<BusinessNotice, AppError> {
    let pack = seed_pack();
    let def = pack
        .businesses
        .iter()
        .find(|def| def.id == def_id)
        .ok_or_else(|| WorldError::Plain(format!("Unknown business: {def_id}.")))?;
    let rank = CriminalRank::from_xp(save.character.xp);
    if !rank.at_least(def.min_rank) {
        return Err(WorldError::Plain(format!(
            "{} can not be bought yet. {}",
            def.name,
            rank_requirement(def.min_rank, rank)
        ))
        .into());
    }
    let (districts, selected) = allowed_business_districts(save, &pack, def, requested_district);
    let Some(district_id) = selected else {
        let reason = if requested_district.is_some() {
            "That district is not valid for this business.".to_owned()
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
            cost_requirement("Price", def.purchase_cost_cents, cash_before)
        ))
        .into());
    }

    let tick = save.tick;
    let now_ms = save.now_ms;
    let counter = save.business_counter.saturating_add(1);
    save.business_counter = counter;
    let business_id = format!("biz-{counter}");
    let tx_id = format!("business-{counter}-buy");
    let memo = format!("Business purchase: {}", def.name);
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: &wallet,
            to: CITY_ACCOUNT,
            cents: def.purchase_cost_cents,
            kind: "business_purchase",
            memo: &memo,
            tick,
            created_utc_ms: now_ms,
            actor_id: &save.character.id,
        },
    )?;
    let opportunity = district_opportunity_with_adjacency(&pack, save, &district_id);
    let empty_roles = std::collections::BTreeMap::new();
    let net = business_net_with_roles(def, 0, &empty_roles, opportunity)?;
    insert_business(
        conn,
        &NewBusiness {
            id: business_id.clone(),
            business_def_id: def.id.clone(),
            owner_type: "character".to_owned(),
            owner_id: save.character.id.clone(),
            city_id: CITY_ID.to_owned(),
            district_id: district_id.clone(),
            name: def.name.clone(),
            purchase_cents: def.purchase_cost_cents,
            created_tick: i64::try_from(tick).unwrap_or(i64::MAX),
        },
    )?;
    save.businesses.push(crate::world::BusinessSave {
        id: business_id.clone(),
        def_id: def.id.clone(),
        name: def.name.clone(),
        owner_type: "character".to_owned(),
        owner_id: save.character.id.clone(),
        district_id: district_id.clone(),
        tier: 0,
        status: "operating".to_owned(),
        purchase_cents: def.purchase_cost_cents,
        net_cents_per_day: net,
        acquired_tick: tick,
    });
    save.business_staff.insert(business_id.clone(), 0);
    save.business_role_staff
        .insert(business_id.clone(), std::collections::BTreeMap::new());

    let price_display = format_cents(def.purchase_cost_cents);
    push_activity(
        save,
        tick,
        "business",
        "briefcase",
        "gold",
        "Business bought",
        &format!(
            "{} in {} for {}. It needs {} staff to earn income.",
            def.name, district_name, price_display, def.required_staff
        ),
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("business-{business_id}"),
        "business",
        &format!("Business bought: {}", def.name),
    )?;
    Ok(BusinessNotice {
        action: "buy".to_owned(),
        business_id,
        title: format!("Bought {}", def.name),
        message: format!(
            "{} in {} is yours for {price_display}. It needs {} staff to earn income; hire roles on Manage Business.",
            def.name, district_name, def.required_staff
        ),
        amount_display: Some(price_display),
        ledger_tx_id: Some(tx_id),
        ledger_memo: Some(memo),
        state_hash: String::new(),
    })
}

/// Hire one staff member in a named role; the signing fee leaves the payer
/// (wallet or crew treasury) through the ledger.
pub fn staff_business(
    data_dir: &Path,
    request: &StaffBusinessRequest,
) -> Result<BusinessActionResult, AppError> {
    let business_id = request.business_id.trim().to_owned();
    let role_id = request.role_id.trim().to_owned();
    run_action(data_dir, move |conn, save| {
        staff_inner(conn, save, &business_id, &role_id)
    })
}

fn staff_inner(
    conn: &Connection,
    save: &mut WorldSave,
    business_id: &str,
    role_id: &str,
) -> Result<BusinessNotice, AppError> {
    let pack = seed_pack();
    let index = save
        .businesses
        .iter()
        .position(|business| business.id == business_id)
        .ok_or_else(|| WorldError::Plain(format!("Business {business_id} was not found.")))?;
    let (payer, payer_label) = payer_for_business(save, index)?;
    let name = save.businesses[index].name.clone();
    let def_id = save.businesses[index].def_id.clone();
    let def = pack
        .businesses
        .iter()
        .find(|def| def.id == def_id)
        .cloned()
        .ok_or_else(|| WorldError::Plain(format!("Unknown business type: {def_id}.")))?;
    let role = def
        .roles
        .iter()
        .find(|role| role.id == role_id)
        .cloned()
        .ok_or_else(|| WorldError::Plain(format!("{name} has no staff role called {role_id}.")))?;
    let tier = save.businesses[index].tier;
    let required = def.required_staff;
    let mut counts = role_counts_for(save, &save.businesses[index], &def);
    let total = role_total(&counts);
    let stored = save.businesses[index].status.clone();
    if effective_business_status(&stored, total, required).earns_nothing() {
        return Err(WorldError::Plain(format!(
            "{name} is not operating, so it can not hire staff."
        ))
        .into());
    }
    if total >= def.max_staff {
        return Err(WorldError::Plain(staff_cap_error(&name, def.max_staff)).into());
    }
    let role_staff = counts.get(&role.id).copied().unwrap_or(0);
    if role_staff >= role.max_staff {
        return Err(WorldError::Plain(role_slots_full(&name, &role.name, role.max_staff)).into());
    }
    let cost = role.wage_cents_per_day.saturating_mul(STAFF_SIGNING_DAYS);
    let balance = balance_or_zero(&save.ledger, &payer);
    if balance < cost {
        return Err(WorldError::Plain(format!(
            "Hiring {} for {name}: {}",
            role.name,
            cost_shortfall(cost, balance)
        ))
        .into());
    }
    let tick = save.tick;
    let now_ms = save.now_ms;
    let actor = save.character.id.clone();
    let hire_counter = save.business_hire_counter.saturating_add(1);
    save.business_hire_counter = hire_counter;
    let tx_id = format!("business-{business_id}-staff-{}-{hire_counter}", role.id);
    let memo = format!(
        "Staff hire: {name} — {} ({}/{})",
        role.name,
        role_staff + 1,
        role.max_staff
    );
    ensure_sink(&mut save.ledger, conn)?;
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: &payer,
            to: SINK_ACCOUNT,
            cents: cost,
            kind: "business_staff",
            memo: &memo,
            tick,
            created_utc_ms: now_ms,
            actor_id: &actor,
        },
    )?;
    counts.insert(role.id.clone(), role_staff + 1);
    save.business_role_staff
        .insert(business_id.to_owned(), counts.clone());
    let next_total = role_total(&counts);
    save.business_staff
        .insert(business_id.to_owned(), next_total);
    let opportunity =
        district_opportunity_with_adjacency(&pack, save, &save.businesses[index].district_id);
    let income = business_role_income(&def, tier, &counts, opportunity)?;
    save.businesses[index].net_cents_per_day = income.net_cents;
    let cost_display = format_cents(cost);
    let payroll = format_cents(income.wages_cents);
    let net_display = if income.net_cents > 0 {
        format!("{}/day", format_cents(income.net_cents))
    } else {
        "No income yet".to_owned()
    };
    push_activity(
        save,
        tick,
        "business",
        "briefcase",
        "gold",
        "Staff hired",
        &format!(
            "{name}: {} hired for {cost_display} from the {payer_label}. Staff {} of {}; daily wages are {payroll}/day. Income is now {net_display}.",
            role.name, next_total, def.max_staff
        ),
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("business-staff-{business_id}-{hire_counter}"),
        "business",
        &format!("Staff hired: {name}"),
    )?;
    Ok(BusinessNotice {
        action: "staff".to_owned(),
        business_id: business_id.to_owned(),
        title: format!("{} hired for {name}", role.name),
        message: format!(
            "{name} now has {next_total} of {} staff, including {} on {} ({} of {}). Paid {cost_display} signing fee from the {payer_label}. Daily payroll is {payroll}/day; income is now {net_display}.",
            def.max_staff,
            role_staff + 1,
            role.name,
            role_staff + 1,
            role.max_staff
        ),
        amount_display: Some(cost_display),
        ledger_tx_id: Some(tx_id),
        ledger_memo: Some(memo),
        state_hash: String::new(),
    })
}

/// Upgrade one business to the next tier; the cost leaves the payer through
/// the ledger and the revenue multiplier rises.
pub fn upgrade_business(
    data_dir: &Path,
    request: &UpgradeBusinessRequest,
) -> Result<BusinessActionResult, AppError> {
    let business_id = request.business_id.trim().to_owned();
    run_action(data_dir, move |conn, save| {
        upgrade_inner(conn, save, &business_id)
    })
}

pub(crate) fn upgrade_inner(
    conn: &Connection,
    save: &mut WorldSave,
    business_id: &str,
) -> Result<BusinessNotice, AppError> {
    let pack = seed_pack();
    let index = save
        .businesses
        .iter()
        .position(|business| business.id == business_id)
        .ok_or_else(|| WorldError::Plain(format!("Business {business_id} was not found.")))?;
    let (payer, payer_label) = payer_for_business(save, index)?;
    let name = save.businesses[index].name.clone();
    let def_id = save.businesses[index].def_id.clone();
    let def = pack
        .businesses
        .iter()
        .find(|def| def.id == def_id)
        .cloned()
        .ok_or_else(|| WorldError::Plain(format!("Unknown business type: {def_id}.")))?;
    let tier = save.businesses[index].tier;
    if tier >= MAX_BUSINESS_TIER {
        return Err(WorldError::Plain(format!(
            "{name} is already at the highest tier ({MAX_BUSINESS_TIER} of {MAX_BUSINESS_TIER})."
        ))
        .into());
    }
    let next_tier = tier + 1;
    let cost = business_upgrade_cost(&def, next_tier)
        .ok_or_else(|| WorldError::Plain(format!("No upgrade is available for {name}.")))?;
    let balance = balance_or_zero(&save.ledger, &payer);
    if balance < cost {
        return Err(WorldError::Plain(format!(
            "Upgrading {name} to Tier {next_tier}: {}",
            cost_shortfall(cost, balance)
        ))
        .into());
    }
    let tick = save.tick;
    let now_ms = save.now_ms;
    let actor = save.character.id.clone();
    let tx_id = format!("business-{business_id}-upgrade-{next_tier}");
    let memo = format!("Business upgrade: {name} to Tier {next_tier}");
    ensure_sink(&mut save.ledger, conn)?;
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: &payer,
            to: SINK_ACCOUNT,
            cents: cost,
            kind: "business_upgrade",
            memo: &memo,
            tick,
            created_utc_ms: now_ms,
            actor_id: &actor,
        },
    )?;
    save.businesses[index].tier = next_tier;
    let counts = role_counts_for(save, &save.businesses[index], &def);
    let opportunity =
        district_opportunity_with_adjacency(&pack, save, &save.businesses[index].district_id);
    let income = business_role_income(&def, next_tier, &counts, opportunity)?;
    save.businesses[index].net_cents_per_day = income.net_cents;
    let cost_display = format_cents(cost);
    let multiplier = multiplier_display(business_tier_bps(&def, next_tier));
    let net_display = if income.net_cents > 0 {
        format!("{}/day", format_cents(income.net_cents))
    } else {
        "No income yet".to_owned()
    };
    push_activity(
        save,
        tick,
        "business",
        "briefcase",
        "gold",
        "Business upgraded",
        &format!(
            "{name} reached Tier {next_tier} for {cost_display} from the {payer_label}. Output is now x{multiplier} of base; income is {net_display}."
        ),
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("business-upgrade-{business_id}-{next_tier}"),
        "business",
        &format!("Business upgraded: {name}"),
    )?;
    Ok(BusinessNotice {
        action: "upgrade".to_owned(),
        business_id: business_id.to_owned(),
        title: format!("{name} upgraded to Tier {next_tier}"),
        message: format!(
            "{name} reached Tier {next_tier} for {cost_display} from the {payer_label}. Output is now x{multiplier} of base; income is {net_display}."
        ),
        amount_display: Some(cost_display),
        ledger_tx_id: Some(tx_id),
        ledger_memo: Some(memo),
        state_hash: String::new(),
    })
}

/// Sell one business back to the city for its engine fair value. Pending
/// income is swept to the owner first.
pub fn sell_business(
    data_dir: &Path,
    request: &BusinessIdRequest,
) -> Result<BusinessActionResult, AppError> {
    let business_id = request.business_id.trim().to_owned();
    run_action(data_dir, move |conn, save| {
        sell_inner(conn, save, &business_id)
    })
}

fn sell_inner(
    conn: &Connection,
    save: &mut WorldSave,
    business_id: &str,
) -> Result<BusinessNotice, AppError> {
    let pack = seed_pack();
    let index = save
        .businesses
        .iter()
        .position(|business| business.id == business_id)
        .ok_or_else(|| WorldError::Plain(format!("Business {business_id} was not found.")))?;
    let (payer, payer_label) = payer_for_business(save, index)?;
    let business = save.businesses[index].clone();
    let def: &BusinessDef = pack
        .businesses
        .iter()
        .find(|def| def.id == business.def_id)
        .ok_or_else(|| WorldError::Plain(format!("Unknown business type: {}.", business.def_id)))?;
    let sale_cents = business_sale_value(
        business.purchase_cents,
        business_tier_bps(def, business.tier),
    );
    let city_balance = balance_or_zero(&save.ledger, CITY_ACCOUNT);
    if city_balance < sale_cents {
        return Err(WorldError::Plain(format!(
            "The city account can not cover the {} sale value for {} yet.",
            format_cents(sale_cents),
            business.name
        ))
        .into());
    }
    let tick = save.tick;
    let now_ms = save.now_ms;
    let actor = save.character.id.clone();
    let pending_account = business_pending_account(business_id);
    let pending_cents = balance_or_zero(&save.ledger, &pending_account);
    let mut memo = format!("Business sale: {}", business.name);
    if pending_cents > 0 {
        let pending_tx = format!("business-{business_id}-sell-pending");
        let pending_memo = format!("Business sale pending income: {}", business.name);
        post_transfer(
            &mut save.ledger,
            conn,
            &TransferRequest {
                tx_id: &pending_tx,
                key: &pending_tx,
                from: &pending_account,
                to: &payer,
                cents: pending_cents,
                kind: "business_sale_pending",
                memo: &pending_memo,
                tick,
                created_utc_ms: now_ms,
                actor_id: &actor,
            },
        )?;
    }
    let tx_id = format!("business-{business_id}-sell");
    post_transfer(
        &mut save.ledger,
        conn,
        &TransferRequest {
            tx_id: &tx_id,
            key: &tx_id,
            from: CITY_ACCOUNT,
            to: &payer,
            cents: sale_cents,
            kind: "business_sale",
            memo: &memo,
            tick,
            created_utc_ms: now_ms,
            actor_id: &actor,
        },
    )?;
    save.businesses.remove(index);
    save.business_staff.remove(business_id);
    save.business_role_staff.remove(business_id);
    delete_business(conn, business_id)?;
    let sale_display = format_cents(sale_cents);
    let pending_note = if pending_cents > 0 {
        format!(
            " Pending income of {} was paid out too.",
            format_cents(pending_cents)
        )
    } else {
        String::new()
    };
    memo = format!("Business sale: {}", business.name);
    push_activity(
        save,
        tick,
        "business",
        "briefcase",
        "gold",
        "Business sold",
        &format!(
            "{} sold for {sale_display} into the {payer_label}.{pending_note}",
            business.name
        ),
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("business-sold-{business_id}"),
        "business",
        &format!("Business sold: {}", business.name),
    )?;
    Ok(BusinessNotice {
        action: "sell".to_owned(),
        business_id: business_id.to_owned(),
        title: format!("Sold {}", business.name),
        message: format!(
            "{} sold for {sale_display} into the {payer_label} through the city account.{pending_note}",
            business.name
        ),
        amount_display: Some(sale_display),
        ledger_tx_id: Some(tx_id),
        ledger_memo: Some(memo),
        state_hash: String::new(),
    })
}

/// Close one business: sweep pending income to the owner and remove the
/// business with no sale payout.
pub fn close_business(
    data_dir: &Path,
    request: &BusinessIdRequest,
) -> Result<BusinessActionResult, AppError> {
    let business_id = request.business_id.trim().to_owned();
    run_action(data_dir, move |conn, save| {
        close_inner(conn, save, &business_id)
    })
}

fn close_inner(
    conn: &Connection,
    save: &mut WorldSave,
    business_id: &str,
) -> Result<BusinessNotice, AppError> {
    let index = save
        .businesses
        .iter()
        .position(|business| business.id == business_id)
        .ok_or_else(|| WorldError::Plain(format!("Business {business_id} was not found.")))?;
    let (payer, payer_label) = payer_for_business(save, index)?;
    let business = save.businesses[index].clone();
    let tick = save.tick;
    let now_ms = save.now_ms;
    let actor = save.character.id.clone();
    let pending_account = business_pending_account(business_id);
    let pending_cents = balance_or_zero(&save.ledger, &pending_account);
    let mut tx_id = None;
    let mut memo = None;
    if pending_cents > 0 {
        let pending_tx = format!("business-{business_id}-close-pending");
        let pending_memo = format!("Business close pending income: {}", business.name);
        post_transfer(
            &mut save.ledger,
            conn,
            &TransferRequest {
                tx_id: &pending_tx,
                key: &pending_tx,
                from: &pending_account,
                to: &payer,
                cents: pending_cents,
                kind: "business_close_pending",
                memo: &pending_memo,
                tick,
                created_utc_ms: now_ms,
                actor_id: &actor,
            },
        )?;
        tx_id = Some(pending_tx);
        memo = Some(pending_memo);
    }
    save.businesses.remove(index);
    save.business_staff.remove(business_id);
    save.business_role_staff.remove(business_id);
    delete_business(conn, business_id)?;
    let pending_note = if pending_cents > 0 {
        format!(
            " Pending income of {} moved to the {payer_label}.",
            format_cents(pending_cents)
        )
    } else {
        String::new()
    };
    push_activity(
        save,
        tick,
        "business",
        "briefcase",
        "crimson",
        "Business closed",
        &format!(
            "{} is closed and removed. No sale payout was paid.{pending_note}",
            business.name
        ),
    );
    push_notification(
        save,
        conn,
        tick,
        &format!("business-closed-{business_id}"),
        "business",
        &format!("Business closed: {}", business.name),
    )?;
    Ok(BusinessNotice {
        action: "close".to_owned(),
        business_id: business_id.to_owned(),
        title: format!("Closed {}", business.name),
        message: format!(
            "{} is closed and removed from your holdings. No sale payout was paid.{pending_note}",
            business.name
        ),
        amount_display: None,
        ledger_tx_id: tx_id,
        ledger_memo: memo,
        state_hash: String::new(),
    })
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

pub(crate) fn collect_inner(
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
