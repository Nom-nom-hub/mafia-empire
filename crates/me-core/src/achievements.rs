//! Achievement triggers: progress from lifetime record counters, unlock once,
//! pay a reward once.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::money::MoneyCents;
use crate::time::Tick;

/// Lifetime record counters that achievements read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AchievementMetric {
    CrimesCompleted,
    CrimesFailed,
    MoneyEarnedCents,
    MoneyLostCents,
    WarsWon,
    WarsLost,
    Arrests,
    DistrictsHeld,
    ElectionsWon,
    Betrayals,
    BusinessesOwned,
    PropertiesOwned,
}

/// Every metric, in a fixed order.
pub const ALL_METRICS: [AchievementMetric; 12] = [
    AchievementMetric::CrimesCompleted,
    AchievementMetric::CrimesFailed,
    AchievementMetric::MoneyEarnedCents,
    AchievementMetric::MoneyLostCents,
    AchievementMetric::WarsWon,
    AchievementMetric::WarsLost,
    AchievementMetric::Arrests,
    AchievementMetric::DistrictsHeld,
    AchievementMetric::ElectionsWon,
    AchievementMetric::Betrayals,
    AchievementMetric::BusinessesOwned,
    AchievementMetric::PropertiesOwned,
];

/// Lifetime counters of one character (mirrors `character_records`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterRecord {
    pub crimes_completed: u64,
    pub crimes_failed: u64,
    pub money_earned_cents: i64,
    pub money_lost_cents: i64,
    pub wars_won: u32,
    pub wars_lost: u32,
    pub arrests: u32,
    pub districts_held: u32,
    pub elections_won: u32,
    pub betrayals: u32,
    pub businesses_owned: u32,
    pub properties_owned: u32,
}

impl CharacterRecord {
    /// Current value of one metric. Negative money counts as 0.
    pub fn value(&self, metric: AchievementMetric) -> u64 {
        let money = |cents: i64| u64::try_from(cents).unwrap_or(0);
        match metric {
            AchievementMetric::CrimesCompleted => self.crimes_completed,
            AchievementMetric::CrimesFailed => self.crimes_failed,
            AchievementMetric::MoneyEarnedCents => money(self.money_earned_cents),
            AchievementMetric::MoneyLostCents => money(self.money_lost_cents),
            AchievementMetric::WarsWon => u64::from(self.wars_won),
            AchievementMetric::WarsLost => u64::from(self.wars_lost),
            AchievementMetric::Arrests => u64::from(self.arrests),
            AchievementMetric::DistrictsHeld => u64::from(self.districts_held),
            AchievementMetric::ElectionsWon => u64::from(self.elections_won),
            AchievementMetric::Betrayals => u64::from(self.betrayals),
            AchievementMetric::BusinessesOwned => u64::from(self.businesses_owned),
            AchievementMetric::PropertiesOwned => u64::from(self.properties_owned),
        }
    }
}

/// An achievement definition as the rules see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AchievementDef {
    pub id: String,
    pub metric: AchievementMetric,
    /// Value of the metric that unlocks the achievement (at least 1).
    pub target: u64,
    /// XP paid on unlock.
    pub reward_xp: u64,
    /// Cash paid on unlock (0 = none).
    pub reward_cents: MoneyCents,
}

/// Progress and claim state of one achievement for one character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AchievementState {
    pub progress: u64,
    pub unlocked: bool,
    pub unlocked_tick: Option<Tick>,
    pub claimed: bool,
}

/// What one evaluation unlocked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AchievementUnlock {
    pub id: String,
    pub reward_xp: u64,
    pub reward_cents: MoneyCents,
    pub at_tick: Tick,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AchievementError {
    #[error("achievement id is empty")]
    EmptyId,
    #[error("duplicate achievement id '{0}'")]
    DuplicateId(String),
    #[error("achievement '{0}' has target 0; target must be at least 1")]
    ZeroTarget(String),
    #[error("achievement '{0}' has a negative cash reward")]
    NegativeReward(String),
}

/// Check definitions: unique non-empty ids, target >= 1, reward >= 0.
pub fn validate_defs(defs: &[AchievementDef]) -> Result<(), AchievementError> {
    let mut seen: Vec<&str> = Vec::with_capacity(defs.len());
    for def in defs {
        if def.id.trim().is_empty() {
            return Err(AchievementError::EmptyId);
        }
        if seen.contains(&def.id.as_str()) {
            return Err(AchievementError::DuplicateId(def.id.clone()));
        }
        if def.target == 0 {
            return Err(AchievementError::ZeroTarget(def.id.clone()));
        }
        if def.reward_cents.cents() < 0 {
            return Err(AchievementError::NegativeReward(def.id.clone()));
        }
        seen.push(&def.id);
    }
    Ok(())
}

/// Progress toward one achievement, capped at its target.
pub fn progress_for(record: &CharacterRecord, def: &AchievementDef) -> u64 {
    record.value(def.metric).min(def.target)
}

/// Update progress for every definition and unlock newly completed ones.
///
/// An unlock happens once: a later call does not pay again.
pub fn evaluate(
    record: &CharacterRecord,
    defs: &[AchievementDef],
    states: &mut BTreeMap<String, AchievementState>,
    tick: Tick,
) -> Result<Vec<AchievementUnlock>, AchievementError> {
    validate_defs(defs)?;
    let mut unlocks = Vec::new();
    for def in defs {
        let state = states.entry(def.id.clone()).or_default();
        state.progress = progress_for(record, def);
        if !state.unlocked && state.progress >= def.target {
            state.unlocked = true;
            state.unlocked_tick = Some(tick);
            unlocks.push(AchievementUnlock {
                id: def.id.clone(),
                reward_xp: def.reward_xp,
                reward_cents: def.reward_cents,
                at_tick: tick,
            });
        }
    }
    Ok(unlocks)
}

/// Claim the reward of an unlocked achievement. Returns false when it is not
/// unlocked or was claimed already.
pub fn claim(state: &mut AchievementState) -> bool {
    if state.unlocked && !state.claimed {
        state.claimed = true;
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defs() -> Vec<AchievementDef> {
        vec![
            AchievementDef {
                id: "first_score".to_owned(),
                metric: AchievementMetric::CrimesCompleted,
                target: 1,
                reward_xp: 25,
                reward_cents: MoneyCents::ZERO,
            },
            AchievementDef {
                id: "ten_scores".to_owned(),
                metric: AchievementMetric::CrimesCompleted,
                target: 10,
                reward_xp: 100,
                reward_cents: MoneyCents::from_cents(50_000),
            },
            AchievementDef {
                id: "made_man".to_owned(),
                metric: AchievementMetric::DistrictsHeld,
                target: 3,
                reward_xp: 200,
                reward_cents: MoneyCents::ZERO,
            },
        ]
    }

    #[test]
    fn no_unlock_below_the_target() {
        let mut states = BTreeMap::new();
        let mut record = CharacterRecord::default();
        let unlocks = evaluate(&record, &defs(), &mut states, Tick::from_ticks(5)).expect("eval");
        assert!(unlocks.is_empty());
        assert_eq!(states["first_score"].progress, 0);
        assert!(!states["first_score"].unlocked);

        record.crimes_completed = 9;
        let unlocks = evaluate(&record, &defs(), &mut states, Tick::from_ticks(6)).expect("eval");
        assert_eq!(unlocks.len(), 1);
        assert_eq!(unlocks[0].id, "first_score");
        assert_eq!(states["ten_scores"].progress, 9);
        assert!(!states["ten_scores"].unlocked);
    }

    #[test]
    fn unlock_happens_at_exactly_the_target() {
        let mut states = BTreeMap::new();
        let record = CharacterRecord {
            crimes_completed: 10,
            ..CharacterRecord::default()
        };
        let unlocks = evaluate(&record, &defs(), &mut states, Tick::from_ticks(7)).expect("eval");
        assert_eq!(unlocks.len(), 2);
        assert_eq!(unlocks[0].id, "first_score");
        assert_eq!(unlocks[1].id, "ten_scores");
        assert_eq!(unlocks[1].reward_xp, 100);
        assert_eq!(unlocks[1].reward_cents, MoneyCents::from_cents(50_000));
        assert_eq!(states["ten_scores"].progress, 10);
        assert_eq!(
            states["ten_scores"].unlocked_tick,
            Some(Tick::from_ticks(7))
        );
    }

    #[test]
    fn unlock_and_reward_happen_only_once() {
        let mut states = BTreeMap::new();
        let mut record = CharacterRecord {
            crimes_completed: 10,
            ..CharacterRecord::default()
        };
        assert_eq!(
            evaluate(&record, &defs(), &mut states, Tick::from_ticks(1))
                .expect("eval")
                .len(),
            2
        );
        record.crimes_completed = 50;
        let again = evaluate(&record, &defs(), &mut states, Tick::from_ticks(2)).expect("eval");
        assert!(again.is_empty());
        assert_eq!(
            states["ten_scores"].unlocked_tick,
            Some(Tick::from_ticks(1))
        );
        // Progress stays capped at the target.
        assert_eq!(states["ten_scores"].progress, 10);
    }

    #[test]
    fn claim_works_once_after_unlock() {
        let mut state = AchievementState::default();
        assert!(!claim(&mut state));
        state.unlocked = true;
        assert!(claim(&mut state));
        assert!(state.claimed);
        assert!(!claim(&mut state));
    }

    #[test]
    fn every_metric_reads_its_counter() {
        let record = CharacterRecord {
            crimes_completed: 1,
            crimes_failed: 2,
            money_earned_cents: 3,
            money_lost_cents: 4,
            wars_won: 5,
            wars_lost: 6,
            arrests: 7,
            districts_held: 8,
            elections_won: 9,
            betrayals: 10,
            businesses_owned: 11,
            properties_owned: 12,
        };
        let expected = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        for (metric, value) in ALL_METRICS.into_iter().zip(expected) {
            assert_eq!(record.value(metric), value, "{metric:?}");
        }
        // Negative money counts as zero, never wraps.
        let negative = CharacterRecord {
            money_earned_cents: -5,
            ..CharacterRecord::default()
        };
        assert_eq!(negative.value(AchievementMetric::MoneyEarnedCents), 0);
    }

    #[test]
    fn invalid_definitions_are_rejected() {
        let mut bad = defs();
        bad[1].id = bad[0].id.clone();
        assert_eq!(
            validate_defs(&bad),
            Err(AchievementError::DuplicateId("first_score".to_owned()))
        );

        let mut bad = defs();
        bad[0].id = "  ".to_owned();
        assert_eq!(validate_defs(&bad), Err(AchievementError::EmptyId));

        let mut bad = defs();
        bad[2].target = 0;
        assert_eq!(
            validate_defs(&bad),
            Err(AchievementError::ZeroTarget("made_man".to_owned()))
        );

        let mut bad = defs();
        bad[0].reward_cents = MoneyCents::from_cents(-1);
        assert_eq!(
            validate_defs(&bad),
            Err(AchievementError::NegativeReward("first_score".to_owned()))
        );
        assert_eq!(validate_defs(&defs()), Ok(()));
    }

    #[test]
    fn evaluate_rejects_bad_definitions_before_touching_state() {
        let mut bad = defs();
        bad[0].target = 0;
        let mut states = BTreeMap::new();
        let result = evaluate(
            &CharacterRecord::default(),
            &bad,
            &mut states,
            Tick::from_ticks(0),
        );
        assert!(matches!(result, Err(AchievementError::ZeroTarget(_))));
        assert!(states.is_empty());
    }
}
