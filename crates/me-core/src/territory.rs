//! Territory control arithmetic for districts.

use thiserror::Error;

use crate::money::MoneyCents;

/// Full control of a district, in basis points (100%).
pub const CONTROL_FULL_BPS: i32 = 10_000;
/// A controller needs at least this share of district control (50%).
pub const CONTROLLER_THRESHOLD_BPS: i32 = 5_000;
/// Most control a single influence or contest action can shift (25%).
pub const MAX_GAIN_PER_ACTION_BPS: i32 = 2_500;
/// One influence point is worth this many basis points at zero security.
pub const INFLUENCE_TO_BPS: i64 = 10;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TerritoryError {
    #[error("security {0} bps is outside 0..=10000")]
    SecurityOutOfRange(i32),
    #[error("unrest {0} bps is outside 0..=10000")]
    UnrestOutOfRange(i32),
    #[error("control {0} bps is outside 0..=10000")]
    ControlOutOfRange(i32),
    #[error("{0} must not be negative")]
    Negative(&'static str),
    #[error("a contest needs a positive attacker force")]
    ZeroAttackForce,
    #[error("a contest needs a positive defender force")]
    ZeroDefenderForce,
    #[error("territory arithmetic overflow")]
    Overflow,
}

/// Clamp a control share to 0..=10000 bps.
pub fn clamp_control(control_bps: i32) -> i32 {
    control_bps.clamp(0, CONTROL_FULL_BPS)
}

/// Control gained from one influence action, in basis points.
///
/// `gain = influence * 10 * (10000 - security) / 10000`, capped at 2500 bps
/// (25% per action). At full security nothing is gained.
pub fn influence_gain_bps(influence: u32, security_bps: i32) -> Result<u32, TerritoryError> {
    if !(0..=CONTROL_FULL_BPS).contains(&security_bps) {
        return Err(TerritoryError::SecurityOutOfRange(security_bps));
    }
    let openness = i64::from(CONTROL_FULL_BPS - security_bps);
    let raw = i64::from(influence) * INFLUENCE_TO_BPS * openness / 10_000;
    let capped = raw.clamp(0, i64::from(MAX_GAIN_PER_ACTION_BPS));
    u32::try_from(capped).map_err(|_| TerritoryError::Overflow)
}

/// Apply a signed change to a current control share and clamp to 0..=10000.
pub fn apply_control(current_bps: i32, delta_bps: i32) -> Result<i32, TerritoryError> {
    if !(0..=CONTROL_FULL_BPS).contains(&current_bps) {
        return Err(TerritoryError::ControlOutOfRange(current_bps));
    }
    Ok(clamp_control(current_bps.saturating_add(delta_bps)))
}

/// Result of contesting a rival's control in a district.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContestShift {
    /// Control the attacker takes, in basis points.
    pub attacker_gain_bps: i32,
    /// Control the defender loses. Always equal to the attacker's gain.
    pub defender_loss_bps: i32,
}

/// Contest arithmetic: the attacker takes a share of `max_shift_bps`
/// proportional to `attacker / (attacker + defender)`, never more than the
/// defender actually controls. `max_shift_bps` is clamped to 0..=2500.
pub fn contest_shift(
    attacker_force: u32,
    defender_force: u32,
    defender_control_bps: i32,
    max_shift_bps: i32,
) -> Result<ContestShift, TerritoryError> {
    if attacker_force == 0 {
        return Err(TerritoryError::ZeroAttackForce);
    }
    if defender_force == 0 {
        return Err(TerritoryError::ZeroDefenderForce);
    }
    if !(0..=CONTROL_FULL_BPS).contains(&defender_control_bps) {
        return Err(TerritoryError::ControlOutOfRange(defender_control_bps));
    }
    let max_shift = max_shift_bps.clamp(0, MAX_GAIN_PER_ACTION_BPS);
    let share = i128::from(max_shift) * i128::from(attacker_force)
        / (i128::from(attacker_force) + i128::from(defender_force));
    let gain = i32::try_from(share)
        .map_err(|_| TerritoryError::Overflow)?
        .clamp(0, max_shift)
        .min(defender_control_bps);
    Ok(ContestShift {
        attacker_gain_bps: gain,
        defender_loss_bps: gain,
    })
}

/// The organization that controls a district, if any.
///
/// Control requires the highest share, at least 50% (5000 bps), and strictly
/// more than all other actors combined. A tie at the top means no controller.
pub fn district_controller(entries: &[(String, i32)]) -> Option<String> {
    let mut best: Option<(&str, i32)> = None;
    let mut top_count = 0u32;
    let mut total: i64 = 0;

    for (id, bps) in entries {
        if *bps <= 0 {
            continue;
        }
        total += i64::from(*bps);
        match best {
            None => {
                best = Some((id.as_str(), *bps));
                top_count = 1;
            }
            Some((_, top)) if *bps > top => {
                best = Some((id.as_str(), *bps));
                top_count = 1;
            }
            Some((_, top)) if *bps == top => {
                top_count += 1;
            }
            _ => {}
        }
    }

    let (top_id, top_bps) = best?;
    if top_count > 1 || top_bps < CONTROLLER_THRESHOLD_BPS {
        return None;
    }
    let others = total - i64::from(top_bps);
    if i64::from(top_bps) > others {
        Some(top_id.to_owned())
    } else {
        None
    }
}

/// Daily cash output of a district: `base * control * (10000 - unrest) / 10000^2`,
/// rounded half up.
pub fn district_output_cents(
    base_daily_cents: MoneyCents,
    control_bps: i32,
    unrest_bps: i32,
) -> Result<MoneyCents, TerritoryError> {
    if base_daily_cents.cents() < 0 {
        return Err(TerritoryError::Negative("base_daily_cents"));
    }
    if !(0..=CONTROL_FULL_BPS).contains(&control_bps) {
        return Err(TerritoryError::ControlOutOfRange(control_bps));
    }
    if !(0..=CONTROL_FULL_BPS).contains(&unrest_bps) {
        return Err(TerritoryError::UnrestOutOfRange(unrest_bps));
    }
    let scaled = i128::from(base_daily_cents.cents())
        * i128::from(control_bps)
        * i128::from(CONTROL_FULL_BPS - unrest_bps);
    let denominator: i128 = 10_000 * 10_000;
    let value = (scaled + denominator / 2) / denominator;
    i64::try_from(value)
        .map(MoneyCents::from_cents)
        .map_err(|_| TerritoryError::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actors(entries: &[(&str, i32)]) -> Vec<(String, i32)> {
        entries
            .iter()
            .map(|(id, bps)| ((*id).to_owned(), *bps))
            .collect()
    }

    #[test]
    fn influence_gain_scales_with_influence_and_security() {
        assert_eq!(influence_gain_bps(0, 0), Ok(0));
        // 100 influence, no security: 100 * 10 = 1000 bps
        assert_eq!(influence_gain_bps(100, 0), Ok(1_000));
        // Half security: 500 bps
        assert_eq!(influence_gain_bps(100, 5_000), Ok(500));
        // Full security: nothing
        assert_eq!(influence_gain_bps(10_000, 10_000), Ok(0));
        // Per-action cap: 25% (2500 bps)
        assert_eq!(influence_gain_bps(10_000, 0), Ok(2_500));
        assert_eq!(
            influence_gain_bps(10, 10_001),
            Err(TerritoryError::SecurityOutOfRange(10_001))
        );
    }

    #[test]
    fn apply_control_clamps_to_zero_and_full() {
        assert_eq!(apply_control(4_000, 1_500), Ok(5_500));
        assert_eq!(apply_control(9_500, 2_000), Ok(10_000));
        assert_eq!(apply_control(500, -2_000), Ok(0));
        assert_eq!(
            apply_control(10_001, 0),
            Err(TerritoryError::ControlOutOfRange(10_001))
        );
    }

    #[test]
    fn contest_share_is_proportional_to_force() {
        // 600 vs 400 with max shift 2000: 1200 bps
        assert_eq!(
            contest_shift(600, 400, 4_000, 2_000),
            Ok(ContestShift {
                attacker_gain_bps: 1_200,
                defender_loss_bps: 1_200
            })
        );
        // 50/50: half of max shift
        assert_eq!(
            contest_shift(100, 100, 4_000, 2_000),
            Ok(ContestShift {
                attacker_gain_bps: 1_000,
                defender_loss_bps: 1_000
            })
        );
    }

    #[test]
    fn contest_never_takes_more_than_the_defender_holds_and_caps_the_shift() {
        // Defender holds only 500 bps: gain limited to 500.
        assert_eq!(
            contest_shift(600, 400, 500, 2_000),
            Ok(ContestShift {
                attacker_gain_bps: 500,
                defender_loss_bps: 500
            })
        );
        // A max shift above 2500 is clamped to 2500.
        // 1000 vs 1 with an over-large shift: clamped to 2500 * 1000 / 1001 = 2497.
        let result = contest_shift(1_000, 1, 10_000, 50_000).expect("shift");
        assert_eq!(result.attacker_gain_bps, 2_497);
        assert!(result.attacker_gain_bps <= MAX_GAIN_PER_ACTION_BPS);
        // Zero defender control: nothing to take.
        assert_eq!(
            contest_shift(600, 400, 0, 2_000),
            Ok(ContestShift {
                attacker_gain_bps: 0,
                defender_loss_bps: 0
            })
        );
    }

    #[test]
    fn contest_rejects_bad_inputs() {
        assert_eq!(
            contest_shift(0, 100, 5_000, 1_000),
            Err(TerritoryError::ZeroAttackForce)
        );
        assert_eq!(
            contest_shift(100, 0, 5_000, 1_000),
            Err(TerritoryError::ZeroDefenderForce)
        );
        assert_eq!(
            contest_shift(100, 100, 10_001, 1_000),
            Err(TerritoryError::ControlOutOfRange(10_001))
        );
    }

    #[test]
    fn controller_needs_half_and_a_strict_lead() {
        assert_eq!(district_controller(&[]), None);
        assert_eq!(district_controller(&actors(&[("a", 0)])), None);
        assert_eq!(
            district_controller(&actors(&[("a", 8_000), ("b", 2_000)])),
            Some("a".to_owned())
        );
        assert_eq!(
            district_controller(&actors(&[("a", 5_000), ("b", 2_000), ("c", 1_000)])),
            Some("a".to_owned())
        );
        // Exactly half against one rival at half: no controller.
        assert_eq!(
            district_controller(&actors(&[("a", 5_000), ("b", 5_000)])),
            None
        );
        // Top share below 50%: no controller even with a lead.
        assert_eq!(
            district_controller(&actors(&[("a", 4_000), ("b", 3_500), ("c", 2_500)])),
            None
        );
        // Top tied with another actor: no controller.
        assert_eq!(
            district_controller(&actors(&[("a", 4_000), ("b", 4_000), ("c", 2_000)])),
            None
        );
        // A single actor with 50% or more controls.
        assert_eq!(
            district_controller(&actors(&[("a", 5_000)])),
            Some("a".to_owned())
        );
        // Zero entries are ignored.
        assert_eq!(
            district_controller(&actors(&[("a", 6_000), ("b", 0), ("c", 3_000)])),
            Some("a".to_owned())
        );
    }

    #[test]
    fn district_output_scales_with_control_and_drops_with_unrest() {
        let base = MoneyCents::from_cents(100_000);
        // 50% control, 20% unrest -> 100000 * 0.5 * 0.8 = 40000
        assert_eq!(
            district_output_cents(base, 5_000, 2_000),
            Ok(MoneyCents::from_cents(40_000))
        );
        // Full control, no unrest -> full base
        assert_eq!(
            district_output_cents(base, 10_000, 0),
            Ok(MoneyCents::from_cents(100_000))
        );
        // Half a cent rounds up: 101 * 50% = 50.5 -> 51
        assert_eq!(
            district_output_cents(MoneyCents::from_cents(101), 5_000, 0),
            Ok(MoneyCents::from_cents(51))
        );
        // No control or full unrest -> zero
        assert_eq!(district_output_cents(base, 0, 0), Ok(MoneyCents::ZERO));
        assert_eq!(
            district_output_cents(base, 10_000, 10_000),
            Ok(MoneyCents::ZERO)
        );
    }

    #[test]
    fn district_output_rejects_bad_inputs() {
        let base = MoneyCents::from_cents(100);
        assert_eq!(
            district_output_cents(MoneyCents::from_cents(-1), 5_000, 0),
            Err(TerritoryError::Negative("base_daily_cents"))
        );
        assert_eq!(
            district_output_cents(base, -1, 0),
            Err(TerritoryError::ControlOutOfRange(-1))
        );
        assert_eq!(
            district_output_cents(base, 5_000, 10_001),
            Err(TerritoryError::UnrestOutOfRange(10_001))
        );
    }
}
