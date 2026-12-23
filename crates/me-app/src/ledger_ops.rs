//! Shared money and persistence helpers for the solo world.
//!
//! Every money move goes through the in-save `Ledger` and the SQLite mirror in
//! one step, so the canonical hash, the ledger balance cache and the database
//! postings always agree.

use std::path::Path;

use me_core::{AccountId, Ledger, MoneyCents};
use me_store::WorldStore;
use me_store::repo::ledger::{Direction, NewPosting, NewTransaction, post};
use rusqlite::Connection;

use crate::proof::AppError;
use crate::world::{ActivitySave, WorldError, WorldSave, backup_dir, write_world};

/// Income source account: crime rewards and daily business income are booked
/// against it so every posting balances.
pub const INCOME_SOURCE: &str = "source:income";

/// Sink account: money that leaves the game (fees, training, wages, upgrades).
pub const SINK_ACCOUNT: &str = "source:sink";

/// Account id that holds a business's daily income until the player collects it.
pub fn business_pending_account(business_id: &str) -> String {
    format!("{business_id}:pending")
}

/// Account id that holds a property's daily income until it is collected.
pub fn property_pending_account(property_id: &str) -> String {
    format!("{property_id}:pending")
}

/// Open an account in the save ledger and the database mirror when missing.
pub fn ensure_account(
    ledger: &mut Ledger,
    conn: &Connection,
    id: &str,
    kind: &str,
    owner_type: Option<&str>,
    owner_id: Option<&str>,
    credit_limit_cents: i64,
) -> Result<(), AppError> {
    let account = AccountId::from(id);
    if !ledger.has_account(&account) {
        ledger
            .open_account(id, credit_limit_cents)
            .map_err(|error| WorldError::Content(error.to_string()))?;
    }
    conn.execute(
        "INSERT OR IGNORE INTO accounts (
            id, kind, owner_type, owner_id, city_id, balance_cents, balance_version, credit_limit_cents
         ) VALUES (?1, ?2, ?3, ?4, NULL, 0, 1, ?5)",
        rusqlite::params![id, kind, owner_type, owner_id, credit_limit_cents],
    )
    .map_err(me_store::StoreError::from)?;
    Ok(())
}

/// Ensure the income source account exists in the save and the database.
pub fn ensure_income_source(ledger: &mut Ledger, conn: &Connection) -> Result<(), AppError> {
    ensure_account(
        ledger,
        conn,
        INCOME_SOURCE,
        "source",
        None,
        None,
        i64::MAX / 2,
    )
}

/// Ensure the sink account exists in the save and the database.
pub fn ensure_sink(ledger: &mut Ledger, conn: &Connection) -> Result<(), AppError> {
    ensure_account(ledger, conn, SINK_ACCOUNT, "sink", None, None, i64::MAX / 2)
}

/// Ensure an income holding account exists in the save and the database.
pub fn ensure_pending(ledger: &mut Ledger, conn: &Connection, id: &str) -> Result<(), AppError> {
    ensure_account(ledger, conn, id, "escrow", None, None, 0)
}

/// One balanced transfer: credit `from`, debit `to`, in the save and the DB.
pub struct TransferRequest<'a> {
    pub tx_id: &'a str,
    pub key: &'a str,
    pub from: &'a str,
    pub to: &'a str,
    pub cents: i64,
    pub kind: &'a str,
    pub memo: &'a str,
    pub tick: u64,
    pub created_utc_ms: u64,
    pub actor_id: &'a str,
}

/// Post one transfer to the save ledger and mirror it into SQLite.
pub fn post_transfer(
    ledger: &mut Ledger,
    conn: &Connection,
    request: &TransferRequest<'_>,
) -> Result<(), AppError> {
    let amount = MoneyCents::from_cents(request.cents);
    ledger
        .transfer(request.tx_id, request.key, request.from, request.to, amount)
        .map_err(|error| WorldError::Content(error.to_string()))?;
    post(
        conn,
        &NewTransaction {
            id: request.tx_id.to_owned(),
            tick: i64::try_from(request.tick).unwrap_or(i64::MAX),
            created_utc_ms: i64::try_from(request.created_utc_ms).unwrap_or(i64::MAX),
            kind: request.kind.to_owned(),
            actor_type: Some("character".to_owned()),
            actor_id: Some(request.actor_id.to_owned()),
            ref_type: None,
            ref_id: None,
            idempotency_key: request.key.to_owned(),
            memo: Some(request.memo.to_owned()),
            postings: vec![
                NewPosting {
                    account_id: request.from.to_owned(),
                    direction: Direction::Credit,
                    amount_cents: request.cents,
                },
                NewPosting {
                    account_id: request.to.to_owned(),
                    direction: Direction::Debit,
                    amount_cents: request.cents,
                },
            ],
        },
    )?;
    Ok(())
}

/// Balance of an in-save account, or 0 when the account does not exist yet.
pub fn balance_or_zero(ledger: &Ledger, id: &str) -> i64 {
    ledger
        .balance(&AccountId::from(id))
        .map(|money| money.cents())
        .unwrap_or(0)
}

/// Append one activity entry to the save and keep the feed bounded.
#[allow(clippy::too_many_arguments)]
pub fn push_activity(
    save: &mut WorldSave,
    tick: u64,
    kind: &str,
    icon: &str,
    accent: &str,
    title: &str,
    detail: &str,
) {
    let id = save.next_activity_number;
    save.next_activity_number = save.next_activity_number.saturating_add(1);
    save.activity.push(ActivitySave {
        id,
        kind: kind.to_owned(),
        icon: icon.to_owned(),
        accent: accent.to_owned(),
        title: title.to_owned(),
        detail: detail.to_owned(),
        at_tick: tick,
    });
    const KEEP: usize = 80;
    if save.activity.len() > KEEP {
        let extra = save.activity.len() - KEEP;
        save.activity.drain(0..extra);
    }
}

/// Add a notification to the save and mirror it into SQLite.
pub fn push_notification(
    save: &mut WorldSave,
    conn: &Connection,
    tick: u64,
    id: &str,
    kind: &str,
    title: &str,
) -> Result<(), AppError> {
    if !save.notifications.iter().any(|n| n.id == id) {
        save.notifications.push(crate::world::NotificationSave {
            id: id.to_owned(),
            kind: kind.to_owned(),
            title: title.to_owned(),
            read: false,
        });
    }
    conn.execute(
        "INSERT OR REPLACE INTO notifications (
            id, player_id, kind, title, body_json, ref_type, ref_id, created_tick, read_utc_ms, priority
         ) VALUES (?1, ?2, ?3, ?4, '{}', NULL, NULL, ?5, NULL, 1)",
        rusqlite::params![
            id,
            save.player.player_id,
            kind,
            title,
            i64::try_from(tick).unwrap_or(i64::MAX)
        ],
    )
    .map_err(me_store::StoreError::from)?;
    Ok(())
}

/// Write the canonical save, its hash and a fresh backup. Returns the hash.
pub fn persist_world(
    store: &mut WorldStore,
    save: &mut WorldSave,
    data_dir: &Path,
) -> Result<String, AppError> {
    let hash = {
        let conn = store.connection()?;
        write_world(store, save, conn)?
    };
    store.backup(&backup_dir(data_dir))?;
    Ok(hash)
}
