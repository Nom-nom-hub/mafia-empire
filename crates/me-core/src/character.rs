//! Character attributes, backgrounds and XP progression.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ranks::CriminalRank;

/// The nine character attributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Attribute {
    Strength,
    Agility,
    Endurance,
    Intellect,
    Cunning,
    Charisma,
    Connections,
    Nerve,
    Streetwise,
}

/// Every attribute, in the fixed order used by presets and saves.
pub const ALL_ATTRIBUTES: [Attribute; 9] = [
    Attribute::Strength,
    Attribute::Agility,
    Attribute::Endurance,
    Attribute::Intellect,
    Attribute::Cunning,
    Attribute::Charisma,
    Attribute::Connections,
    Attribute::Nerve,
    Attribute::Streetwise,
];

/// Lowest attribute value.
pub const MIN_ATTRIBUTE: u8 = 1;
/// Highest attribute value.
pub const MAX_ATTRIBUTE: u8 = 100;
/// Highest character level.
pub const MAX_LEVEL: u32 = 100;
/// Every starting background sums to this many attribute points.
pub const STARTING_ATTRIBUTE_SUM: u32 = 45;
/// XP for each level step: level L needs `100 * (L - 1)^2` total XP.
const XP_STEP: u64 = 100;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CharacterError {
    #[error(
        "attribute value {value} for {attribute:?} is outside {MIN_ATTRIBUTE}..={MAX_ATTRIBUTE}"
    )]
    AttributeOutOfRange { attribute: Attribute, value: u8 },
    #[error("attribute set is missing {0:?}")]
    MissingAttribute(Attribute),
    #[error("attribute set lists {0:?} more than once")]
    DuplicateAttribute(Attribute),
    #[error("spending {points} points would push {attribute:?} above {MAX_ATTRIBUTE}")]
    AttributeCapExceeded { attribute: Attribute, points: u8 },
    #[error("level {0} is outside 1..={MAX_LEVEL}")]
    InvalidLevel(u32),
}

/// The nine attributes of one character. Ordered map, so hashing and
/// serialization are deterministic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributeSet {
    values: BTreeMap<Attribute, u8>,
}

impl AttributeSet {
    /// Build a set that must contain all nine attributes exactly once.
    pub fn from_pairs(
        pairs: impl IntoIterator<Item = (Attribute, u8)>,
    ) -> Result<Self, CharacterError> {
        let mut values = BTreeMap::new();
        for (attribute, value) in pairs {
            if !(MIN_ATTRIBUTE..=MAX_ATTRIBUTE).contains(&value) {
                return Err(CharacterError::AttributeOutOfRange { attribute, value });
            }
            if values.insert(attribute, value).is_some() {
                return Err(CharacterError::DuplicateAttribute(attribute));
            }
        }
        for attribute in ALL_ATTRIBUTES {
            if !values.contains_key(&attribute) {
                return Err(CharacterError::MissingAttribute(attribute));
            }
        }
        Ok(Self { values })
    }

    /// Value of one attribute.
    pub fn get(&self, attribute: Attribute) -> u8 {
        self.values
            .get(&attribute)
            .copied()
            .unwrap_or(MIN_ATTRIBUTE)
    }

    /// Sum of all nine values.
    pub fn total(&self) -> u32 {
        self.values.values().map(|value| u32::from(*value)).sum()
    }

    /// Spend attribute points on one attribute, up to `MAX_ATTRIBUTE`.
    pub fn spend(&mut self, attribute: Attribute, points: u8) -> Result<(), CharacterError> {
        if points == 0 {
            return Ok(());
        }
        let current = self.get(attribute);
        let new_value = u16::from(current) + u16::from(points);
        if new_value > u16::from(MAX_ATTRIBUTE) {
            return Err(CharacterError::AttributeCapExceeded { attribute, points });
        }
        self.values.insert(
            attribute,
            u8::try_from(new_value)
                .map_err(|_| CharacterError::AttributeCapExceeded { attribute, points })?,
        );
        Ok(())
    }
}

/// Starting backgrounds. Each gives a different shape, same point total.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    StreetKid,
    Bookkeeper,
    Enforcer,
    Fixer,
    Heir,
}

/// Every background, in a fixed order.
pub const ALL_BACKGROUNDS: [Background; 5] = [
    Background::StreetKid,
    Background::Bookkeeper,
    Background::Enforcer,
    Background::Fixer,
    Background::Heir,
];

impl Background {
    /// Stable id used in content files and saves.
    pub const fn id(self) -> &'static str {
        match self {
            Self::StreetKid => "street_kid",
            Self::Bookkeeper => "bookkeeper",
            Self::Enforcer => "enforcer",
            Self::Fixer => "fixer",
            Self::Heir => "heir",
        }
    }

    /// Starting attributes in `ALL_ATTRIBUTES` order.
    /// Order: Strength, Agility, Endurance, Intellect, Cunning, Charisma,
    /// Connections, Nerve, Streetwise.
    pub const fn values(self) -> [u8; 9] {
        match self {
            Self::StreetKid => [6, 6, 6, 3, 5, 3, 2, 6, 8],
            Self::Bookkeeper => [3, 3, 4, 8, 6, 6, 7, 4, 4],
            Self::Enforcer => [9, 5, 8, 3, 4, 4, 3, 7, 2],
            Self::Fixer => [3, 4, 4, 6, 7, 7, 7, 3, 4],
            Self::Heir => [3, 3, 4, 7, 5, 8, 9, 3, 3],
        }
    }

    /// Starting attribute set for this background.
    pub fn preset(self) -> AttributeSet {
        let values = self.values();
        AttributeSet {
            values: ALL_ATTRIBUTES
                .into_iter()
                .zip(values)
                .collect::<BTreeMap<_, _>>(),
        }
    }
}

/// Cumulative XP needed to reach `level`. Level 1 needs 0 XP.
pub fn xp_for_level(level: u32) -> Result<u64, CharacterError> {
    if !(1..=MAX_LEVEL).contains(&level) {
        return Err(CharacterError::InvalidLevel(level));
    }
    let steps = u64::from(level - 1);
    Ok(XP_STEP * steps * steps)
}

/// The highest level reached with `total_xp`.
pub fn level_for_xp(total_xp: u64) -> u32 {
    let mut level = 1;
    while level < MAX_LEVEL {
        let next = level + 1;
        let steps = u64::from(next - 1);
        if total_xp >= XP_STEP * steps * steps {
            level = next;
        } else {
            break;
        }
    }
    level
}

/// Skill points earned at `level` (one per level above 1).
pub fn skill_points_for_level(level: u32) -> Result<u32, CharacterError> {
    if !(1..=MAX_LEVEL).contains(&level) {
        return Err(CharacterError::InvalidLevel(level));
    }
    Ok(level - 1)
}

/// Attribute points earned at `level` (one per level above 1).
pub fn attribute_points_for_level(level: u32) -> Result<u32, CharacterError> {
    if !(1..=MAX_LEVEL).contains(&level) {
        return Err(CharacterError::InvalidLevel(level));
    }
    Ok(level - 1)
}

/// Criminal rank earned by a total XP amount (see `CriminalRank::from_xp`).
pub fn rank_for_xp(total_xp: u64) -> CriminalRank {
    CriminalRank::from_xp(total_xp)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_pairs() -> Vec<(Attribute, u8)> {
        ALL_ATTRIBUTES
            .into_iter()
            .map(|attribute| (attribute, 5u8))
            .collect()
    }

    #[test]
    fn attribute_set_requires_every_attribute_once() {
        let set = AttributeSet::from_pairs(sample_pairs()).expect("valid set");
        assert_eq!(set.total(), 45);
        assert_eq!(set.get(Attribute::Strength), 5);

        let mut missing = sample_pairs();
        missing.pop();
        assert_eq!(
            AttributeSet::from_pairs(missing),
            Err(CharacterError::MissingAttribute(Attribute::Streetwise))
        );

        let mut duplicate = sample_pairs();
        duplicate.push((Attribute::Strength, 6));
        assert_eq!(
            AttributeSet::from_pairs(duplicate),
            Err(CharacterError::DuplicateAttribute(Attribute::Strength))
        );
    }

    #[test]
    fn attribute_values_must_be_in_range() {
        let mut pairs = sample_pairs();
        pairs[0] = (Attribute::Strength, 0);
        assert_eq!(
            AttributeSet::from_pairs(pairs),
            Err(CharacterError::AttributeOutOfRange {
                attribute: Attribute::Strength,
                value: 0
            })
        );
        let mut pairs = sample_pairs();
        pairs[1] = (Attribute::Agility, 101);
        assert_eq!(
            AttributeSet::from_pairs(pairs),
            Err(CharacterError::AttributeOutOfRange {
                attribute: Attribute::Agility,
                value: 101
            })
        );
    }

    #[test]
    fn spending_points_respects_the_cap() {
        let mut set = Background::Enforcer.preset();
        let before = set.get(Attribute::Strength);
        set.spend(Attribute::Strength, 5).expect("spend");
        assert_eq!(set.get(Attribute::Strength), before + 5);
        set.spend(Attribute::Strength, 0).expect("zero is a no-op");

        let remaining = MAX_ATTRIBUTE - set.get(Attribute::Strength);
        set.spend(Attribute::Strength, remaining)
            .expect("fill to cap");
        assert_eq!(set.get(Attribute::Strength), MAX_ATTRIBUTE);
        assert_eq!(
            set.spend(Attribute::Strength, 1),
            Err(CharacterError::AttributeCapExceeded {
                attribute: Attribute::Strength,
                points: 1
            })
        );
    }

    #[test]
    fn every_background_sums_to_the_same_points_and_is_in_range() {
        for background in ALL_BACKGROUNDS {
            let preset = background.preset();
            assert_eq!(preset.total(), STARTING_ATTRIBUTE_SUM, "{background:?} sum");
            for attribute in ALL_ATTRIBUTES {
                let value = preset.get(attribute);
                assert!(
                    (MIN_ATTRIBUTE..=MAX_ATTRIBUTE).contains(&value),
                    "{background:?}/{attribute:?} = {value}"
                );
            }
        }
    }

    #[test]
    fn backgrounds_have_different_shapes() {
        let enforcer = Background::Enforcer.preset();
        let bookkeeper = Background::Bookkeeper.preset();
        let fixer = Background::Fixer.preset();
        assert!(enforcer.get(Attribute::Strength) > bookkeeper.get(Attribute::Strength));
        assert!(bookkeeper.get(Attribute::Intellect) > enforcer.get(Attribute::Intellect));
        assert!(fixer.get(Attribute::Charisma) >= 7);
        assert!(fixer.get(Attribute::Connections) >= 7);
    }

    #[test]
    fn xp_curve_boundaries() {
        assert_eq!(xp_for_level(1), Ok(0));
        assert_eq!(xp_for_level(2), Ok(100));
        assert_eq!(xp_for_level(3), Ok(400));
        assert_eq!(xp_for_level(10), Ok(8_100));
        assert_eq!(xp_for_level(100), Ok(980_100));
        assert_eq!(xp_for_level(0), Err(CharacterError::InvalidLevel(0)));
        assert_eq!(xp_for_level(101), Err(CharacterError::InvalidLevel(101)));
    }

    #[test]
    fn level_for_xp_matches_the_curve() {
        assert_eq!(level_for_xp(0), 1);
        assert_eq!(level_for_xp(99), 1);
        assert_eq!(level_for_xp(100), 2);
        assert_eq!(level_for_xp(399), 2);
        assert_eq!(level_for_xp(400), 3);
        assert_eq!(level_for_xp(8_099), 9);
        assert_eq!(level_for_xp(8_100), 10);
        assert_eq!(level_for_xp(980_099), 99);
        assert_eq!(level_for_xp(980_100), 100);
        assert_eq!(level_for_xp(u64::MAX), 100);
    }

    #[test]
    fn curve_and_inverse_agree_for_every_level() {
        for level in 1..=MAX_LEVEL {
            let xp = xp_for_level(level).expect("xp");
            assert_eq!(level_for_xp(xp), level, "level {level}");
            if level > 1 {
                assert_eq!(level_for_xp(xp - 1), level - 1, "just below level {level}");
            }
        }
    }

    #[test]
    fn points_per_level() {
        assert_eq!(skill_points_for_level(1), Ok(0));
        assert_eq!(skill_points_for_level(5), Ok(4));
        assert_eq!(attribute_points_for_level(5), Ok(4));
        assert_eq!(
            skill_points_for_level(0),
            Err(CharacterError::InvalidLevel(0))
        );
        assert_eq!(
            attribute_points_for_level(101),
            Err(CharacterError::InvalidLevel(101))
        );
    }

    #[test]
    fn rank_for_xp_delegates_to_the_rank_table() {
        assert_eq!(rank_for_xp(0), CriminalRank::Civilian);
        assert_eq!(rank_for_xp(900), CriminalRank::Runner);
        assert_eq!(rank_for_xp(50_000), CriminalRank::Don);
    }
}
