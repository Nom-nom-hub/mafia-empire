//! Content count targets from the GDD (section 18) and the checks that
//! enforce them.

use std::fmt;

use me_core::ALL_PROPERTY_CLASSES;

use crate::kinds::{CrimeCategory, Industry};
use crate::{ContentCounts, ContentPack};

/// One count target: the brief minimum and the planned full-pack count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BriefTarget {
    /// Field name in `ContentCounts`.
    pub name: &'static str,
    /// Minimum the brief requires.
    pub minimum: u32,
    /// Count planned for the full catalogue in Phase 6.
    pub planned: u32,
}

/// Every brief target. The full pack must reach at least `minimum` of each.
pub const BRIEF_TARGETS: [BriefTarget; 10] = [
    BriefTarget {
        name: "cities",
        minimum: 5,
        planned: 5,
    },
    BriefTarget {
        name: "districts",
        minimum: 50,
        planned: 52,
    },
    BriefTarget {
        name: "crimes",
        minimum: 100,
        planned: 110,
    },
    BriefTarget {
        name: "businesses",
        minimum: 30,
        planned: 32,
    },
    BriefTarget {
        name: "properties",
        minimum: 50,
        planned: 54,
    },
    BriefTarget {
        name: "items",
        minimum: 100,
        planned: 110,
    },
    BriefTarget {
        name: "vehicles",
        minimum: 40,
        planned: 44,
    },
    BriefTarget {
        name: "skills",
        minimum: 20,
        planned: 24,
    },
    BriefTarget {
        name: "achievements",
        minimum: 50,
        planned: 56,
    },
    BriefTarget {
        name: "events",
        minimum: 100,
        planned: 120,
    },
];

/// Category targets: every crime category, industry and property class must
/// have at least one definition in the full pack.
pub const CATEGORY_TARGETS: [&str; 3] = [
    "crime categories (10)",
    "business industries (8)",
    "property classes (9)",
];

/// A count that is below its brief minimum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetMiss {
    pub name: &'static str,
    pub actual: u32,
    pub minimum: u32,
    pub planned: u32,
}

impl fmt::Display for TargetMiss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {} of at least {} (planned {})",
            self.name, self.actual, self.minimum, self.planned
        )
    }
}

/// Compare counts against every brief minimum. Empty means all targets pass.
pub fn check_targets(counts: &ContentCounts) -> Vec<TargetMiss> {
    let pairs = counts.as_pairs();
    let mut misses = Vec::new();
    for target in BRIEF_TARGETS {
        let actual = pairs
            .iter()
            .find(|(name, _)| *name == target.name)
            .map(|(_, value)| *value)
            .unwrap_or(0);
        if actual < target.minimum {
            misses.push(TargetMiss {
                name: target.name,
                actual,
                minimum: target.minimum,
                planned: target.planned,
            });
        }
    }
    misses
}

/// True when every brief count target is met.
pub fn meets_brief_targets(counts: &ContentCounts) -> bool {
    check_targets(counts).is_empty()
}

/// Gaps in category coverage: crime categories, industries and property
/// classes that no definition uses. Empty means full coverage.
pub fn category_gaps(pack: &ContentPack) -> Vec<String> {
    let mut gaps = Vec::new();
    for category in CrimeCategory::ALL {
        if !pack.crimes.iter().any(|crime| crime.category == category) {
            gaps.push(format!("crime category {category:?} has no crimes"));
        }
    }
    for industry in Industry::ALL {
        if !pack
            .businesses
            .iter()
            .any(|business| business.industry == industry)
        {
            gaps.push(format!("industry {industry:?} has no businesses"));
        }
    }
    for class in ALL_PROPERTY_CLASSES {
        if !pack
            .properties
            .iter()
            .any(|property| property.class == class)
        {
            gaps.push(format!("property class {class:?} has no properties"));
        }
    }
    gaps
}

/// Full brief check for a pack: every count minimum plus category coverage.
/// An empty result means the pack meets the GDD content targets.
pub fn check_brief(pack: &ContentPack) -> Vec<String> {
    let mut problems: Vec<String> = check_targets(&pack.counts())
        .into_iter()
        .map(|miss| miss.to_string())
        .collect();
    problems.extend(category_gaps(pack));
    problems
}
