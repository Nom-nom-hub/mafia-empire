//! Business revenue: tier multiplier, staffing, demand, upkeep, wages, net.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::money::BasisPoints;

/// Highest upgrade tier (tiers are 0..=3; content defines three paid tiers).
pub const MAX_BUSINESS_TIER: u8 = 3;
/// Lowest accepted tier multiplier: 100%.
pub const MIN_TIER_BPS: i32 = 10_000;
/// Highest accepted tier multiplier: 300%.
pub const MAX_TIER_BPS: i32 = 30_000;
/// Lowest accepted district demand modifier: 50%.
pub const MIN_DEMAND_BPS: i32 = 5_000;
/// Highest accepted district demand modifier: 150%.
pub const MAX_DEMAND_BPS: i32 = 15_000;
/// Highest accepted staff count for one business.
pub const MAX_STAFF: u32 = 1_000;

/// Operational state of a business.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BusinessStatus {
    Operating,
    Understaffed,
    Raided,
    Closed,
    ForSale,
}

impl BusinessStatus {
    /// True when the business is shut and earns nothing.
    pub const fn earns_nothing(self) -> bool {
        matches!(self, Self::Raided | Self::Closed | Self::ForSale)
    }
}

/// Inputs for one income interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusinessIncomeInput {
    /// Base revenue per interval at tier 0, fully staffed, demand 100%, in cents.
    pub base_revenue_cents: i64,
    /// Total output multiplier at the current tier, in basis points
    /// (10000 = x1.00). Content data defines the tiers; tier 0 is 10000.
    pub tier_bps: i32,
    /// Staff currently assigned.
    pub staff: u32,
    /// Staff needed for full output (at least 1).
    pub required_staff: u32,
    /// District demand modifier in basis points (5000..=15000).
    pub demand_bps: i32,
    /// Stored status. An Operating business with too few staff becomes Understaffed.
    pub status: BusinessStatus,
    /// Fixed upkeep for this interval, in cents. Always charged.
    pub upkeep_cents: i64,
    /// Wage per staff member for this interval, in cents.
    pub wage_cents_per_staff: i64,
}

/// Income breakdown for one interval. Net can be negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusinessIncome {
    /// Effective status after the staffing check.
    pub status: BusinessStatus,
    /// Staffing ratio in basis points (0..=10000).
    pub staffing_bps: i32,
    pub gross_cents: i64,
    pub upkeep_cents: i64,
    pub wages_cents: i64,
    pub net_cents: i64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum BusinessError {
    #[error("{0} must not be negative")]
    NegativeAmount(&'static str),
    #[error("business tier multiplier {0} bps is outside {MIN_TIER_BPS}..={MAX_TIER_BPS}")]
    TierOutOfRange(i32),
    #[error("required_staff must be at least 1")]
    RequiredStaffZero,
    #[error("staff {0} is above the limit of {MAX_STAFF}")]
    TooMuchStaff(u32),
    #[error("demand {0} bps is outside {MIN_DEMAND_BPS}..={MAX_DEMAND_BPS}")]
    DemandOutOfRange(i32),
    #[error("income arithmetic overflow")]
    Overflow,
}

/// Effective status for a stored status and staffing level.
pub fn effective_status(stored: BusinessStatus, staff: u32, required_staff: u32) -> BusinessStatus {
    if stored.earns_nothing() {
        return stored;
    }
    if staff < required_staff {
        BusinessStatus::Understaffed
    } else {
        BusinessStatus::Operating
    }
}

/// Compute one income interval.
///
/// `gross = base * tier_bps * staffing_bps * demand_bps / 10000^3`, rounded half up.
/// `staffing_bps = min(10000, staff * 10000 / required_staff)`.
/// `wages = staff * wage` (0 when the business earns nothing).
/// `upkeep` is always charged. `net = gross - upkeep - wages`.
pub fn compute_business_income(
    input: &BusinessIncomeInput,
) -> Result<BusinessIncome, BusinessError> {
    if input.base_revenue_cents < 0 {
        return Err(BusinessError::NegativeAmount("base_revenue_cents"));
    }
    if input.upkeep_cents < 0 {
        return Err(BusinessError::NegativeAmount("upkeep_cents"));
    }
    if input.wage_cents_per_staff < 0 {
        return Err(BusinessError::NegativeAmount("wage_cents_per_staff"));
    }
    if !(MIN_TIER_BPS..=MAX_TIER_BPS).contains(&input.tier_bps) {
        return Err(BusinessError::TierOutOfRange(input.tier_bps));
    }
    let tier_bps = BasisPoints::from_bps(input.tier_bps).bps();
    if input.required_staff == 0 {
        return Err(BusinessError::RequiredStaffZero);
    }
    if input.staff > MAX_STAFF {
        return Err(BusinessError::TooMuchStaff(input.staff));
    }
    if !(MIN_DEMAND_BPS..=MAX_DEMAND_BPS).contains(&input.demand_bps) {
        return Err(BusinessError::DemandOutOfRange(input.demand_bps));
    }

    let status = effective_status(input.status, input.staff, input.required_staff);
    let staffing_bps = i32::try_from(
        (i64::from(input.staff) * 10_000 / i64::from(input.required_staff)).min(10_000),
    )
    .unwrap_or(10_000);

    let (gross_cents, wages_cents) = if status.earns_nothing() {
        (0, 0)
    } else {
        let scaled = i128::from(input.base_revenue_cents)
            * i128::from(tier_bps)
            * i128::from(staffing_bps)
            * i128::from(input.demand_bps);
        let denominator: i128 = 10_000 * 10_000 * 10_000;
        let gross = (scaled + denominator / 2) / denominator;
        let gross_cents = i64::try_from(gross).map_err(|_| BusinessError::Overflow)?;
        let wages = i128::from(input.staff) * i128::from(input.wage_cents_per_staff);
        let wages_cents = i64::try_from(wages).map_err(|_| BusinessError::Overflow)?;
        (gross_cents, wages_cents)
    };

    let net = i128::from(gross_cents) - i128::from(input.upkeep_cents) - i128::from(wages_cents);
    let net_cents = i64::try_from(net).map_err(|_| BusinessError::Overflow)?;

    Ok(BusinessIncome {
        status,
        staffing_bps,
        gross_cents,
        upkeep_cents: input.upkeep_cents,
        wages_cents,
        net_cents,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_input() -> BusinessIncomeInput {
        BusinessIncomeInput {
            base_revenue_cents: 200_000,
            tier_bps: 10_000,
            staff: 10,
            required_staff: 10,
            demand_bps: 10_000,
            status: BusinessStatus::Operating,
            upkeep_cents: 50_000,
            wage_cents_per_staff: 2_000,
        }
    }

    #[test]
    fn fully_staffed_tier_zero_pays_the_base_revenue() {
        let income = compute_business_income(&base_input()).expect("income");
        assert_eq!(income.status, BusinessStatus::Operating);
        assert_eq!(income.staffing_bps, 10_000);
        assert_eq!(income.gross_cents, 200_000);
        assert_eq!(income.wages_cents, 20_000);
        assert_eq!(income.upkeep_cents, 50_000);
        assert_eq!(income.net_cents, 130_000);
    }

    #[test]
    fn tiers_raise_revenue_by_their_multiplier() {
        let expected = [200_000, 250_000, 310_000, 380_000];
        for (tier, gross) in expected.into_iter().enumerate() {
            let mut input = base_input();
            input.tier_bps = [10_000, 12_500, 15_500, 19_000][tier];
            let income = compute_business_income(&input).expect("income");
            assert_eq!(income.gross_cents, gross, "tier {tier}");
            assert_eq!(income.net_cents, gross - 50_000 - 20_000);
        }
        assert_eq!(MAX_BUSINESS_TIER, 3);
    }

    #[test]
    fn half_staff_gives_half_revenue_and_understaffed_status() {
        let mut input = base_input();
        input.staff = 5;
        let income = compute_business_income(&input).expect("income");
        assert_eq!(income.status, BusinessStatus::Understaffed);
        assert_eq!(income.staffing_bps, 5_000);
        assert_eq!(income.gross_cents, 100_000);
        assert_eq!(income.wages_cents, 10_000);
        assert_eq!(income.net_cents, 40_000);
    }

    #[test]
    fn extra_staff_does_not_raise_output_above_full() {
        let mut input = base_input();
        input.staff = 40;
        let income = compute_business_income(&input).expect("income");
        assert_eq!(income.status, BusinessStatus::Operating);
        assert_eq!(income.staffing_bps, 10_000);
        assert_eq!(income.gross_cents, 200_000);
        assert_eq!(income.wages_cents, 80_000);
        assert_eq!(income.net_cents, 70_000);
    }

    #[test]
    fn raided_and_closed_businesses_earn_nothing_but_still_pay_upkeep() {
        for status in [
            BusinessStatus::Raided,
            BusinessStatus::Closed,
            BusinessStatus::ForSale,
        ] {
            let mut input = base_input();
            input.status = status;
            let income = compute_business_income(&input).expect("income");
            assert_eq!(income.status, status);
            assert_eq!(income.gross_cents, 0);
            assert_eq!(income.wages_cents, 0);
            assert_eq!(income.upkeep_cents, 50_000);
            assert_eq!(income.net_cents, -50_000);
        }
    }

    #[test]
    fn demand_modifier_scales_revenue() {
        let mut input = base_input();
        input.demand_bps = 12_000;
        let income = compute_business_income(&input).expect("income");
        assert_eq!(income.gross_cents, 240_000);
        assert_eq!(income.net_cents, 170_000);

        let mut input = base_input();
        input.demand_bps = 5_000;
        let income = compute_business_income(&input).expect("income");
        assert_eq!(income.gross_cents, 100_000);
    }

    #[test]
    fn rounding_is_half_up_with_integer_math() {
        // 101 cents * 100% * (1/3 staffing = 3333 bps) * 100% = 33.6633 -> 34
        let input = BusinessIncomeInput {
            base_revenue_cents: 101,
            tier_bps: 10_000,
            staff: 1,
            required_staff: 3,
            demand_bps: 10_000,
            status: BusinessStatus::Operating,
            upkeep_cents: 0,
            wage_cents_per_staff: 0,
        };
        let income = compute_business_income(&input).expect("income");
        assert_eq!(income.staffing_bps, 3_333);
        assert_eq!(income.gross_cents, 34);
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        let mut input = base_input();
        input.base_revenue_cents = -1;
        assert_eq!(
            compute_business_income(&input),
            Err(BusinessError::NegativeAmount("base_revenue_cents"))
        );

        let mut input = base_input();
        input.tier_bps = 30_001;
        assert_eq!(
            compute_business_income(&input),
            Err(BusinessError::TierOutOfRange(30_001))
        );

        let mut input = base_input();
        input.tier_bps = 9_999;
        assert_eq!(
            compute_business_income(&input),
            Err(BusinessError::TierOutOfRange(9_999))
        );

        let mut input = base_input();
        input.required_staff = 0;
        assert_eq!(
            compute_business_income(&input),
            Err(BusinessError::RequiredStaffZero)
        );

        let mut input = base_input();
        input.staff = MAX_STAFF + 1;
        assert_eq!(
            compute_business_income(&input),
            Err(BusinessError::TooMuchStaff(MAX_STAFF + 1))
        );

        let mut input = base_input();
        input.demand_bps = 4_999;
        assert_eq!(
            compute_business_income(&input),
            Err(BusinessError::DemandOutOfRange(4_999))
        );

        let mut input = base_input();
        input.wage_cents_per_staff = -1;
        assert_eq!(
            compute_business_income(&input),
            Err(BusinessError::NegativeAmount("wage_cents_per_staff"))
        );
    }
}
