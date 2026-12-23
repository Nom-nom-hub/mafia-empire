//! Pure rival-organization rules: temperament, claim cadence, claim scoring
//! weights and the short stance toward the player. Content owns the roster;
//! the world app applies these rules at day boundaries.

use serde::{Deserialize, Serialize};

use crate::time::TICKS_PER_DAY;

/// Days a pressed rival stays hostile and claims with priority.
pub const RIVAL_PRESS_DAYS: u64 = 3;
/// Recent player claims inside this many days set the rival's stance.
pub const RIVAL_STANCE_WINDOW_DAYS: u64 = 5;
/// Ticks inside the stance window.
pub const RIVAL_STANCE_WINDOW_TICKS: u64 = RIVAL_STANCE_WINDOW_DAYS * TICKS_PER_DAY;

/// Claim scoring weights. Preferred type and bordering land dominate.
pub const CLAIM_SCORE_PREFERRED_TYPE: i32 = 100;
pub const CLAIM_SCORE_BORDERS_OWN: i32 = 60;
pub const CLAIM_SCORE_PER_EXTRA_BORDER: i32 = 10;
pub const CLAIM_SCORE_MAX_EXTRA_BORDERS: i32 = 3;
pub const CLAIM_SCORE_PLAYER_TARGET: i32 = 30;
pub const CLAIM_SCORE_PRESSED_PLAYER_TARGET: i32 = 60;

/// Rival temperament. Authored in `me-content`, saved as a short id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RivalTemperament {
    Aggressive,
    Cautious,
    Commercial,
    Territorial,
}

impl RivalTemperament {
    /// Every temperament, in a fixed order.
    pub const ALL: [RivalTemperament; 4] = [
        Self::Aggressive,
        Self::Cautious,
        Self::Commercial,
        Self::Territorial,
    ];

    /// Stable id stored in content and saves.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Aggressive => "aggressive",
            Self::Cautious => "cautious",
            Self::Commercial => "commercial",
            Self::Territorial => "territorial",
        }
    }

    /// Label shown on screen.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Aggressive => "Aggressive",
            Self::Cautious => "Cautious",
            Self::Commercial => "Commercial",
            Self::Territorial => "Territorial",
        }
    }

    /// Parse a saved id.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|item| item.id() == id)
    }

    /// Defensive rating for this temperament when its holdings are attacked.
    pub const fn defense_bonus(self) -> i32 {
        match self {
            Self::Aggressive => 30,
            Self::Cautious => 35,
            Self::Commercial => 20,
            Self::Territorial => 40,
        }
    }

    /// Raid aggression score for this temperament.
    pub const fn aggression(self) -> i32 {
        match self {
            Self::Aggressive => 85,
            Self::Cautious => 30,
            Self::Commercial => 55,
            Self::Territorial => 35,
        }
    }

    /// Normal days between claims for this temperament. Pressing overrides it.
    pub const fn claim_cadence_days(self) -> u64 {
        match self {
            Self::Aggressive | Self::Territorial => 1,
            Self::Cautious | Self::Commercial => 2,
        }
    }

    /// Temperament part of a district claim score.
    pub const fn score_bonus(
        self,
        preferred_district: bool,
        borders_own: bool,
        player_target: bool,
    ) -> i32 {
        match self {
            Self::Aggressive => {
                let base = 15;
                if player_target { base + 10 } else { base }
            }
            Self::Cautious => {
                if player_target {
                    -10
                } else if borders_own {
                    10
                } else {
                    0
                }
            }
            Self::Commercial => {
                if preferred_district {
                    15
                } else {
                    0
                }
            }
            Self::Territorial => {
                if borders_own {
                    20
                } else {
                    0
                }
            }
        }
    }
}

/// Short stance toward the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RivalStance {
    Neutral,
    Wary,
    Hostile,
    Broken,
}

impl RivalStance {
    /// Stable id stored in saves.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Wary => "wary",
            Self::Hostile => "hostile",
            Self::Broken => "broken",
        }
    }

    /// Label shown on screen.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Neutral => "Neutral",
            Self::Wary => "Wary",
            Self::Hostile => "Hostile",
            Self::Broken => "Broken",
        }
    }
}

/// Stance from recent player claims and an active press.
pub const fn stance_for(recent_player_claims: u32, pressed: bool) -> RivalStance {
    if pressed || recent_player_claims >= 2 {
        RivalStance::Hostile
    } else if recent_player_claims == 1 {
        RivalStance::Wary
    } else {
        RivalStance::Neutral
    }
}

/// Stance with war and broken-holding state applied.
pub const fn stance_with_war(
    recent_player_claims: u32,
    pressed: bool,
    at_war: bool,
    broken: bool,
) -> RivalStance {
    if broken {
        RivalStance::Broken
    } else if at_war || pressed || recent_player_claims >= 2 {
        RivalStance::Hostile
    } else if recent_player_claims == 1 {
        RivalStance::Wary
    } else {
        RivalStance::Neutral
    }
}

/// Count claim ticks that fall inside the stance window ending at `tick`.
pub fn recent_claim_count(claim_ticks: &[u64], tick: u64) -> u32 {
    let start = tick.saturating_sub(RIVAL_STANCE_WINDOW_TICKS);
    let count = claim_ticks
        .iter()
        .filter(|at| **at <= tick && **at >= start)
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Days between claims: a pressed rival claims every day.
pub const fn claim_cadence_days(temperament: RivalTemperament, pressed: bool) -> u64 {
    if pressed {
        1
    } else {
        temperament.claim_cadence_days()
    }
}

/// Result of a hostile rival raid on a player district.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RaidOutcome {
    Repelled,
    Held,
    Lost,
}

impl RaidOutcome {
    /// Stable id stored in raid history and views.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Repelled => "repelled",
            Self::Held => "held",
            Self::Lost => "lost",
        }
    }

    /// Plain label shown on screen.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Repelled => "Repelled",
            Self::Held => "Held with damage",
            Self::Lost => "District lost",
        }
    }
}

/// Classify one raid from its attack and defence scores. Repelled is a clear
/// defensive win, held is a close defensive win, and lost is an attack win.
pub const fn raid_outcome(
    attack_score: i32,
    defense_score: i32,
    repelled_margin: i32,
    held_margin: i32,
) -> RaidOutcome {
    if defense_score >= attack_score.saturating_add(repelled_margin) {
        RaidOutcome::Repelled
    } else if defense_score.saturating_add(held_margin) >= attack_score {
        RaidOutcome::Held
    } else {
        RaidOutcome::Lost
    }
}

/// Result of a player attack on a rival-held district.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarOutcome {
    Repelled,
    Softened,
    Taken,
}

impl WarOutcome {
    /// Stable id stored in war records and views.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Repelled => "repelled",
            Self::Softened => "softened",
            Self::Taken => "taken",
        }
    }

    /// Plain label shown on screen.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Repelled => "Repelled",
            Self::Softened => "Softened",
            Self::Taken => "Taken",
        }
    }
}

/// Classify one player attack from its attack and defence scores. Repelled is
/// a clear defensive win for the rival, softened is a close rival hold, and
/// taken is a clear attacker win.
pub const fn war_outcome(
    attack_score: i32,
    defense_score: i32,
    repelled_margin: i32,
    softened_margin: i32,
) -> WarOutcome {
    if defense_score >= attack_score.saturating_add(repelled_margin) {
        WarOutcome::Repelled
    } else if defense_score.saturating_add(softened_margin) >= attack_score {
        WarOutcome::Softened
    } else {
        WarOutcome::Taken
    }
}

/// Whole days left until `until_tick`, rounded up, or 0 when not active.
pub const fn days_until(until_tick: u64, tick: u64) -> u32 {
    if until_tick <= tick {
        return 0;
    }
    let remaining = until_tick - tick;
    let days = remaining.div_ceil(TICKS_PER_DAY);
    if days > u32::MAX as u64 {
        u32::MAX
    } else {
        days as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stance_changes_with_recent_claims_and_press() {
        assert_eq!(stance_for(0, false), RivalStance::Neutral);
        assert_eq!(stance_for(1, false), RivalStance::Wary);
        assert_eq!(stance_for(2, false), RivalStance::Hostile);
        assert_eq!(stance_for(0, true), RivalStance::Hostile);
    }

    #[test]
    fn stance_window_ignores_old_claims() {
        let tick = 10 * TICKS_PER_DAY;
        let old = tick - RIVAL_STANCE_WINDOW_TICKS - 1;
        let recent = tick - TICKS_PER_DAY;
        assert_eq!(recent_claim_count(&[old, recent], tick), 1);
        assert_eq!(recent_claim_count(&[old], tick), 0);
    }

    #[test]
    fn pressed_rivals_claim_every_day() {
        for temperament in RivalTemperament::ALL {
            assert_eq!(claim_cadence_days(temperament, true), 1);
        }
        assert_eq!(claim_cadence_days(RivalTemperament::Cautious, false), 2);
        assert_eq!(claim_cadence_days(RivalTemperament::Aggressive, false), 1);
    }

    #[test]
    fn raid_outcome_uses_both_margins() {
        assert_eq!(raid_outcome(100, 112, 12, 12), RaidOutcome::Repelled);
        assert_eq!(raid_outcome(100, 111, 12, 12), RaidOutcome::Held);
        assert_eq!(raid_outcome(100, 88, 12, 12), RaidOutcome::Held);
        assert_eq!(raid_outcome(100, 87, 12, 12), RaidOutcome::Lost);
        assert_eq!(raid_outcome(80, 95, 12, 12), RaidOutcome::Repelled);
        assert_eq!(raid_outcome(120, 20, 12, 12), RaidOutcome::Lost);
    }

    #[test]
    fn temperament_aggression_matches_temperament() {
        assert!(
            RivalTemperament::Aggressive.aggression() > RivalTemperament::Commercial.aggression()
        );
        assert!(
            RivalTemperament::Commercial.aggression() > RivalTemperament::Territorial.aggression()
        );
        assert!(
            RivalTemperament::Territorial.aggression() > RivalTemperament::Cautious.aggression()
        );
    }

    #[test]
    fn war_outcome_uses_both_margins() {
        assert_eq!(war_outcome(100, 112, 12, 12), WarOutcome::Repelled);
        assert_eq!(war_outcome(100, 111, 12, 12), WarOutcome::Softened);
        assert_eq!(war_outcome(100, 88, 12, 12), WarOutcome::Softened);
        assert_eq!(war_outcome(100, 87, 12, 12), WarOutcome::Taken);
    }

    #[test]
    fn war_stance_breaks_zero_district_rivals() {
        assert_eq!(stance_with_war(0, false, false, true), RivalStance::Broken);
        assert_eq!(stance_with_war(0, false, true, false), RivalStance::Hostile);
        assert_eq!(stance_with_war(1, false, false, false), RivalStance::Wary);
        assert_eq!(
            stance_with_war(0, false, false, false),
            RivalStance::Neutral
        );
    }

    #[test]
    fn days_until_rounds_up() {
        assert_eq!(days_until(0, 0), 0);
        assert_eq!(days_until(1, 1), 0);
        assert_eq!(days_until(1, 0), 1);
        assert_eq!(days_until(TICKS_PER_DAY + 1, 0), 2);
    }
}
