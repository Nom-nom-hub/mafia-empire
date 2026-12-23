//! Crime resolution: success chance, seeded roll and reward range.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::money::{BasisPoints, MoneyCents};
use crate::ranks::CriminalRank;
use crate::rng::RngStream;

/// Lowest possible success chance: 5%. A crime is never certain to fail.
pub const MIN_CHANCE_BPS: i32 = 500;
/// Highest possible success chance: 95%. A crime is never certain to succeed.
pub const MAX_CHANCE_BPS: i32 = 9_500;

/// Crime tiers 1 to 5. The tier sets the lowest criminal rank that may try it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrimeTier {
    One,
    Two,
    Three,
    Four,
    Five,
}

/// Every tier, lowest to highest.
pub const ALL_CRIME_TIERS: [CrimeTier; 5] = [
    CrimeTier::One,
    CrimeTier::Two,
    CrimeTier::Three,
    CrimeTier::Four,
    CrimeTier::Five,
];

impl CrimeTier {
    /// Tier number 1..=5.
    pub const fn number(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
            Self::Four => 4,
            Self::Five => 5,
        }
    }

    /// Tier from its number.
    pub const fn from_number(number: u8) -> Option<Self> {
        match number {
            1 => Some(Self::One),
            2 => Some(Self::Two),
            3 => Some(Self::Three),
            4 => Some(Self::Four),
            5 => Some(Self::Five),
            _ => None,
        }
    }

    /// Lowest criminal rank that may attempt this tier.
    pub const fn min_rank(self) -> CriminalRank {
        match self {
            Self::One => CriminalRank::Civilian,
            Self::Two => CriminalRank::Associate,
            Self::Three => CriminalRank::Runner,
            Self::Four => CriminalRank::Collector,
            Self::Five => CriminalRank::Lieutenant,
        }
    }
}

/// True when `rank` may attempt a crime of `tier`.
pub fn can_attempt_crime(rank: CriminalRank, tier: CrimeTier) -> bool {
    rank.at_least(tier.min_rank())
}

/// Inputs to the success chance formula.
///
/// `chance_bps = clamp(base + (attribute - difficulty) * 100 + skill_rank * 250
///               + item_bonus + crew_bonus - heat_penalty, 500, 9500)`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrimeCheck {
    /// Base chance from the crime definition, in basis points (0..=10000).
    pub base_bps: i32,
    /// Relevant attribute of the character (1..=100).
    pub attribute_value: u8,
    /// Difficulty of the operation (1..=100).
    pub difficulty: u8,
    /// Rank of the relevant skill (0..=5).
    pub skill_rank: u8,
    /// Bonus from equipment and vehicles, in basis points.
    pub item_bonus_bps: i32,
    /// Bonus from crew members, in basis points.
    pub crew_bonus_bps: i32,
    /// Penalty from heat and police attention, in basis points (subtracted).
    pub heat_penalty_bps: i32,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CrimeError {
    #[error("attribute value {0} is outside 1..=100")]
    AttributeOutOfRange(u8),
    #[error("difficulty {0} is outside 1..=100")]
    DifficultyOutOfRange(u8),
    #[error("skill rank {0} is outside 0..=5")]
    SkillRankOutOfRange(u8),
    #[error("base chance {0} bps is outside 0..=10000")]
    BaseChanceOutOfRange(i32),
    #[error("modifier {name} = {value} bps is outside -5000..=5000")]
    ModifierOutOfRange { name: &'static str, value: i32 },
    #[error("reward range is invalid: min {min} cents, max {max} cents")]
    InvalidRewardRange { min: i64, max: i64 },
}

const MAX_MODIFIER_BPS: i32 = 5_000;

impl CrimeCheck {
    /// Validate the inputs and return the exact success chance.
    pub fn success_chance_bps(&self) -> Result<BasisPoints, CrimeError> {
        if !(1..=100).contains(&self.attribute_value) {
            return Err(CrimeError::AttributeOutOfRange(self.attribute_value));
        }
        if !(1..=100).contains(&self.difficulty) {
            return Err(CrimeError::DifficultyOutOfRange(self.difficulty));
        }
        if self.skill_rank > 5 {
            return Err(CrimeError::SkillRankOutOfRange(self.skill_rank));
        }
        if !(0..=10_000).contains(&self.base_bps) {
            return Err(CrimeError::BaseChanceOutOfRange(self.base_bps));
        }
        for (name, value) in [
            ("item_bonus_bps", self.item_bonus_bps),
            ("crew_bonus_bps", self.crew_bonus_bps),
            ("heat_penalty_bps", self.heat_penalty_bps),
        ] {
            if !(-MAX_MODIFIER_BPS..=MAX_MODIFIER_BPS).contains(&value) {
                return Err(CrimeError::ModifierOutOfRange { name, value });
            }
        }

        let attribute_delta = (i32::from(self.attribute_value) - i32::from(self.difficulty)) * 100;
        let skill_delta = i32::from(self.skill_rank) * 250;
        let raw = self.base_bps
            + attribute_delta
            + skill_delta
            + self.item_bonus_bps
            + self.crew_bonus_bps
            - self.heat_penalty_bps;
        Ok(BasisPoints::from_bps(
            raw.clamp(MIN_CHANCE_BPS, MAX_CHANCE_BPS),
        ))
    }
}

/// Result of one crime roll. `roll` is the raw draw in `0..=9999`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrimeResolution {
    pub success: bool,
    pub roll: u16,
    pub chance_bps: u16,
}

/// Compute the chance, draw one number from the keyed stream and decide.
///
/// The same `(world_seed, tick, domain, entity_id)` stream always gives the
/// same roll, independent of call order.
pub fn resolve_crime(
    check: &CrimeCheck,
    rng: &mut RngStream,
) -> Result<CrimeResolution, CrimeError> {
    let chance = check.success_chance_bps()?;
    let roll = rng.below(10_000);
    Ok(CrimeResolution {
        success: i32::try_from(roll).unwrap_or(i32::MAX) < chance.bps(),
        roll: u16::try_from(roll).unwrap_or(u16::MAX),
        chance_bps: u16::try_from(chance.bps()).unwrap_or(0),
    })
}

/// Draw a reward in `[min, max]`, both ends inclusive.
pub fn roll_reward_cents(
    min: MoneyCents,
    max: MoneyCents,
    rng: &mut RngStream,
) -> Result<MoneyCents, CrimeError> {
    if min.cents() < 0 || max.cents() < min.cents() {
        return Err(CrimeError::InvalidRewardRange {
            min: min.cents(),
            max: max.cents(),
        });
    }
    let span = (max.cents() - min.cents()) as u64 + 1;
    let draw = (u64::from(rng.next_u32()) * span) >> 32;
    Ok(MoneyCents::from_cents(min.cents() + draw as i64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::RngDomain;
    use crate::time::Tick;

    fn base_check() -> CrimeCheck {
        CrimeCheck {
            base_bps: 5_000,
            attribute_value: 60,
            difficulty: 50,
            skill_rank: 2,
            item_bonus_bps: 300,
            crew_bonus_bps: 200,
            heat_penalty_bps: 400,
        }
    }

    #[test]
    fn chance_formula_matches_the_documented_math() {
        // 5000 + (60 - 50) * 100 + 2 * 250 + 300 + 200 - 400 = 6600
        assert_eq!(
            base_check().success_chance_bps(),
            Ok(BasisPoints::from_bps(6_600))
        );
    }

    #[test]
    fn chance_is_clamped_between_five_and_ninety_five_percent() {
        let hopeless = CrimeCheck {
            base_bps: 0,
            attribute_value: 1,
            difficulty: 100,
            skill_rank: 0,
            item_bonus_bps: 0,
            crew_bonus_bps: 0,
            heat_penalty_bps: 5_000,
        };
        assert_eq!(
            hopeless.success_chance_bps(),
            Ok(BasisPoints::from_bps(MIN_CHANCE_BPS))
        );

        let sure = CrimeCheck {
            base_bps: 10_000,
            attribute_value: 100,
            difficulty: 1,
            skill_rank: 5,
            item_bonus_bps: 5_000,
            crew_bonus_bps: 5_000,
            heat_penalty_bps: 0,
        };
        assert_eq!(
            sure.success_chance_bps(),
            Ok(BasisPoints::from_bps(MAX_CHANCE_BPS))
        );
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        let mut check = base_check();
        check.attribute_value = 0;
        assert_eq!(
            check.success_chance_bps(),
            Err(CrimeError::AttributeOutOfRange(0))
        );

        let mut check = base_check();
        check.difficulty = 0;
        assert_eq!(
            check.success_chance_bps(),
            Err(CrimeError::DifficultyOutOfRange(0))
        );

        let mut check = base_check();
        check.difficulty = 101;
        assert_eq!(
            check.success_chance_bps(),
            Err(CrimeError::DifficultyOutOfRange(101))
        );

        let mut check = base_check();
        check.skill_rank = 6;
        assert_eq!(
            check.success_chance_bps(),
            Err(CrimeError::SkillRankOutOfRange(6))
        );

        let mut check = base_check();
        check.base_bps = 10_001;
        assert_eq!(
            check.success_chance_bps(),
            Err(CrimeError::BaseChanceOutOfRange(10_001))
        );

        let mut check = base_check();
        check.crew_bonus_bps = 5_001;
        assert_eq!(
            check.success_chance_bps(),
            Err(CrimeError::ModifierOutOfRange {
                name: "crew_bonus_bps",
                value: 5_001
            })
        );
    }

    #[test]
    fn resolution_is_reproducible_from_the_keyed_stream() {
        let check = base_check();
        let run = || {
            let mut rng = RngStream::keyed(99, Tick::from_ticks(7), RngDomain::Crime, "op-1");
            resolve_crime(&check, &mut rng).expect("resolve")
        };
        let first = run();
        let second = run();
        assert_eq!(first, second);
        assert!(first.roll < 10_000);
        assert_eq!(first.chance_bps, 6_600);
        assert_eq!(first.success, i32::from(first.roll) < 6_600);

        // The roll is the first draw of the stream, in 0..10000.
        let mut rng = RngStream::keyed(99, Tick::from_ticks(7), RngDomain::Crime, "op-1");
        assert_eq!(u32::from(first.roll), rng.below(10_000));
    }

    #[test]
    fn resolution_follows_the_chance_over_many_seeds() {
        let check = CrimeCheck {
            base_bps: 5_000,
            attribute_value: 50,
            difficulty: 50,
            skill_rank: 0,
            item_bonus_bps: 0,
            crew_bonus_bps: 0,
            heat_penalty_bps: 0,
        };
        let mut successes = 0;
        let mut rolls = Vec::new();
        for seed in 0..1_000u64 {
            let mut rng = RngStream::keyed(seed, Tick::from_ticks(1), RngDomain::Crime, "op");
            let result = resolve_crime(&check, &mut rng).expect("resolve");
            assert_eq!(result.chance_bps, 5_000);
            if result.success {
                successes += 1;
            }
            rolls.push(result.roll);
        }
        assert!((420..=580).contains(&successes), "successes = {successes}");
        // Streams are not all identical.
        assert!(rolls.windows(2).any(|pair| pair[0] != pair[1]));
    }

    #[test]
    fn five_percent_and_ninety_five_percent_are_respected() {
        let low = CrimeCheck {
            base_bps: 0,
            attribute_value: 1,
            difficulty: 100,
            skill_rank: 0,
            item_bonus_bps: 0,
            crew_bonus_bps: 0,
            heat_penalty_bps: 5_000,
        };
        let high = CrimeCheck {
            base_bps: 10_000,
            attribute_value: 100,
            difficulty: 1,
            skill_rank: 5,
            item_bonus_bps: 5_000,
            crew_bonus_bps: 5_000,
            heat_penalty_bps: 0,
        };
        let mut low_hits = 0;
        let mut high_hits = 0;
        for seed in 0..500u64 {
            let mut rng = RngStream::keyed(seed, Tick::from_ticks(3), RngDomain::Crime, "low");
            if resolve_crime(&low, &mut rng).expect("low").success {
                low_hits += 1;
            }
            let mut rng = RngStream::keyed(seed, Tick::from_ticks(3), RngDomain::Crime, "high");
            if resolve_crime(&high, &mut rng).expect("high").success {
                high_hits += 1;
            }
        }
        assert!((5..=55).contains(&low_hits), "low_hits = {low_hits}");
        assert!((450..=500).contains(&high_hits), "high_hits = {high_hits}");
    }

    #[test]
    fn reward_roll_stays_in_range() {
        let min = MoneyCents::from_cents(1_000);
        let max = MoneyCents::from_cents(5_000);
        let run = || {
            let mut rng = RngStream::keyed(4, Tick::from_ticks(2), RngDomain::CrimeReward, "r");
            roll_reward_cents(min, max, &mut rng).expect("reward")
        };
        let first = run();
        assert_eq!(first, run());
        assert!((min.cents()..=max.cents()).contains(&first.cents()));

        for seed in 0..300u64 {
            let mut rng = RngStream::keyed(seed, Tick::from_ticks(2), RngDomain::CrimeReward, "r");
            let value = roll_reward_cents(min, max, &mut rng).expect("reward");
            assert!((min.cents()..=max.cents()).contains(&value.cents()));
        }

        let mut rng = RngStream::keyed(1, Tick::from_ticks(0), RngDomain::CrimeReward, "fixed");
        assert_eq!(roll_reward_cents(min, min, &mut rng), Ok(min));
    }

    #[test]
    fn invalid_reward_ranges_are_rejected() {
        let mut rng = RngStream::keyed(1, Tick::from_ticks(0), RngDomain::CrimeReward, "bad");
        assert!(matches!(
            roll_reward_cents(
                MoneyCents::from_cents(-1),
                MoneyCents::from_cents(10),
                &mut rng
            ),
            Err(CrimeError::InvalidRewardRange { .. })
        ));
        assert!(matches!(
            roll_reward_cents(
                MoneyCents::from_cents(20),
                MoneyCents::from_cents(10),
                &mut rng
            ),
            Err(CrimeError::InvalidRewardRange { .. })
        ));
    }

    #[test]
    fn tiers_map_to_ranks() {
        assert_eq!(CrimeTier::One.number(), 1);
        assert_eq!(CrimeTier::Five.number(), 5);
        assert_eq!(CrimeTier::from_number(3), Some(CrimeTier::Three));
        assert_eq!(CrimeTier::from_number(0), None);
        assert_eq!(CrimeTier::from_number(6), None);
        for tier in ALL_CRIME_TIERS {
            assert!(can_attempt_crime(tier.min_rank(), tier));
            assert!(!can_attempt_crime(CriminalRank::Civilian, tier) || tier == CrimeTier::One);
        }
        assert!(can_attempt_crime(CriminalRank::Don, CrimeTier::Five));
        assert!(!can_attempt_crime(CriminalRank::Runner, CrimeTier::Four));
        assert!(can_attempt_crime(CriminalRank::Collector, CrimeTier::Four));
    }
}
