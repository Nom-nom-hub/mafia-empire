//! Integer money in cents and basis points. No floating point.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// 100% in basis points.
pub const BPS_DENOMINATOR: i128 = 10_000;
/// Lowest accepted basis points value (-100%).
pub const MIN_BPS: i32 = -10_000;
/// Highest accepted basis points value (1000%).
pub const MAX_BPS: i32 = 100_000;

/// An amount of money in integer cents. `$1.00` is `MoneyCents(100)`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct MoneyCents(i64);

/// A percentage in basis points. 1% is `BasisPoints(100)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BasisPoints(i32);

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MoneyError {
    #[error("money amount overflow")]
    Overflow,
    #[error("basis points must be between {MIN_BPS} and {MAX_BPS}, got {0}")]
    InvalidBasisPoints(i32),
}

impl MoneyCents {
    /// Zero cents.
    pub const ZERO: Self = Self(0);

    /// Build an amount from integer cents.
    pub const fn from_cents(cents: i64) -> Self {
        Self(cents)
    }

    /// The amount in integer cents.
    pub const fn cents(self) -> i64 {
        self.0
    }

    /// Checked addition.
    pub fn checked_add(self, other: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_add(other.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    /// Checked subtraction.
    pub fn checked_sub(self, other: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_sub(other.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    /// Checked negation.
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        self.0.checked_neg().map(Self).ok_or(MoneyError::Overflow)
    }

    /// Apply basis points: `amount * bps / 10_000`, rounded half away from zero.
    ///
    /// The intermediate product uses `i128`, so it cannot overflow.
    pub fn apply_bps(self, bps: BasisPoints) -> Result<Self, MoneyError> {
        let bps = bps.validate()?;
        let product = i128::from(self.0) * i128::from(bps);
        let half = BPS_DENOMINATOR / 2;
        let rounded = if product >= 0 {
            (product + half) / BPS_DENOMINATOR
        } else {
            (product - half) / BPS_DENOMINATOR
        };
        i64::try_from(rounded)
            .map(Self)
            .map_err(|_| MoneyError::Overflow)
    }
}

impl BasisPoints {
    /// Build a value from basis points.
    pub const fn from_bps(bps: i32) -> Self {
        Self(bps)
    }

    /// The value in basis points.
    pub const fn bps(self) -> i32 {
        self.0
    }

    /// Reject values outside the documented range.
    pub fn validate(self) -> Result<i32, MoneyError> {
        if (MIN_BPS..=MAX_BPS).contains(&self.0) {
            Ok(self.0)
        } else {
            Err(MoneyError::InvalidBasisPoints(self.0))
        }
    }
}

impl fmt::Display for MoneyCents {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        write!(f, "{sign}${}.{:02}", abs / 100, abs % 100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_and_subtracts_cents() {
        let a = MoneyCents::from_cents(1_250);
        let b = MoneyCents::from_cents(750);
        assert_eq!(a.checked_add(b), Ok(MoneyCents::from_cents(2_000)));
        assert_eq!(a.checked_sub(b), Ok(MoneyCents::from_cents(500)));
    }

    #[test]
    fn addition_overflow_is_an_error() {
        let big = MoneyCents::from_cents(i64::MAX);
        assert_eq!(
            big.checked_add(MoneyCents::from_cents(1)),
            Err(MoneyError::Overflow)
        );
    }

    #[test]
    fn apply_bps_rounds_half_away_from_zero() {
        // 5% of $100.01 is $5.0005 -> $5.00 (500 cents); 50% of 1 cent is 0.5 -> 1
        let five_percent = BasisPoints::from_bps(500);
        assert_eq!(
            MoneyCents::from_cents(10_001).apply_bps(five_percent),
            Ok(MoneyCents::from_cents(500))
        );
        assert_eq!(
            MoneyCents::from_cents(1).apply_bps(BasisPoints::from_bps(5_000)),
            Ok(MoneyCents::from_cents(1))
        );
        // 2.5% of $1.00 is exactly 2.5 cents -> 3 cents
        assert_eq!(
            MoneyCents::from_cents(100).apply_bps(BasisPoints::from_bps(250)),
            Ok(MoneyCents::from_cents(3))
        );
        // Negative amounts round away from zero: -0.5 -> -1
        assert_eq!(
            MoneyCents::from_cents(-1).apply_bps(BasisPoints::from_bps(5_000)),
            Ok(MoneyCents::from_cents(-1))
        );
    }

    #[test]
    fn apply_bps_rejects_out_of_range_values() {
        let amount = MoneyCents::from_cents(100);
        assert_eq!(
            amount.apply_bps(BasisPoints::from_bps(100_001)),
            Err(MoneyError::InvalidBasisPoints(100_001))
        );
        assert_eq!(
            amount.apply_bps(BasisPoints::from_bps(-10_001)),
            Err(MoneyError::InvalidBasisPoints(-10_001))
        );
    }

    #[test]
    fn apply_bps_overflow_is_an_error() {
        assert_eq!(
            MoneyCents::from_cents(i64::MAX).apply_bps(BasisPoints::from_bps(20_000)),
            Err(MoneyError::Overflow)
        );
    }

    #[test]
    fn display_shows_sign_and_cents() {
        assert_eq!(
            MoneyCents::from_cents(248_765_000).to_string(),
            "$2487650.00"
        );
        assert_eq!(MoneyCents::from_cents(5).to_string(), "$0.05");
        assert_eq!(MoneyCents::from_cents(-1_250).to_string(), "-$12.50");
    }
}
