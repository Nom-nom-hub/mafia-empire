//! Double-entry ledger with integer-cent money.
//!
//! Convention: `balance = debits - credits`. A normal account has a positive
//! balance. Every transaction is balanced (debits equal credits), so the sum
//! of all balances in the ledger stays at zero.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::money::MoneyCents;

/// Name of a ledger account, e.g. `character:abc`, `business:42`, `escrow`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AccountId(String);

impl AccountId {
    /// Create an account id. `post` rejects empty ids.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for AccountId {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for AccountId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl fmt::Display for AccountId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Side of a posting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// Adds to the account balance.
    Debit,
    /// Subtracts from the account balance.
    Credit,
}

/// One line of a transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Posting {
    pub account: AccountId,
    pub direction: Direction,
    pub amount: MoneyCents,
}

impl Posting {
    /// Debit line.
    pub fn debit(account: impl Into<AccountId>, amount: MoneyCents) -> Self {
        Self {
            account: account.into(),
            direction: Direction::Debit,
            amount,
        }
    }

    /// Credit line.
    pub fn credit(account: impl Into<AccountId>, amount: MoneyCents) -> Self {
        Self {
            account: account.into(),
            direction: Direction::Credit,
            amount,
        }
    }

    /// Signed effect on the account balance: +amount for debit, -amount for credit.
    pub fn signed_amount(&self) -> i128 {
        let amount = i128::from(self.amount.cents());
        match self.direction {
            Direction::Debit => amount,
            Direction::Credit => -amount,
        }
    }
}

/// A balanced set of postings. `idempotency_key` makes a retry harmless.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerTransaction {
    pub id: String,
    pub idempotency_key: String,
    pub postings: Vec<Posting>,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LedgerError {
    #[error("transaction needs at least two postings")]
    TooFewPostings,
    #[error("posting amount must be greater than zero")]
    NonPositiveAmount,
    #[error("posting account id is empty")]
    EmptyAccount,
    #[error("transaction id and idempotency key must not be empty")]
    EmptyId,
    #[error("transaction is unbalanced: debits {debits} cents, credits {credits} cents")]
    Unbalanced { debits: i64, credits: i64 },
    #[error("unknown account '{0}'")]
    UnknownAccount(String),
    #[error(
        "account '{account}' would drop to {balance} cents, below its credit limit of -{limit} cents"
    )]
    BelowCreditLimit {
        account: String,
        balance: i64,
        limit: i64,
    },
    #[error("money arithmetic overflow")]
    Overflow,
    #[error("idempotency key '{0}' was already posted")]
    DuplicateKey(String),
    #[error("credit limit must not be negative")]
    NegativeCreditLimit,
    #[error("account '{0}' already exists")]
    AccountExists(String),
}

/// Balance and credit limit of one account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountState {
    /// Debits minus credits.
    pub balance_cents: i64,
    /// Lowest allowed balance is `-credit_limit_cents`.
    pub credit_limit_cents: i64,
}

/// In-memory double-entry ledger. All maps are ordered, so the state is
/// deterministic.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    accounts: BTreeMap<AccountId, AccountState>,
    applied_keys: BTreeMap<String, String>,
}

impl Ledger {
    /// Empty ledger.
    pub fn new() -> Self {
        Self::default()
    }

    /// Open an account with a starting balance of zero.
    ///
    /// `credit_limit_cents` is how far below zero the balance may go
    /// (0 means the account may never go negative).
    pub fn open_account(
        &mut self,
        account: impl Into<AccountId>,
        credit_limit_cents: i64,
    ) -> Result<(), LedgerError> {
        let account = account.into();
        if account.as_str().is_empty() {
            return Err(LedgerError::EmptyAccount);
        }
        if credit_limit_cents < 0 {
            return Err(LedgerError::NegativeCreditLimit);
        }
        if self.accounts.contains_key(&account) {
            return Err(LedgerError::AccountExists(account.to_string()));
        }
        self.accounts.insert(
            account,
            AccountState {
                balance_cents: 0,
                credit_limit_cents,
            },
        );
        Ok(())
    }

    /// True when the account exists.
    pub fn has_account(&self, account: &AccountId) -> bool {
        self.accounts.contains_key(account)
    }

    /// Number of open accounts.
    pub fn account_count(&self) -> usize {
        self.accounts.len()
    }

    /// Balance and credit limit of one account.
    pub fn account(&self, account: &AccountId) -> Result<AccountState, LedgerError> {
        self.accounts
            .get(account)
            .copied()
            .ok_or_else(|| LedgerError::UnknownAccount(account.to_string()))
    }

    /// Current balance of one account.
    pub fn balance(&self, account: &AccountId) -> Result<MoneyCents, LedgerError> {
        Ok(MoneyCents::from_cents(self.account(account)?.balance_cents))
    }

    /// Sum of all account balances. Always zero after balanced postings.
    pub fn total_balance_cents(&self) -> i64 {
        self.accounts
            .values()
            .fold(0i64, |sum, state| sum.saturating_add(state.balance_cents))
    }

    /// True when this idempotency key was posted already.
    pub fn is_applied(&self, idempotency_key: &str) -> bool {
        self.applied_keys.contains_key(idempotency_key)
    }

    /// Id of the transaction posted under this idempotency key.
    pub fn applied_transaction_id(&self, idempotency_key: &str) -> Option<&str> {
        self.applied_keys.get(idempotency_key).map(String::as_str)
    }

    /// Validate shape and balance of a transaction without applying it.
    pub fn validate_transaction(&self, tx: &LedgerTransaction) -> Result<(), LedgerError> {
        check_transaction(tx).map(|_| ())
    }

    /// Post a transaction atomically.
    ///
    /// On error nothing changes: balances stay as they were and the
    /// idempotency key stays unused, so a corrected retry can use it.
    pub fn post(&mut self, tx: &LedgerTransaction) -> Result<(), LedgerError> {
        let totals = check_transaction(tx)?;
        if totals.debits != totals.credits {
            return Err(LedgerError::Unbalanced {
                debits: totals.debits,
                credits: totals.credits,
            });
        }
        if self.applied_keys.contains_key(&tx.idempotency_key) {
            return Err(LedgerError::DuplicateKey(tx.idempotency_key.clone()));
        }

        // Net change per account, checked against existence and credit limits.
        let mut deltas: BTreeMap<&AccountId, i128> = BTreeMap::new();
        for posting in &tx.postings {
            if !self.accounts.contains_key(&posting.account) {
                return Err(LedgerError::UnknownAccount(posting.account.to_string()));
            }
            *deltas.entry(&posting.account).or_insert(0) += posting.signed_amount();
        }

        let mut new_balances: Vec<(&AccountId, i64)> = Vec::with_capacity(deltas.len());
        for (account, delta) in &deltas {
            let state = self
                .accounts
                .get(*account)
                .ok_or_else(|| LedgerError::UnknownAccount(account.to_string()))?;
            let new_balance = i128::from(state.balance_cents) + *delta;
            if new_balance < -i128::from(state.credit_limit_cents) {
                let balance = i64::try_from(new_balance).unwrap_or(i64::MIN);
                return Err(LedgerError::BelowCreditLimit {
                    account: account.to_string(),
                    balance,
                    limit: state.credit_limit_cents,
                });
            }
            let new_balance = i64::try_from(new_balance).map_err(|_| LedgerError::Overflow)?;
            new_balances.push((*account, new_balance));
        }

        // Apply: every check passed.
        for (account, balance) in new_balances {
            match self.accounts.get_mut(account) {
                Some(state) => state.balance_cents = balance,
                None => return Err(LedgerError::UnknownAccount(account.to_string())),
            }
        }
        self.applied_keys
            .insert(tx.idempotency_key.clone(), tx.id.clone());
        Ok(())
    }

    /// Post a simple two-line transfer: credit `from`, debit `to`.
    pub fn transfer(
        &mut self,
        id: impl Into<String>,
        idempotency_key: impl Into<String>,
        from: impl Into<AccountId>,
        to: impl Into<AccountId>,
        amount: MoneyCents,
    ) -> Result<(), LedgerError> {
        self.post(&LedgerTransaction {
            id: id.into(),
            idempotency_key: idempotency_key.into(),
            postings: vec![Posting::credit(from, amount), Posting::debit(to, amount)],
        })
    }
}

struct TxTotals {
    debits: i64,
    credits: i64,
}

fn check_transaction(tx: &LedgerTransaction) -> Result<TxTotals, LedgerError> {
    if tx.id.is_empty() || tx.idempotency_key.is_empty() {
        return Err(LedgerError::EmptyId);
    }
    if tx.postings.len() < 2 {
        return Err(LedgerError::TooFewPostings);
    }
    let mut debits: i128 = 0;
    let mut credits: i128 = 0;
    for posting in &tx.postings {
        if posting.account.as_str().is_empty() {
            return Err(LedgerError::EmptyAccount);
        }
        if posting.amount.cents() <= 0 {
            return Err(LedgerError::NonPositiveAmount);
        }
        match posting.direction {
            Direction::Debit => debits += i128::from(posting.amount.cents()),
            Direction::Credit => credits += i128::from(posting.amount.cents()),
        }
    }
    let debits = i64::try_from(debits).map_err(|_| LedgerError::Overflow)?;
    let credits = i64::try_from(credits).map_err(|_| LedgerError::Overflow)?;
    Ok(TxTotals { debits, credits })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ledger_with_wallet() -> Ledger {
        let mut ledger = Ledger::new();
        ledger.open_account("source:mint", i64::MAX).expect("mint");
        ledger.open_account("wallet", 0).expect("wallet");
        ledger.open_account("bank", 0).expect("bank");
        // Mint 1,000,000 cents into the wallet.
        ledger
            .transfer(
                "tx-mint",
                "key-mint",
                "source:mint",
                "wallet",
                MoneyCents::from_cents(1_000_000),
            )
            .expect("mint transfer");
        ledger
    }

    #[test]
    fn opening_accounts_checks_ids_and_limits() {
        let mut ledger = Ledger::new();
        ledger.open_account("a", 0).expect("open");
        assert!(ledger.has_account(&AccountId::from("a")));
        assert_eq!(ledger.account_count(), 1);
        assert_eq!(
            ledger.open_account("a", 0),
            Err(LedgerError::AccountExists("a".to_owned()))
        );
        assert_eq!(
            ledger.open_account("b", -1),
            Err(LedgerError::NegativeCreditLimit)
        );
        assert_eq!(ledger.open_account("", 0), Err(LedgerError::EmptyAccount));
        assert_eq!(ledger.account_count(), 1);
    }

    #[test]
    fn transfer_moves_money_and_keeps_the_total_at_zero() {
        let mut ledger = ledger_with_wallet();
        assert_eq!(
            ledger.balance(&AccountId::from("wallet")),
            Ok(MoneyCents::from_cents(1_000_000))
        );
        assert_eq!(
            ledger.balance(&AccountId::from("source:mint")),
            Ok(MoneyCents::from_cents(-1_000_000))
        );

        ledger
            .transfer(
                "tx-1",
                "key-1",
                "wallet",
                "bank",
                MoneyCents::from_cents(400_000),
            )
            .expect("transfer");
        assert_eq!(
            ledger.balance(&AccountId::from("wallet")),
            Ok(MoneyCents::from_cents(600_000))
        );
        assert_eq!(
            ledger.balance(&AccountId::from("bank")),
            Ok(MoneyCents::from_cents(400_000))
        );
        assert_eq!(ledger.total_balance_cents(), 0);
        assert_eq!(ledger.applied_transaction_id("key-1"), Some("tx-1"));
    }

    #[test]
    fn credit_limit_controls_how_far_below_zero_an_account_may_go() {
        let mut ledger = Ledger::new();
        ledger.open_account("loan", 10_000).expect("loan");
        ledger.open_account("cash", 0).expect("cash");
        ledger
            .transfer("t1", "k1", "loan", "cash", MoneyCents::from_cents(10_000))
            .expect("up to the limit");
        assert_eq!(
            ledger.balance(&AccountId::from("loan")),
            Ok(MoneyCents::from_cents(-10_000))
        );

        // One cent more is rejected and nothing changes.
        let result = ledger.transfer("t2", "k2", "loan", "cash", MoneyCents::from_cents(1));
        assert_eq!(
            result,
            Err(LedgerError::BelowCreditLimit {
                account: "loan".to_owned(),
                balance: -10_001,
                limit: 10_000
            })
        );
        assert_eq!(
            ledger.balance(&AccountId::from("loan")),
            Ok(MoneyCents::from_cents(-10_000))
        );
        assert_eq!(
            ledger.balance(&AccountId::from("cash")),
            Ok(MoneyCents::from_cents(10_000))
        );
        assert!(!ledger.is_applied("k2"));
        assert_eq!(ledger.total_balance_cents(), 0);
    }

    #[test]
    fn an_account_without_a_credit_limit_cannot_overdraw() {
        let mut ledger = ledger_with_wallet();
        let result = ledger.transfer(
            "tx-big",
            "key-big",
            "wallet",
            "bank",
            MoneyCents::from_cents(1_000_001),
        );
        assert_eq!(
            result,
            Err(LedgerError::BelowCreditLimit {
                account: "wallet".to_owned(),
                balance: -1,
                limit: 0
            })
        );
        assert_eq!(
            ledger.balance(&AccountId::from("wallet")),
            Ok(MoneyCents::from_cents(1_000_000))
        );
        // The key was not consumed by the failed attempt.
        assert!(!ledger.is_applied("key-big"));
        ledger
            .transfer(
                "tx-ok",
                "key-big",
                "wallet",
                "bank",
                MoneyCents::from_cents(1_000_000),
            )
            .expect("retry with the same key");
        assert_eq!(
            ledger.balance(&AccountId::from("wallet")),
            Ok(MoneyCents::ZERO)
        );
    }

    #[test]
    fn duplicate_idempotency_key_is_rejected_without_a_second_move() {
        let mut ledger = ledger_with_wallet();
        ledger
            .transfer(
                "tx-1",
                "key-1",
                "wallet",
                "bank",
                MoneyCents::from_cents(100),
            )
            .expect("first");
        let result = ledger.transfer(
            "tx-2",
            "key-1",
            "wallet",
            "bank",
            MoneyCents::from_cents(100),
        );
        assert_eq!(result, Err(LedgerError::DuplicateKey("key-1".to_owned())));
        assert_eq!(
            ledger.balance(&AccountId::from("bank")),
            Ok(MoneyCents::from_cents(100))
        );
        assert_eq!(ledger.total_balance_cents(), 0);
    }

    #[test]
    fn transaction_shape_rules() {
        let mut ledger = Ledger::new();
        ledger.open_account("a", 0).expect("a");
        ledger.open_account("b", 0).expect("b");
        let ten = MoneyCents::from_cents(10);

        // Unbalanced.
        let tx = LedgerTransaction {
            id: "t".to_owned(),
            idempotency_key: "k".to_owned(),
            postings: vec![
                Posting::debit("a", ten),
                Posting::credit("b", MoneyCents::from_cents(9)),
            ],
        };
        assert_eq!(
            ledger.post(&tx),
            Err(LedgerError::Unbalanced {
                debits: 10,
                credits: 9
            })
        );
        assert_eq!(ledger.balance(&AccountId::from("a")), Ok(MoneyCents::ZERO));

        // Too few postings.
        let tx = LedgerTransaction {
            id: "t".to_owned(),
            idempotency_key: "k".to_owned(),
            postings: vec![Posting::debit("a", ten)],
        };
        assert_eq!(ledger.post(&tx), Err(LedgerError::TooFewPostings));

        // Zero or negative amount.
        let tx = LedgerTransaction {
            id: "t".to_owned(),
            idempotency_key: "k".to_owned(),
            postings: vec![
                Posting::debit("a", MoneyCents::ZERO),
                Posting::credit("b", MoneyCents::ZERO),
            ],
        };
        assert_eq!(ledger.post(&tx), Err(LedgerError::NonPositiveAmount));
        let tx = LedgerTransaction {
            id: "t".to_owned(),
            idempotency_key: "k".to_owned(),
            postings: vec![
                Posting::debit("a", MoneyCents::from_cents(-5)),
                Posting::credit("b", MoneyCents::from_cents(-5)),
            ],
        };
        assert_eq!(ledger.post(&tx), Err(LedgerError::NonPositiveAmount));

        // Empty ids and accounts.
        let tx = LedgerTransaction {
            id: String::new(),
            idempotency_key: "k".to_owned(),
            postings: vec![Posting::debit("a", ten), Posting::credit("b", ten)],
        };
        assert_eq!(ledger.post(&tx), Err(LedgerError::EmptyId));
        let tx = LedgerTransaction {
            id: "t".to_owned(),
            idempotency_key: "k".to_owned(),
            postings: vec![Posting::debit("", ten), Posting::credit("b", ten)],
        };
        assert_eq!(ledger.post(&tx), Err(LedgerError::EmptyAccount));

        // Unknown account.
        let tx = LedgerTransaction {
            id: "t".to_owned(),
            idempotency_key: "k".to_owned(),
            postings: vec![Posting::debit("a", ten), Posting::credit("ghost", ten)],
        };
        assert_eq!(
            ledger.post(&tx),
            Err(LedgerError::UnknownAccount("ghost".to_owned()))
        );
        assert!(!ledger.is_applied("k"));
    }

    #[test]
    fn multi_posting_transaction_splits_one_payment() {
        // Pay 300: bank +200, escrow +70, tax +30 (all debits) from wallet (credit 300).
        let mut ledger = ledger_with_wallet();
        ledger.open_account("escrow", 0).expect("escrow");
        ledger.open_account("tax", 0).expect("tax");
        let tx = LedgerTransaction {
            id: "tx-split".to_owned(),
            idempotency_key: "key-split".to_owned(),
            postings: vec![
                Posting::credit("wallet", MoneyCents::from_cents(300)),
                Posting::debit("bank", MoneyCents::from_cents(200)),
                Posting::debit("escrow", MoneyCents::from_cents(70)),
                Posting::debit("tax", MoneyCents::from_cents(30)),
            ],
        };
        ledger.post(&tx).expect("split");
        assert_eq!(
            ledger.balance(&AccountId::from("wallet")),
            Ok(MoneyCents::from_cents(999_700))
        );
        assert_eq!(
            ledger.balance(&AccountId::from("bank")),
            Ok(MoneyCents::from_cents(200))
        );
        assert_eq!(
            ledger.balance(&AccountId::from("escrow")),
            Ok(MoneyCents::from_cents(70))
        );
        assert_eq!(
            ledger.balance(&AccountId::from("tax")),
            Ok(MoneyCents::from_cents(30))
        );
        assert_eq!(ledger.total_balance_cents(), 0);
    }

    #[test]
    fn same_account_debit_and_credit_net_out() {
        let mut ledger = ledger_with_wallet();
        let tx = LedgerTransaction {
            id: "tx-self".to_owned(),
            idempotency_key: "key-self".to_owned(),
            postings: vec![
                Posting::credit("wallet", MoneyCents::from_cents(500)),
                Posting::debit("wallet", MoneyCents::from_cents(500)),
                Posting::debit("bank", MoneyCents::from_cents(50)),
                Posting::credit("bank", MoneyCents::from_cents(50)),
            ],
        };
        ledger.post(&tx).expect("self cancelling");
        assert_eq!(
            ledger.balance(&AccountId::from("wallet")),
            Ok(MoneyCents::from_cents(1_000_000))
        );
        assert_eq!(ledger.total_balance_cents(), 0);
    }

    #[test]
    fn a_failed_multi_posting_transaction_changes_nothing() {
        let mut ledger = ledger_with_wallet();
        ledger.open_account("escrow", 0).expect("escrow");
        // The debit lines are valid on their own, but the wallet credit would
        // push the wallet 100,000 cents below zero.
        let tx = LedgerTransaction {
            id: "tx-fail".to_owned(),
            idempotency_key: "key-fail".to_owned(),
            postings: vec![
                Posting::credit("wallet", MoneyCents::from_cents(1_100_000)),
                Posting::debit("bank", MoneyCents::from_cents(500_000)),
                Posting::debit("escrow", MoneyCents::from_cents(600_000)),
            ],
        };
        assert!(matches!(
            ledger.post(&tx),
            Err(LedgerError::BelowCreditLimit { .. })
        ));
        assert_eq!(
            ledger.balance(&AccountId::from("wallet")),
            Ok(MoneyCents::from_cents(1_000_000))
        );
        assert_eq!(
            ledger.balance(&AccountId::from("bank")),
            Ok(MoneyCents::ZERO)
        );
        assert_eq!(
            ledger.balance(&AccountId::from("escrow")),
            Ok(MoneyCents::ZERO)
        );
        assert!(!ledger.is_applied("key-fail"));
        assert!(ledger.validate_transaction(&tx).is_ok());
    }

    #[test]
    fn conservation_holds_over_a_scripted_sequence() {
        let mut ledger = ledger_with_wallet();
        ledger.open_account("escrow", 0).expect("escrow");
        ledger.open_account("tax", 0).expect("tax");
        ledger.open_account("business", 0).expect("business");

        let moves = [
            ("wallet", "bank", 250_000i64),
            ("wallet", "business", 300_000),
            ("business", "wallet", 120_000),
            ("bank", "escrow", 90_000),
            ("wallet", "tax", 15_000),
            ("business", "tax", 8_000),
        ];
        for (index, (from, to, cents)) in moves.into_iter().enumerate() {
            ledger
                .transfer(
                    format!("tx-{index}"),
                    format!("key-{index}"),
                    from,
                    to,
                    MoneyCents::from_cents(cents),
                )
                .expect("transfer");
            assert_eq!(ledger.total_balance_cents(), 0, "after move {index}");
        }
        assert_eq!(
            ledger.balance(&AccountId::from("wallet")),
            Ok(MoneyCents::from_cents(
                1_000_000 - 250_000 - 300_000 + 120_000 - 15_000
            ))
        );
        assert_eq!(
            ledger.balance(&AccountId::from("bank")),
            Ok(MoneyCents::from_cents(250_000 - 90_000))
        );
        assert_eq!(
            ledger.balance(&AccountId::from("business")),
            Ok(MoneyCents::from_cents(300_000 - 120_000 - 8_000))
        );
        assert_eq!(
            ledger.balance(&AccountId::from("escrow")),
            Ok(MoneyCents::from_cents(90_000))
        );
        assert_eq!(
            ledger.balance(&AccountId::from("tax")),
            Ok(MoneyCents::from_cents(23_000))
        );
        assert_eq!(
            ledger.balance(&AccountId::from("source:mint")),
            Ok(MoneyCents::from_cents(-1_000_000))
        );
        // Huge amounts fail cleanly instead of wrapping.
        let tx = LedgerTransaction {
            id: "tx-huge".to_owned(),
            idempotency_key: "key-huge".to_owned(),
            postings: vec![
                Posting::credit("source:mint", MoneyCents::from_cents(i64::MAX)),
                Posting::debit("wallet", MoneyCents::from_cents(i64::MAX)),
                Posting::debit("wallet", MoneyCents::from_cents(i64::MAX)),
                Posting::credit("source:mint", MoneyCents::from_cents(i64::MAX)),
            ],
        };
        assert_eq!(ledger.post(&tx), Err(LedgerError::Overflow));
    }
}
