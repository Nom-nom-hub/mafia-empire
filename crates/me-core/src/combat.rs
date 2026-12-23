//! Combat resolution for crew and organization battles.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::rng::RngStream;

/// Largest accepted role bonus (assault, defense, support, logistics): 50%.
pub const MAX_ROLE_BONUS_BPS: i32 = 5_000;
/// Largest accepted intelligence advantage: 50%.
pub const MAX_INTEL_ADVANTAGE_BPS: i32 = 5_000;
/// Largest accepted district defense bonus: 50%.
pub const MAX_DISTRICT_DEFENSE_BPS: i32 = 5_000;

/// Random swing added to each side, in basis points: +/-10% (1000 bps).
pub const SWING_BPS: i32 = 1_000;
/// Winner loses at least 15% and at most 40% of its force.
pub const WINNER_MIN_LOSSES_BPS: i32 = 1_500;
const WINNER_MAX_LOSSES_BPS: i32 = 4_000;
/// Loser loses at least 50% and at most 90% of its force.
pub const LOSER_MIN_LOSSES_BPS: i32 = 5_000;
const LOSER_MAX_LOSSES_BPS: i32 = 9_000;

/// Inputs for one battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleInput {
    /// Attacker force strength (must be positive).
    pub attack_value: u32,
    /// Defender force strength (must be positive).
    pub defense_value: u32,
    /// Attacker role bonuses, in basis points (-5000..=5000).
    pub assault_bonus_bps: i32,
    /// Defender role bonuses, in basis points (-5000..=5000).
    pub defense_bonus_bps: i32,
    /// Attacker intelligence edge, in basis points (-5000..=5000).
    pub intel_advantage_bps: i32,
    /// District fortification for the defender, in basis points (0..=5000).
    pub district_defense_bps: i32,
}

/// Result of one battle. Losses are a share of each side's own force.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleOutcome {
    pub attacker_wins: bool,
    pub attack_score: i64,
    pub defense_score: i64,
    pub winner_losses_bps: i32,
    pub loser_losses_bps: i32,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CombatError {
    #[error("attack force must be greater than zero")]
    ZeroAttackForce,
    #[error("defense force must be greater than zero")]
    ZeroDefenseForce,
    #[error("{name} = {value} bps is outside the allowed range")]
    BonusOutOfRange { name: &'static str, value: i32 },
    #[error("battle arithmetic overflow")]
    Overflow,
}

/// The attacker wins only with a strictly higher score. A tie goes to the defender.
pub fn decide(attack_score: i64, defense_score: i64) -> bool {
    attack_score > defense_score
}

/// Loss shares for a winner and a loser, in basis points.
///
/// `winner_losses = clamp(1500 + 2500 * loser / winner, 1500, 4000)`
/// `loser_losses  = clamp(5000 + 2000 * winner / loser, 5000, 9000)`
pub fn losses_bps(winner_force: u32, loser_force: u32) -> Result<(i32, i32), CombatError> {
    if winner_force == 0 {
        return Err(CombatError::ZeroAttackForce);
    }
    if loser_force == 0 {
        return Err(CombatError::ZeroDefenseForce);
    }
    let winner = i128::from(winner_force);
    let loser = i128::from(loser_force);
    let winner_losses = (1_500 + 2_500 * loser / winner).clamp(
        i128::from(WINNER_MIN_LOSSES_BPS),
        i128::from(WINNER_MAX_LOSSES_BPS),
    );
    let loser_losses = (5_000 + 2_000 * winner / loser).clamp(
        i128::from(LOSER_MIN_LOSSES_BPS),
        i128::from(LOSER_MAX_LOSSES_BPS),
    );
    let to_i32 = |value: i128| i32::try_from(value).map_err(|_| CombatError::Overflow);
    Ok((to_i32(winner_losses)?, to_i32(loser_losses)?))
}

/// Resolve one battle with two seeded swings (attacker first, then defender).
///
/// Scores are `force * (10000 + bonuses + swing) / 10000`; a factor below zero
/// is treated as zero. The same keyed stream always gives the same outcome.
pub fn resolve_battle(
    input: &BattleInput,
    rng: &mut RngStream,
) -> Result<BattleOutcome, CombatError> {
    if input.attack_value == 0 {
        return Err(CombatError::ZeroAttackForce);
    }
    if input.defense_value == 0 {
        return Err(CombatError::ZeroDefenseForce);
    }
    for (name, value) in [
        ("assault_bonus_bps", input.assault_bonus_bps),
        ("defense_bonus_bps", input.defense_bonus_bps),
        ("intel_advantage_bps", input.intel_advantage_bps),
    ] {
        if !(-MAX_ROLE_BONUS_BPS..=MAX_ROLE_BONUS_BPS).contains(&value) {
            return Err(CombatError::BonusOutOfRange { name, value });
        }
    }
    if !(0..=MAX_DISTRICT_DEFENSE_BPS).contains(&input.district_defense_bps) {
        return Err(CombatError::BonusOutOfRange {
            name: "district_defense_bps",
            value: input.district_defense_bps,
        });
    }

    let attack_swing = rng.range_inclusive(-SWING_BPS, SWING_BPS);
    let defense_swing = rng.range_inclusive(-SWING_BPS, SWING_BPS);

    let attack_factor =
        (10_000 + input.assault_bonus_bps + input.intel_advantage_bps + attack_swing)
            .clamp(0, 30_000);
    let defense_factor =
        (10_000 + input.defense_bonus_bps + input.district_defense_bps + defense_swing)
            .clamp(0, 30_000);

    let attack_score = i128::from(input.attack_value) * i128::from(attack_factor) / 10_000;
    let defense_score = i128::from(input.defense_value) * i128::from(defense_factor) / 10_000;
    let attack_score = i64::try_from(attack_score).map_err(|_| CombatError::Overflow)?;
    let defense_score = i64::try_from(defense_score).map_err(|_| CombatError::Overflow)?;

    let attacker_wins = decide(attack_score, defense_score);
    let (winner_losses_bps, loser_losses_bps) = if attacker_wins {
        losses_bps(input.attack_value, input.defense_value)?
    } else {
        let (winner, loser) = losses_bps(input.defense_value, input.attack_value)?;
        (winner, loser)
    };

    Ok(BattleOutcome {
        attacker_wins,
        attack_score,
        defense_score,
        winner_losses_bps,
        loser_losses_bps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::RngDomain;
    use crate::time::Tick;

    fn even_battle() -> BattleInput {
        BattleInput {
            attack_value: 1_000,
            defense_value: 1_000,
            assault_bonus_bps: 0,
            defense_bonus_bps: 0,
            intel_advantage_bps: 0,
            district_defense_bps: 0,
        }
    }

    #[test]
    fn tie_goes_to_the_defender() {
        assert!(!decide(500, 500));
        assert!(decide(501, 500));
        assert!(!decide(499, 500));
    }

    #[test]
    fn losses_stay_inside_the_documented_bands() {
        assert_eq!(losses_bps(1_000, 1_000), Ok((4_000, 7_000)));
        // Equal forces: winner 1500 + 2500 = 4000, loser 5000 + 2000 = 7000.
        assert_eq!(losses_bps(10_000, 100), Ok((1_525, 9_000)));
        // Tiny force loses as little as possible.
        assert_eq!(losses_bps(100, 10_000), Ok((4_000, 5_020)));
        for (winner, loser) in [
            (1, 1),
            (7, 3),
            (100, 99),
            (1_000, 10),
            (5, 1_000),
            (u32::MAX, 1),
        ] {
            let (w, l) = losses_bps(winner, loser).expect("losses");
            assert!((WINNER_MIN_LOSSES_BPS..=WINNER_MAX_LOSSES_BPS).contains(&w));
            assert!((LOSER_MIN_LOSSES_BPS..=LOSER_MAX_LOSSES_BPS).contains(&l));
        }
        assert_eq!(losses_bps(0, 10), Err(CombatError::ZeroAttackForce));
        assert_eq!(losses_bps(10, 0), Err(CombatError::ZeroDefenseForce));
    }

    #[test]
    fn resolution_is_reproducible_from_the_keyed_stream() {
        let run = || {
            let mut rng = RngStream::keyed(77, Tick::from_ticks(11), RngDomain::Battle, "battle-1");
            resolve_battle(&even_battle(), &mut rng).expect("battle")
        };
        let first = run();
        assert_eq!(first, run());

        // Swings are the first two draws, one per side.
        let mut rng = RngStream::keyed(77, Tick::from_ticks(11), RngDomain::Battle, "battle-1");
        let attack_swing = rng.range_inclusive(-SWING_BPS, SWING_BPS);
        let defense_swing = rng.range_inclusive(-SWING_BPS, SWING_BPS);
        assert_eq!(
            first.attack_score,
            i64::from(1_000u32) * i64::from(10_000 + attack_swing) / 10_000
        );
        assert_eq!(
            first.defense_score,
            i64::from(1_000u32) * i64::from(10_000 + defense_swing) / 10_000
        );
        assert_eq!(
            first.attacker_wins,
            first.attack_score > first.defense_score
        );
        assert!((WINNER_MIN_LOSSES_BPS..=WINNER_MAX_LOSSES_BPS).contains(&first.winner_losses_bps));
        assert!((LOSER_MIN_LOSSES_BPS..=LOSER_MAX_LOSSES_BPS).contains(&first.loser_losses_bps));
    }

    #[test]
    fn an_even_battle_can_go_either_way() {
        let mut attacker_wins = 0;
        for seed in 0..400u64 {
            let mut rng = RngStream::keyed(seed, Tick::from_ticks(5), RngDomain::Battle, "even");
            let outcome = resolve_battle(&even_battle(), &mut rng).expect("battle");
            if outcome.attacker_wins {
                attacker_wins += 1;
            }
        }
        assert!(attacker_wins > 100, "attacker_wins = {attacker_wins}");
        assert!(attacker_wins < 300, "attacker_wins = {attacker_wins}");
    }

    #[test]
    fn a_dominant_force_always_wins() {
        let input = BattleInput {
            attack_value: 10_000,
            defense_value: 100,
            ..even_battle()
        };
        let mut rng = RngStream::keyed(1, Tick::from_ticks(1), RngDomain::Battle, "big");
        let outcome = resolve_battle(&input, &mut rng).expect("battle");
        assert!(outcome.attacker_wins);
        assert!(outcome.attack_score > outcome.defense_score);
    }

    #[test]
    fn bonuses_shift_the_odds() {
        // Equal forces, but the defender has full district defense and role bonus:
        // defender factor is at least 10000 + 5000 + 5000 - 1000 = 19000,
        // attacker factor at most 10000 + 1000 = 11000. Defender always holds.
        let defended = BattleInput {
            attack_value: 1_000,
            defense_value: 1_000,
            assault_bonus_bps: 0,
            defense_bonus_bps: 5_000,
            intel_advantage_bps: 0,
            district_defense_bps: 5_000,
        };
        for seed in 0..200u64 {
            let mut rng = RngStream::keyed(seed, Tick::from_ticks(2), RngDomain::Battle, "def");
            let outcome = resolve_battle(&defended, &mut rng).expect("battle");
            assert!(!outcome.attacker_wins, "seed {seed}");
        }

        // Equal forces and a strong intelligence edge: attacker factor at least
        // 10000 + 5000 + 3000 - 1000 = 17000 vs defender at most 11000.
        let informed = BattleInput {
            attack_value: 1_000,
            defense_value: 1_000,
            assault_bonus_bps: 0,
            defense_bonus_bps: 0,
            intel_advantage_bps: 5_000,
            district_defense_bps: 0,
        };
        for seed in 0..200u64 {
            let mut rng = RngStream::keyed(seed, Tick::from_ticks(2), RngDomain::Battle, "intel");
            let outcome = resolve_battle(&informed, &mut rng).expect("battle");
            assert!(outcome.attacker_wins, "seed {seed}");
        }
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        let mut rng = RngStream::keyed(1, Tick::from_ticks(0), RngDomain::Battle, "bad");

        let input = BattleInput {
            attack_value: 0,
            ..even_battle()
        };
        assert_eq!(
            resolve_battle(&input, &mut rng),
            Err(CombatError::ZeroAttackForce)
        );

        let input = BattleInput {
            defense_value: 0,
            ..even_battle()
        };
        assert_eq!(
            resolve_battle(&input, &mut rng),
            Err(CombatError::ZeroDefenseForce)
        );

        let input = BattleInput {
            assault_bonus_bps: 5_001,
            ..even_battle()
        };
        assert_eq!(
            resolve_battle(&input, &mut rng),
            Err(CombatError::BonusOutOfRange {
                name: "assault_bonus_bps",
                value: 5_001
            })
        );

        let input = BattleInput {
            district_defense_bps: -1,
            ..even_battle()
        };
        assert_eq!(
            resolve_battle(&input, &mut rng),
            Err(CombatError::BonusOutOfRange {
                name: "district_defense_bps",
                value: -1
            })
        );
    }
}
