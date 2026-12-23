//! Cooldowns and timed operations, measured in world ticks.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::time::Tick;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CooldownError {
    #[error("tick arithmetic overflow")]
    Overflow,
}

/// The tick at which a timed operation that starts at `now` ends.
pub fn schedule_end(now: Tick, duration_ticks: u64) -> Result<Tick, CooldownError> {
    now.checked_add(duration_ticks)
        .ok_or(CooldownError::Overflow)
}

/// The tick at which something obtained at `now` expires after `ttl_ticks`.
pub fn expires_at(now: Tick, ttl_ticks: u64) -> Result<Tick, CooldownError> {
    now.checked_add(ttl_ticks).ok_or(CooldownError::Overflow)
}

/// True when `now` is at or after `ready_at`.
pub const fn is_ready(ready_at: Tick, now: Tick) -> bool {
    now.ticks() >= ready_at.ticks()
}

/// True when `now` is strictly after `expires_tick` (the expiry tick is still valid).
pub const fn is_expired(expires_tick: Tick, now: Tick) -> bool {
    now.ticks() > expires_tick.ticks()
}

/// Ticks left until `ready_at` (0 when already ready).
pub const fn remaining_ticks(ready_at: Tick, now: Tick) -> u64 {
    ready_at.ticks().saturating_sub(now.ticks())
}

/// A repeat-use cooldown for one action (for example one crime per character).
///
/// The action is available again at `ready_at` (inclusive).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Cooldown {
    ready_at: Tick,
}

impl Cooldown {
    /// Start a cooldown at `now` for `duration_ticks`. A zero duration means
    /// the action is ready again at once.
    pub fn start(now: Tick, duration_ticks: u64) -> Result<Self, CooldownError> {
        Ok(Self {
            ready_at: schedule_end(now, duration_ticks)?,
        })
    }

    /// Wrap a persisted ready tick.
    pub const fn from_ready_at(ready_at: Tick) -> Self {
        Self { ready_at }
    }

    /// The tick at which the action is available again.
    pub const fn ready_at(self) -> Tick {
        self.ready_at
    }

    /// True when the action may be used at `now`.
    pub const fn is_ready(self, now: Tick) -> bool {
        is_ready(self.ready_at, now)
    }

    /// Ticks left before the action is ready (0 when ready).
    pub const fn remaining_ticks(self, now: Tick) -> u64 {
        remaining_ticks(self.ready_at, now)
    }

    /// Restart the cooldown from `now`, even if the old one ends later.
    pub fn refresh(&mut self, now: Tick, duration_ticks: u64) -> Result<(), CooldownError> {
        self.ready_at = schedule_end(now, duration_ticks)?;
        Ok(())
    }

    /// Extend the cooldown so it ends at least at `now + duration_ticks`.
    /// An existing later end is kept.
    pub fn extend(&mut self, now: Tick, duration_ticks: u64) -> Result<(), CooldownError> {
        let candidate = schedule_end(now, duration_ticks)?;
        if candidate.ticks() > self.ready_at.ticks() {
            self.ready_at = candidate;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cooldown_is_ready_at_the_exact_tick() {
        let cooldown = Cooldown::start(Tick::from_ticks(100), 60).expect("cooldown");
        assert_eq!(cooldown.ready_at(), Tick::from_ticks(160));
        assert!(!cooldown.is_ready(Tick::from_ticks(159)));
        assert!(cooldown.is_ready(Tick::from_ticks(160)));
        assert!(cooldown.is_ready(Tick::from_ticks(10_000)));
        assert_eq!(cooldown.remaining_ticks(Tick::from_ticks(159)), 1);
        assert_eq!(cooldown.remaining_ticks(Tick::from_ticks(100)), 60);
        assert_eq!(cooldown.remaining_ticks(Tick::from_ticks(200)), 0);
    }

    #[test]
    fn zero_duration_is_ready_at_once() {
        let cooldown = Cooldown::start(Tick::from_ticks(7), 0).expect("cooldown");
        assert!(cooldown.is_ready(Tick::from_ticks(7)));
    }

    #[test]
    fn refresh_restarts_and_extend_keeps_the_later_end() {
        let mut cooldown = Cooldown::start(Tick::from_ticks(0), 100).expect("cooldown");
        cooldown.refresh(Tick::from_ticks(90), 20).expect("refresh");
        assert_eq!(cooldown.ready_at(), Tick::from_ticks(110));

        // extend to 50: 140 > 110, so the end moves.
        cooldown.extend(Tick::from_ticks(90), 50).expect("extend");
        assert_eq!(cooldown.ready_at(), Tick::from_ticks(140));
        // extend to 10: 100 < 140, so the end stays.
        cooldown.extend(Tick::from_ticks(90), 10).expect("extend");
        assert_eq!(cooldown.ready_at(), Tick::from_ticks(140));
    }

    #[test]
    fn timed_operations_and_expiry() {
        let end = schedule_end(Tick::from_ticks(10), 5).expect("end");
        assert_eq!(end, Tick::from_ticks(15));
        let expires = expires_at(Tick::from_ticks(10), 5).expect("expires");
        assert!(!is_expired(expires, Tick::from_ticks(15)));
        assert!(is_expired(expires, Tick::from_ticks(16)));
        assert!(is_ready(end, Tick::from_ticks(15)));
        assert!(!is_ready(end, Tick::from_ticks(14)));
    }

    #[test]
    fn overflow_is_an_error() {
        assert_eq!(
            schedule_end(Tick::from_ticks(u64::MAX), 1),
            Err(CooldownError::Overflow)
        );
        assert_eq!(
            expires_at(Tick::from_ticks(u64::MAX), 1),
            Err(CooldownError::Overflow)
        );
        assert_eq!(
            Cooldown::start(Tick::from_ticks(u64::MAX), 1),
            Err(CooldownError::Overflow)
        );
        let mut cooldown = Cooldown::start(Tick::from_ticks(0), 1).expect("cooldown");
        assert_eq!(
            cooldown.refresh(Tick::from_ticks(u64::MAX), 1),
            Err(CooldownError::Overflow)
        );
        assert_eq!(
            cooldown.extend(Tick::from_ticks(u64::MAX), 1),
            Err(CooldownError::Overflow)
        );
        // The failed calls did not change the cooldown.
        assert_eq!(cooldown.ready_at(), Tick::from_ticks(1));
    }
}
