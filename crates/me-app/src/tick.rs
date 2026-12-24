//! Tick pipeline: advance the world against the real clock, one 60 second tick
//! at a time, with the 8 hour offline cap from `me-core::time`.
//!
//! Each tick applies what the rules crate already models:
//! - crime cooldowns expire when their ready tick is reached,
//! - a jail term ends when its release tick is reached,
//! - at a day boundary: daily business and property income is posted through
//!   the ledger, rival businesses earn and spend through their own pools, guard
//!   wages are paid, rivals claim, upgrade or raid, and heat decays,
//! - world events end when their end tick is reached.
//!
//! The same tick function is used for live refresh and for offline catch-up,
//! so a world saved 3 hours ago reaches the same state as one ticked live.

use me_content::seed_pack;
use me_core::police::decay_heat;
use me_core::time::{TICK_MS, TICKS_PER_DAY, Tick, UtcMs, WorldClock};
use me_store::WorldStore;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::ledger_ops::{
    SINK_ACCOUNT, TransferRequest, balance_or_zero, business_pending_account, ensure_income_source,
    ensure_pending, ensure_sink, persist_world, post_transfer, property_pending_account,
    push_activity, push_notification,
};
use crate::proof::AppError;
use crate::world::{
    WorldError, WorldSave, business_role_income, district_opportunity_with_adjacency, format_cents,
    format_duration, role_counts_for, role_total,
};

/// Maximum number of ticks one catch-up may process (8 hours).
pub const OFFLINE_CAP_TICKS: u64 = me_core::time::OFFLINE_CAP_TICKS;

/// What one clock update did. Stored next to the load info and shown on screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvanceInfo {
    /// Ticks processed in this update (0..=480).
    pub advanced_ticks: u64,
    /// True when the wall clock passed more than the 8 hour cap.
    pub offline_capped: bool,
    /// Ticks that passed on the wall clock but were dropped by the cap.
    pub skipped_ticks: u64,
    /// True when the target time was behind the world's high-water mark.
    pub rollback: bool,
    /// World events that ended during this update.
    pub events_ended: u32,
    /// Daily income posted to holding accounts during this update, in cents.
    pub income_posted_cents: i64,
    /// Crime cooldowns that expired during this update.
    pub cooldowns_expired: u32,
    /// True when the character left jail during this update.
    pub jail_released: bool,
    /// Heat removed by daily decay during this update.
    pub heat_decayed: u32,
    /// Helpers that gained a skill rank during this update.
    pub helpers_trained: u32,
    /// Helper wages paid from the wallet at day boundaries during this update, in cents.
    pub wages_paid_cents: i64,
    /// Helpers that left because their daily wage could not be paid.
    pub helpers_departed: u32,
    /// Business payroll paid from owner accounts at day boundaries, in cents.
    pub payroll_paid_cents: i64,
    /// Business role staff that left because their daily wage could not be paid.
    pub roles_departed: u32,
}

impl AdvanceInfo {
    /// Nothing moved.
    pub fn none() -> Self {
        Self {
            advanced_ticks: 0,
            offline_capped: false,
            skipped_ticks: 0,
            rollback: false,
            events_ended: 0,
            income_posted_cents: 0,
            cooldowns_expired: 0,
            jail_released: false,
            heat_decayed: 0,
            helpers_trained: 0,
            wages_paid_cents: 0,
            helpers_departed: 0,
            payroll_paid_cents: 0,
            roles_departed: 0,
        }
    }

    /// Plain sentence about the catch-up, when there is something to say.
    pub fn label(&self) -> Option<String> {
        if self.rollback || self.advanced_ticks == 0 {
            return None;
        }
        if self.offline_capped {
            return Some(format!(
                "The world moved forward {} ticks ({}) and stopped at the 8 hour offline cap. \
                 {} ticks passed on the wall clock and were skipped.",
                self.advanced_ticks,
                format_duration(self.advanced_ticks * 60),
                self.skipped_ticks
            ));
        }
        if self.advanced_ticks >= 5 {
            return Some(format!(
                "The world moved forward {} ticks ({}) while you were away.",
                self.advanced_ticks,
                format_duration(self.advanced_ticks * 60)
            ));
        }
        None
    }
}

#[derive(Default)]
struct TickDelta {
    events_ended: u32,
    income_cents: i64,
    cooldowns_expired: u32,
    jail_released: bool,
    heat_decayed: u32,
    helpers_trained: u32,
    wages_paid_cents: i64,
    helpers_departed: u32,
    payroll_paid_cents: i64,
    roles_departed: u32,
}

/// Advance `save` toward `target_now_ms`, one tick at a time, applying every
/// due effect. Does not persist; the caller decides when to save.
pub fn advance_world(
    store: &WorldStore,
    save: &mut WorldSave,
    target_now_ms: u64,
) -> Result<AdvanceInfo, AppError> {
    let conn = store.connection()?;
    advance_with_conn(conn, save, target_now_ms)
}

/// Same as `advance_world` with a borrowed connection.
pub fn advance_with_conn(
    conn: &Connection,
    save: &mut WorldSave,
    target_now_ms: u64,
) -> Result<AdvanceInfo, AppError> {
    let mut clock = WorldClock::new(
        Tick::from_ticks(save.tick),
        UtcMs::from_ms(save.now_ms),
        UtcMs::from_ms(save.max_seen_ms),
    );
    let caught = clock
        .catch_up(UtcMs::from_ms(target_now_ms))
        .map_err(|error| WorldError::Content(format!("world clock: {error}")))?;

    let mut info = AdvanceInfo::none();
    info.rollback = caught.rollback;
    info.offline_capped = caught.skipped_ticks > 0;
    info.skipped_ticks = caught.skipped_ticks;
    info.advanced_ticks = caught.credited_ticks;

    // A finished run is frozen: no more ticks move it.
    if save.run_end.is_some() {
        return Ok(info);
    }

    // A rollback or a zero-tick update leaves the save untouched, so its
    // canonical hash stays identical between calls.
    if !caught.rollback && caught.credited_ticks > 0 {
        let start_tick = save.tick;
        for step in 1..=caught.credited_ticks {
            let tick = start_tick + step;
            let delta = apply_tick(conn, save, tick)?;
            info.events_ended += delta.events_ended;
            info.income_posted_cents += delta.income_cents;
            info.cooldowns_expired += delta.cooldowns_expired;
            info.jail_released |= delta.jail_released;
            info.heat_decayed += delta.heat_decayed;
            info.helpers_trained += delta.helpers_trained;
            info.wages_paid_cents += delta.wages_paid_cents;
            info.helpers_departed += delta.helpers_departed;
            info.payroll_paid_cents += delta.payroll_paid_cents;
            info.roles_departed += delta.roles_departed;
        }
        save.tick = clock.tick().ticks();
        save.now_ms = clock.now_ms().ms();
        save.max_seen_ms = clock.max_seen_ms().ms();
    }
    Ok(info)
}

/// Advance toward the real clock and persist the new time and hash when the
/// world moved (or when the payload was upgraded). Returns the info and hash.
pub fn advance_and_persist(
    store: &mut WorldStore,
    save: &mut WorldSave,
    data_dir: &std::path::Path,
    target_now_ms: u64,
    force_save: bool,
) -> Result<(AdvanceInfo, String), AppError> {
    let info = {
        let conn = store.connection()?;
        advance_with_conn(conn, save, target_now_ms)?
    };
    let hash = if info.advanced_ticks > 0 || force_save {
        persist_world(store, save, data_dir)?
    } else {
        me_core::hash_canonical(save)
            .map_err(|error| WorldError::Content(error.to_string()))?
            .to_hex()
    };
    Ok((info, hash))
}

/// Apply every effect that belongs to world tick `tick`.
fn apply_tick(conn: &Connection, save: &mut WorldSave, tick: u64) -> Result<TickDelta, AppError> {
    let mut delta = TickDelta::default();

    // 0. Energy returns one point per tick up to the current maximum.
    let energy_max = crate::campaign::energy_max(save);
    if save.energy < energy_max {
        save.energy = save
            .energy
            .saturating_add(crate::campaign::ENERGY_PER_TICK)
            .min(energy_max);
    }

    // 1. Crime cooldowns expire when their ready tick is reached.
    let before = save.crime_cooldowns.len();
    save.crime_cooldowns.retain(|_, ready_at| *ready_at > tick);
    delta.cooldowns_expired = u32::try_from(before - save.crime_cooldowns.len()).unwrap_or(0);

    // 2. A jail term ends when its release tick is reached.
    if save.character.jail_until_tick > 0 && tick >= save.character.jail_until_tick {
        save.character.jail_until_tick = 0;
        delta.jail_released = true;
        push_activity(
            save,
            tick,
            "police",
            "shield",
            "police",
            "Released from jail",
            "Your jail term ended. You are free to work again.",
        );
        push_notification(
            save,
            conn,
            tick,
            &format!("release-{tick}"),
            "police",
            "Released from jail",
        )?;
        conn.execute(
            "UPDATE characters SET jail_until_tick = NULL, updated_tick = ?1 WHERE id = ?2",
            rusqlite::params![i64::try_from(tick).unwrap_or(i64::MAX), save.character.id],
        )
        .map_err(me_store::StoreError::from)?;
    }

    // 2b. Helpers train on the job: one skill rank per training period.
    let trained = crate::crew::advance_helper_training(save, tick);
    delta.helpers_trained = trained;

    // 3. Day boundary: daily income through the ledger and daily heat decay.
    if tick.is_multiple_of(TICKS_PER_DAY) {
        delta.income_cents = post_daily_income(conn, save, tick)?;
        // Rival businesses earn daily income into their own pools through the
        // same ledger source and pay payroll from those pools.
        crate::rivals::post_rival_income(conn, save, tick)?;
        let (payroll_paid, roles_departed) = pay_business_payroll(conn, save, tick)?;
        delta.payroll_paid_cents = payroll_paid;
        delta.roles_departed = roles_departed;
        let (wages_paid, helpers_departed) = crate::crew::pay_helper_wages(conn, save, tick)?;
        delta.wages_paid_cents = wages_paid;
        delta.helpers_departed = helpers_departed;
        // Loyalty follows the payday: paying wages on time builds confidence,
        // unpaid wages tear it down, and a day in jail shakes the crew.
        if helpers_departed > 0 || roles_departed > 0 {
            crate::world::adjust_loyalty(save, -1_500);
        } else if wages_paid > 0 || payroll_paid > 0 {
            crate::world::adjust_loyalty(save, 200);
        }
        if save.character.jail_until_tick > tick {
            crate::world::adjust_loyalty(save, -300);
        }
        // Respect grows with every district the crew holds through the day.
        let held_districts = i64::try_from(
            save.districts
                .iter()
                .filter(|district| district.controller_type == "org")
                .count(),
        )
        .unwrap_or(0);
        crate::world::adjust_respect(save, held_districts);
        // Guard posts charge their daily wage before raids are planned.
        crate::rivals::pay_guard_wages(conn, save, tick)?;
        let before_heat = save.character.heat;
        save.character.heat = decay_heat(save.character.heat, TICKS_PER_DAY, 0)
            .map_err(|error| WorldError::Content(format!("heat decay: {error}")))?;
        delta.heat_decayed = before_heat.saturating_sub(save.character.heat);
        // Rival crews decide claims, upgrades and at most one raid for the new
        // day. This runs inside the day boundary so offline catch-up and live
        // ticks reach one state.
        crate::rivals::run_rival_day(conn, save, tick)?;
        // District heat cools, investigations advance and due raids hit.
        crate::police::run_police_day(conn, save, tick)?;
        // End conditions, hold streaks, clean days and milestones for the day.
        let served_jail_day =
            save.character.jail_until_tick > 0 && save.character.jail_until_tick >= tick;
        crate::run::run_end_day(conn, save, tick, served_jail_day)?;
    }

    // 4. World events end at their end tick.
    let finished: Vec<(String, String)> = save
        .events
        .iter()
        .filter(|event| event.ends_tick <= tick)
        .map(|event| (event.def_id.clone(), event.name.clone()))
        .collect();
    for (def_id, name) in finished {
        save.events.retain(|event| event.def_id != def_id);
        delta.events_ended += 1;
        push_activity(
            save,
            tick,
            "event",
            "calendar",
            "neutral",
            &format!("{name} ended"),
            "The event is over. Its effects are gone.",
        );
    }
    Ok(delta)
}

/// Post daily income for owned businesses and properties into their holding
/// accounts, and record the day in `business_ledger_daily`. Business income is
/// posted before payroll; payroll is charged separately by `pay_business_payroll`.
/// Returns the total posted income (not net of payroll).
fn post_daily_income(conn: &Connection, save: &mut WorldSave, tick: u64) -> Result<i64, AppError> {
    let pack = seed_pack();
    let day = me_core::time::day_of(Tick::from_ticks(tick));
    let org_id = save.organization.as_ref().map(|org| org.id.clone());

    // Businesses: income before payroll goes to holding; personal and crew
    // businesses use the same destination as before for collection.
    struct DailyBusiness {
        business_id: String,
        name: String,
        def_id: String,
        tier: u8,
        district_id: String,
        posted_cents: i64,
        wages_cents: i64,
        net_cents: i64,
        gross_cents: i64,
        upkeep_cents: i64,
    }
    let jailed = save.character.jail_until_tick > tick;
    let crew_running = jailed && save.crew_running_until_tick > tick;
    let crew_share_bps = if jailed {
        if crew_running {
            i64::from(me_content::catalogue::JAIL_CREW_INCOME_SHARE_BPS)
        } else {
            0
        }
    } else {
        10_000
    };
    let income_bonus_bps = i64::from(crate::campaign::income_bonus_bps(save));
    let mut jobs: Vec<DailyBusiness> = Vec::new();
    for business in &save.businesses {
        if business.status != "operating" {
            continue;
        }
        if save
            .business_shutdowns
            .get(&business.id)
            .is_some_and(|until| *until > tick)
        {
            continue;
        }
        let Some(def) = pack.businesses.iter().find(|def| def.id == business.def_id) else {
            continue;
        };
        let owned = (business.owner_type == "character" && business.owner_id == save.character.id)
            || (business.owner_type == "org" && Some(&business.owner_id) == org_id.as_ref());
        if !owned {
            continue;
        }
        let counts = role_counts_for(save, business, def);
        if role_total(&counts) == 0 {
            continue;
        }
        let opportunity = district_opportunity_with_adjacency(&pack, save, &business.district_id);
        let income = business_role_income(def, business.tier, &counts, opportunity)?;
        if income.income_posted_cents <= 0 {
            continue;
        }
        let scaled = |cents: i64| {
            cents
                .saturating_mul(crew_share_bps)
                .saturating_mul(10_000 + income_bonus_bps)
                / 100_000_000
        };
        let posted_cents = scaled(income.income_posted_cents);
        if posted_cents <= 0 {
            continue;
        }
        jobs.push(DailyBusiness {
            business_id: business.id.clone(),
            name: business.name.clone(),
            def_id: business.def_id.clone(),
            tier: business.tier,
            district_id: business.district_id.clone(),
            posted_cents,
            wages_cents: scaled(income.wages_cents),
            net_cents: scaled(income.net_cents),
            gross_cents: scaled(income.gross_cents),
            upkeep_cents: income.upkeep_cents,
        });
    }

    let mut total = 0i64;
    for job in jobs {
        let pending = business_pending_account(&job.business_id);
        ensure_income_source(&mut save.ledger, conn)?;
        ensure_pending(&mut save.ledger, conn, &pending)?;
        let tx_id = format!("tick-{tick}-biz-{}", job.business_id);
        let memo = format!("{} daily income", job.name);
        post_transfer(
            &mut save.ledger,
            conn,
            &TransferRequest {
                tx_id: &tx_id,
                key: &tx_id,
                from: crate::ledger_ops::INCOME_SOURCE,
                to: &pending,
                cents: job.posted_cents,
                kind: "business_income",
                memo: &memo,
                tick,
                created_utc_ms: tick.saturating_mul(TICK_MS),
                actor_id: &save.character.id,
            },
        )?;
        let _ = (&job.def_id, job.tier, &job.district_id);
        conn.execute(
            "INSERT OR REPLACE INTO business_ledger_daily (
                business_id, day, gross_cents, upkeep_cents, wages_cents, tax_cents, net_cents
             ) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)",
            rusqlite::params![
                job.business_id,
                i64::try_from(day).unwrap_or(i64::MAX),
                job.gross_cents,
                job.upkeep_cents,
                job.wages_cents,
                job.net_cents
            ],
        )
        .map_err(me_store::StoreError::from)?;
        total += job.posted_cents;
    }

    // Expire leases that ended at or before this day boundary.
    let expired: Vec<String> = save
        .property_leases
        .iter()
        .filter(|(_, lease)| lease.ends_tick <= tick)
        .map(|(id, _)| id.clone())
        .collect();
    for property_id in expired {
        save.property_leases.remove(&property_id);
        let name = save
            .properties
            .iter()
            .find(|p| p.id == property_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| property_id.clone());
        push_activity(
            save,
            tick,
            "property",
            "home",
            "neutral",
            "Property lease ended",
            &format!("The {name} lease ended. Rent stops."),
        );
    }

    // Properties: leased properties post rent; unleased income properties post
    // their normal daily income. Both wait in the property holding account.
    let mut property_jobs: Vec<(String, String, i64, &'static str, String)> = Vec::new();
    for property in &save.properties {
        let Some(def) = pack.properties.iter().find(|p| p.id == property.def_id) else {
            continue;
        };
        let owned = (property.owner_type == "character" && property.owner_id == save.character.id)
            || (property.owner_type == "org" && Some(&property.owner_id) == org_id.as_ref());
        if !owned {
            continue;
        }
        if let Some(lease) = save.property_leases.get(&property.id) {
            if lease.ends_tick > tick && lease.rent_cents_per_day > 0 {
                property_jobs.push((
                    property.id.clone(),
                    property.name.clone(),
                    lease.rent_cents_per_day,
                    "property_lease_rent",
                    format!("{} lease rent", property.name),
                ));
            }
            continue;
        }
        if def.income_cents_per_day > 0 {
            property_jobs.push((
                property.id.clone(),
                property.name.clone(),
                def.income_cents_per_day,
                "property_income",
                format!("{} daily income", property.name),
            ));
        }
    }
    for (property_id, _name, income_cents, kind, memo) in property_jobs {
        let income_cents = income_cents.saturating_mul(10_000 + income_bonus_bps) / 10_000;
        let pending = property_pending_account(&property_id);
        ensure_income_source(&mut save.ledger, conn)?;
        ensure_pending(&mut save.ledger, conn, &pending)?;
        let tx_id = format!("tick-{tick}-prop-{property_id}");
        post_transfer(
            &mut save.ledger,
            conn,
            &TransferRequest {
                tx_id: &tx_id,
                key: &tx_id,
                from: crate::ledger_ops::INCOME_SOURCE,
                to: &pending,
                cents: income_cents,
                kind,
                memo: &memo,
                tick,
                created_utc_ms: tick.saturating_mul(TICK_MS),
                actor_id: &save.character.id,
            },
        )?;
        total += income_cents;
    }

    if total > 0 {
        push_activity(
            save,
            tick,
            "business",
            "briefcase",
            "green",
            "Daily income posted",
            &format!(
                "{} from your businesses and properties is waiting to be collected.",
                format_cents(total)
            ),
        );
    }
    Ok(total)
}

/// Charge daily business payroll from each owner's payer account through the
/// ledger. A role member whose full wage cannot be paid receives what is left
/// and leaves the business. Returns (paid cents, departed role staff).
fn pay_business_payroll(
    conn: &Connection,
    save: &mut WorldSave,
    tick: u64,
) -> Result<(i64, u32), AppError> {
    let pack = seed_pack();
    let org_id = save.organization.as_ref().map(|org| org.id.clone());
    let wallet = save.character.cash_account.clone();
    let actor = save.character.id.clone();
    let now_ms = tick.saturating_mul(TICK_MS);
    let mut paid_total = 0i64;
    let mut departed_total = 0u32;

    let business_ids: Vec<String> = save.businesses.iter().map(|b| b.id.clone()).collect();
    for business_id in business_ids {
        let Some(index) = save
            .businesses
            .iter()
            .position(|business| business.id == business_id)
        else {
            continue;
        };
        let business = save.businesses[index].clone();
        let Some(def) = pack
            .businesses
            .iter()
            .find(|def| def.id == business.def_id)
            .cloned()
        else {
            continue;
        };
        let payer = if business.owner_type == "character" && business.owner_id == save.character.id
        {
            Some(wallet.clone())
        } else if business.owner_type == "org" && Some(&business.owner_id) == org_id.as_ref() {
            Some(format!("org:{}", business.owner_id))
        } else {
            None
        };
        let Some(payer) = payer else {
            continue;
        };
        let mut counts = role_counts_for(save, &business, &def);
        let mut changed = false;
        for role in &def.roles {
            let wage = role.wage_cents_per_day;
            if wage <= 0 {
                continue;
            }
            let mut staff = counts.get(&role.id).copied().unwrap_or(0);
            let original = staff;
            for member in 1..=original {
                let balance = balance_or_zero(&save.ledger, &payer);
                let pay = balance.min(wage);
                if pay > 0 {
                    ensure_sink(&mut save.ledger, conn)?;
                    let tx_id = format!("tick-{tick}-payroll-{business_id}-{}-{member}", role.id);
                    let memo = format!("Business payroll: {} — {}", business.name, role.name);
                    post_transfer(
                        &mut save.ledger,
                        conn,
                        &TransferRequest {
                            tx_id: &tx_id,
                            key: &tx_id,
                            from: &payer,
                            to: SINK_ACCOUNT,
                            cents: pay,
                            kind: "business_payroll",
                            memo: &memo,
                            tick,
                            created_utc_ms: now_ms,
                            actor_id: &actor,
                        },
                    )?;
                    paid_total += pay;
                }
                if pay < wage {
                    staff = staff.saturating_sub(1);
                    changed = true;
                    departed_total += 1;
                    push_activity(
                        save,
                        tick,
                        "business",
                        "briefcase",
                        "crimson",
                        "Role left the business",
                        &format!(
                            "{}: one {} left because the {}/day wage could not be paid.",
                            business.name,
                            role.name,
                            format_cents(wage)
                        ),
                    );
                }
            }
            if staff == 0 {
                counts.remove(&role.id);
            } else {
                counts.insert(role.id.clone(), staff);
            }
        }
        if changed {
            let total_staff = role_total(&counts);
            save.business_role_staff
                .insert(business_id.clone(), counts.clone());
            save.business_staff.insert(business_id.clone(), total_staff);
            let opportunity =
                district_opportunity_with_adjacency(&pack, save, &business.district_id);
            let net = business_role_income(&def, business.tier, &counts, opportunity)?.net_cents;
            save.businesses[index].net_cents_per_day = net;
        }
    }
    if paid_total > 0 {
        push_activity(
            save,
            tick,
            "business",
            "briefcase",
            "gold",
            "Business payroll paid",
            &format!(
                "{} paid to business staff at the day boundary.",
                format_cents(paid_total)
            ),
        );
    }
    Ok((paid_total, departed_total))
}

/// Pending income for a business, read straight from the save ledger.
pub fn business_pending_cents(save: &WorldSave, business_id: &str) -> i64 {
    balance_or_zero(&save.ledger, &business_pending_account(business_id))
}

/// Pending income for a property, read straight from the save ledger.
pub fn property_pending_cents(save: &WorldSave, property_id: &str) -> i64 {
    balance_or_zero(&save.ledger, &property_pending_account(property_id))
}
