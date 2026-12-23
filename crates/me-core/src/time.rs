//! Time units. UTC milliseconds inside the engine, ticks for world time.

use serde::{Deserialize, Serialize};

/// One world tick is 60 seconds of world time.
pub const TICK_MS: u64 = 60_000;
/// Offline catch-up is capped at 8 hours (480 ticks) of world time.
pub const OFFLINE_CAP_TICKS: u64 = 480;
/// Ticks in one world day (UTC 00:00 boundary).
pub const TICKS_PER_DAY: u64 = 1_440;

/// A world tick counter starting at 0 when the world is created.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Tick(u64);

/// UTC milliseconds since the Unix epoch.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct UtcMs(u64);

impl Tick {
    /// Build a tick from its counter value.
    pub const fn from_ticks(ticks: u64) -> Self {
        Self(ticks)
    }

    /// The counter value.
    pub const fn ticks(self) -> u64 {
        self.0
    }

    /// Checked addition.
    pub const fn checked_add(self, other: u64) -> Option<Self> {
        match self.0.checked_add(other) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// The tick that contains a UTC instant (floor).
    pub const fn from_utc_ms(ms: UtcMs) -> Self {
        Self(ms.0 / TICK_MS)
    }
}

impl UtcMs {
    /// Build an instant from UTC milliseconds.
    pub const fn from_ms(ms: u64) -> Self {
        Self(ms)
    }

    /// UTC milliseconds since the Unix epoch.
    pub const fn ms(self) -> u64 {
        self.0
    }

    /// Checked addition in milliseconds.
    pub const fn checked_add(self, delta_ms: u64) -> Option<Self> {
        match self.0.checked_add(delta_ms) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_contains_sixty_seconds() {
        assert_eq!(TICK_MS, 60_000);
        assert_eq!(OFFLINE_CAP_TICKS, 8 * 60);
        assert_eq!(TICKS_PER_DAY, 24 * 60);
    }

    #[test]
    fn tick_from_utc_ms_floors() {
        assert_eq!(Tick::from_utc_ms(UtcMs::from_ms(0)).ticks(), 0);
        assert_eq!(Tick::from_utc_ms(UtcMs::from_ms(59_999)).ticks(), 0);
        assert_eq!(Tick::from_utc_ms(UtcMs::from_ms(60_000)).ticks(), 1);
        assert_eq!(Tick::from_utc_ms(UtcMs::from_ms(125_000)).ticks(), 2);
    }

    #[test]
    fn checked_add_reports_overflow() {
        assert_eq!(
            Tick::from_ticks(5).checked_add(3),
            Some(Tick::from_ticks(8))
        );
        assert_eq!(Tick::from_ticks(u64::MAX).checked_add(1), None);
        assert_eq!(UtcMs::from_ms(u64::MAX).checked_add(1), None);
    }
}
