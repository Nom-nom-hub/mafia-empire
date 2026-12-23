//! Accounts, ledger transactions and double-entry postings.

use rusqlite::{Connection, OptionalExtension, params};

use crate::StoreError;

/// Posting direction. Debit raises the balance, credit lowers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Debit,
    Credit,
}

impl Direction {
    fn as_str(self) -> &'static str {
        match self {
            Self::Debit => "debit",
            Self::Credit => "credit",
        }
    }

    fn parse(text: &str) -> Result<Self, StoreError> {
        match text {
            "debit" => Ok(Self::Debit),
            "credit" => Ok(Self::Credit),
            other => Err(StoreError::Ledger(format!(
                "unknown ledger direction '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountRow {
    pub id: String,
    pub kind: String,
    pub owner_type: Option<String>,
    pub owner_id: Option<String>,
    pub balance_cents: i64,
    pub credit_limit_cents: i64,
    pub balance_version: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPosting {
    pub account_id: String,
    pub direction: Direction,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTransaction {
    pub id: String,
    pub tick: i64,
    pub created_utc_ms: i64,
    pub kind: String,
    pub actor_type: Option<String>,
    pub actor_id: Option<String>,
    pub ref_type: Option<String>,
    pub ref_id: Option<String>,
    pub idempotency_key: String,
    pub memo: Option<String>,
    pub postings: Vec<NewPosting>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryRow {
    pub id: i64,
    pub tx_id: String,
    pub account_id: String,
    pub direction: Direction,
    pub amount_cents: i64,
}

/// Open a new account with a zero balance and a credit limit.
pub fn open_account(
    conn: &Connection,
    id: &str,
    kind: &str,
    owner_type: Option<&str>,
    owner_id: Option<&str>,
    credit_limit_cents: i64,
) -> Result<(), StoreError> {
    if id.trim().is_empty() {
        return Err(StoreError::Ledger("account id is empty".to_owned()));
    }
    if credit_limit_cents < 0 {
        return Err(StoreError::Ledger(
            "credit limit must not be negative".to_owned(),
        ));
    }
    conn.execute(
        "INSERT INTO accounts (id, kind, owner_type, owner_id, balance_cents, credit_limit_cents)
         VALUES (?1, ?2, ?3, ?4, 0, ?5)",
        params![id, kind, owner_type, owner_id, credit_limit_cents],
    )?;
    Ok(())
}

/// Read one account.
pub fn get_account(conn: &Connection, id: &str) -> Result<AccountRow, StoreError> {
    conn.query_row(
        "SELECT id, kind, owner_type, owner_id, balance_cents, credit_limit_cents, balance_version
         FROM accounts WHERE id = ?1",
        params![id],
        |row| {
            Ok(AccountRow {
                id: row.get(0)?,
                kind: row.get(1)?,
                owner_type: row.get(2)?,
                owner_id: row.get(3)?,
                balance_cents: row.get(4)?,
                credit_limit_cents: row.get(5)?,
                balance_version: row.get(6)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| StoreError::NotFound {
        table: "accounts",
        id: id.to_owned(),
    })
}

/// Cached balance of one account.
pub fn account_balance(conn: &Connection, id: &str) -> Result<i64, StoreError> {
    Ok(get_account(conn, id)?.balance_cents)
}

/// Store a balanced transaction and update every account balance atomically.
///
/// Rules: at least two postings, every amount positive, total debits equal
/// total credits, every account exists, and no balance may go below minus its
/// credit limit. On any error nothing is stored.
pub fn post(conn: &Connection, tx: &NewTransaction) -> Result<(), StoreError> {
    if tx.id.trim().is_empty() || tx.kind.trim().is_empty() || tx.idempotency_key.trim().is_empty()
    {
        return Err(StoreError::Ledger(
            "transaction id, kind and idempotency key must not be empty".to_owned(),
        ));
    }
    if tx.postings.len() < 2 {
        return Err(StoreError::Ledger(
            "a double-entry transaction needs at least two postings".to_owned(),
        ));
    }
    let mut debits: i128 = 0;
    let mut credits: i128 = 0;
    for posting in &tx.postings {
        if posting.account_id.trim().is_empty() {
            return Err(StoreError::Ledger("posting account is empty".to_owned()));
        }
        if posting.amount_cents <= 0 {
            return Err(StoreError::Ledger(
                "posting amount must be positive".to_owned(),
            ));
        }
        match posting.direction {
            Direction::Debit => debits += i128::from(posting.amount_cents),
            Direction::Credit => credits += i128::from(posting.amount_cents),
        }
    }
    if debits != credits {
        return Err(StoreError::Ledger(format!(
            "unbalanced transaction: debits {debits} != credits {credits}"
        )));
    }

    let db_tx = conn.unchecked_transaction()?;
    let exists: Option<String> = db_tx
        .query_row(
            "SELECT id FROM ledger_transactions WHERE idempotency_key = ?1",
            params![tx.idempotency_key],
            |row| row.get(0),
        )
        .optional()?;
    if exists.is_some() {
        return Err(StoreError::Ledger(format!(
            "duplicate idempotency key '{}'",
            tx.idempotency_key
        )));
    }

    db_tx.execute(
        "INSERT INTO ledger_transactions (
            id, tick, created_utc_ms, kind, actor_type, actor_id,
            ref_type, ref_id, idempotency_key, memo
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            tx.id,
            tx.tick,
            tx.created_utc_ms,
            tx.kind,
            tx.actor_type,
            tx.actor_id,
            tx.ref_type,
            tx.ref_id,
            tx.idempotency_key,
            tx.memo
        ],
    )?;

    for posting in &tx.postings {
        let account = get_account(&db_tx, &posting.account_id)?;
        let signed: i128 = match posting.direction {
            Direction::Debit => i128::from(posting.amount_cents),
            Direction::Credit => -i128::from(posting.amount_cents),
        };
        let next = i128::from(account.balance_cents) + signed;
        if next < -i128::from(account.credit_limit_cents) {
            db_tx.execute("ROLLBACK", [])?;
            return Err(StoreError::Ledger(format!(
                "account '{}' would go below its credit limit (balance {}, limit {})",
                account.id, account.balance_cents, account.credit_limit_cents
            )));
        }
        db_tx.execute(
            "INSERT INTO ledger_entries (tx_id, account_id, direction, amount_cents)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                tx.id,
                posting.account_id,
                posting.direction.as_str(),
                posting.amount_cents
            ],
        )?;
        db_tx.execute(
            "UPDATE accounts
             SET balance_cents = balance_cents + ?1, balance_version = balance_version + 1
             WHERE id = ?2",
            params![signed as i64, posting.account_id],
        )?;
    }

    db_tx.commit()?;
    Ok(())
}

/// All entries of one transaction, in insertion order.
pub fn entries_for_tx(conn: &Connection, tx_id: &str) -> Result<Vec<EntryRow>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, tx_id, account_id, direction, amount_cents
         FROM ledger_entries WHERE tx_id = ?1 ORDER BY id",
    )?;
    let rows = stmt.query_map(params![tx_id], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, i64>(4)?,
        ))
    })?;
    let mut entries = Vec::new();
    for row in rows {
        let (id, tx_id, account_id, direction, amount_cents) = row?;
        entries.push(EntryRow {
            id,
            tx_id,
            account_id,
            direction: Direction::parse(&direction)?,
            amount_cents,
        });
    }
    Ok(entries)
}

/// Entry count for one account.
pub fn entry_count_for_account(conn: &Connection, account_id: &str) -> Result<u64, StoreError> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM ledger_entries WHERE account_id = ?1",
        params![account_id],
        |row| row.get(0),
    )?;
    Ok(count.max(0) as u64)
}

fn scalar_i64(conn: &Connection, sql: &str, alias: &str) -> Result<i64, StoreError> {
    let value: Option<i64> = conn.query_row(sql, [], |row| row.get(0))?;
    value.ok_or_else(|| StoreError::LedgerMismatch(format!("{alias} returned NULL")))
}

/// Check every ledger invariant in the database.
///
/// 1. Total debits equal total credits (world balance sums to zero).
/// 2. Each transaction has equal debits and credits.
/// 3. Each cached account balance equals its ledger entries.
/// 4. No account is below its credit limit.
pub fn ledger_check(conn: &Connection) -> Result<(), StoreError> {
    let mut stmt = conn.prepare(
        "SELECT tx_id,
                COALESCE(SUM(CASE WHEN direction = 'debit' THEN amount_cents ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN direction = 'credit' THEN amount_cents ELSE 0 END), 0)
         FROM ledger_entries GROUP BY tx_id ORDER BY tx_id",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, i64>(2)?,
        ))
    })?;
    for row in rows {
        let (tx_id, debits, credits) = row?;
        if debits != credits {
            return Err(StoreError::LedgerMismatch(format!(
                "transaction '{tx_id}' has debits {debits} and credits {credits}"
            )));
        }
    }

    let mut stmt = conn.prepare(
        "SELECT a.id, a.balance_cents, a.credit_limit_cents,
                COALESCE((SELECT SUM(CASE WHEN e.direction = 'debit'
                                          THEN e.amount_cents ELSE -e.amount_cents END)
                          FROM ledger_entries e WHERE e.account_id = a.id), 0)
         FROM accounts a ORDER BY a.id",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, i64>(3)?,
        ))
    })?;
    for row in rows {
        let (id, balance, limit, computed) = row?;
        if balance != computed {
            return Err(StoreError::LedgerMismatch(format!(
                "account '{id}' has balance {balance} but ledger entries sum to {computed}"
            )));
        }
        if balance < -limit {
            return Err(StoreError::LedgerMismatch(format!(
                "account '{id}' balance {balance} is below its credit limit -{limit}"
            )));
        }
    }

    let total_debits = scalar_i64(
        conn,
        "SELECT COALESCE(SUM(amount_cents), 0) FROM ledger_entries WHERE direction = 'debit'",
        "total debits",
    )?;
    let total_credits = scalar_i64(
        conn,
        "SELECT COALESCE(SUM(amount_cents), 0) FROM ledger_entries WHERE direction = 'credit'",
        "total credits",
    )?;
    if total_debits != total_credits {
        return Err(StoreError::LedgerMismatch(format!(
            "world debits {total_debits} != credits {total_credits}"
        )));
    }
    Ok(())
}
