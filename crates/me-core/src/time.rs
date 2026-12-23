//! Time units and the world clock. UTC milliseconds inside the engine, ticks
//! for world time.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// One world tick is 60 seconds of world time.
pub const TICK_MS: u64 = 60_000;
/// Offline catch-up is capped at 8 hours (480 ticks) of world time.
pub const OFFLINE_CAP_TICKS: u64 = 480;
/// Ticks in one world day (UTC 00:00 boundary).
pub const TICKS_PER_DAY: u64 = 1_440;
/// Ticks in one world week (7 days).
pub const TICKS_PER_WEEK: u64 = 7 * TICKS_PER_DAY;
/// Weeks in one season (GDD section 22: 8 weeks).
pub const WEEKS_PER_SEASON: u64 = 8;
/// Ticks in one season.
pub const TICKS_PER_SEASON: u64 = TICKS_PER_WEEK * WEEKS_PER_SEASON;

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

    /// UTC milliseconds at the start of this tick.
    pub const fn start_ms(self) -> u64 {
        self.0.saturating_mul(TICK_MS)
    }
}

/// World day number of a tick (day 0 starts at tick 0, UTC 00:00).
pub const fn day_of(tick: Tick) -> u64 {
    tick.ticks() / TICKS_PER_DAY
}

/// World week number of a tick (week 0 starts at tick 0).
pub const fn week_of(tick: Tick) -> u64 {
    tick.ticks() / TICKS_PER_WEEK
}

/// Season number of a tick (season 0 starts at tick 0).
pub const fn season_of(tick: Tick) -> u64 {
    tick.ticks() / TICKS_PER_SEASON
}

/// True when a tick starts a new world day (UTC 00:00 boundary).
pub fn is_day_boundary(tick: Tick) -> bool {
    tick.ticks().is_multiple_of(TICKS_PER_DAY)
}

/// True when a tick starts a new world week.
pub fn is_week_boundary(tick: Tick) -> bool {
    tick.ticks().is_multiple_of(TICKS_PER_WEEK)
}

/// True when a tick starts a new season.
pub fn is_season_boundary(tick: Tick) -> bool {
    tick.ticks().is_multiple_of(TICKS_PER_SEASON)
}

/// Ticks from `tick` until the next boundary (strictly after `tick`).
const fn ticks_until_boundary(tick: Tick, unit: u64) -> u64 {
    unit - (tick.ticks() % unit)
}

/// Ticks until the next world day starts.
pub const fn ticks_until_next_day(tick: Tick) -> u64 {
    ticks_until_boundary(tick, TICKS_PER_DAY)
}

/// Ticks until the next world week starts.
pub const fn ticks_until_next_week(tick: Tick) -> u64 {
    ticks_until_boundary(tick, TICKS_PER_WEEK)
}

/// Ticks until the next season starts.
pub const fn ticks_until_next_season(tick: Tick) -> u64 {
    ticks_until_boundary(tick, TICKS_PER_SEASON)
}

/// Start and end (exclusive) ticks of the season that contains `tick`.
pub const fn season_bounds(tick: Tick) -> (Tick, Tick) {
    let start = Tick::from_ticks(season_of(tick) * TICKS_PER_SEASON);
    let end = Tick::from_ticks((season_of(tick) + 1) * TICKS_PER_SEASON);
    (start, end)
}

/// Start and end (exclusive) ticks of the week that contains `tick`.
pub const fn week_bounds(tick: Tick) -> (Tick, Tick) {
    let start = Tick::from_ticks(week_of(tick) * TICKS_PER_WEEK);
    let end = Tick::from_ticks((week_of(tick) + 1) * TICKS_PER_WEEK);
    (start, end)
}

impl Tick {
    /// Tick at the start of a world day, if it fits.
    pub const fn from_day(day: u64) -> Option<Self> {
        match day.checked_mul(TICKS_PER_DAY) {
            Some(ticks) => Some(Self(ticks)),
            None => None,
        }
    }

    /// Tick at the start of a world week, if it fits.
    pub const fn from_week(week: u64) -> Option<Self> {
        match week.checked_mul(TICKS_PER_WEEK) {
            Some(ticks) => Some(Self(ticks)),
            None => None,
        }
    }

    /// Tick at the start of a season, if it fits.
    pub const fn from_season(season: u64) -> Option<Self> {
        match season.checked_mul(TICKS_PER_SEASON) {
            Some(ticks) => Some(Self(ticks)),
            None => None,
        }
    }
}

impl fmt::Display for Tick {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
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

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TimeError {
    #[error("world tick arithmetic overflow")]
    TickOverflow,
    #[error("world clock millisecond arithmetic overflow")]
    ClockOverflow,
}

/// What one clock update did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatchUp {
    /// Ticks the simulation may process for this update (never more than 480).
    pub credited_ticks: u64,
    /// Ticks that passed on the wall clock but were dropped by the offline cap.
    pub skipped_ticks: u64,
    /// True when the target time was behind the high-water mark. Nothing was credited.
    pub rollback: bool,
}

/// Deterministic world clock with offline cap and rollback protection.
///
/// Rules (docs/ARCHITECTURE.md section 5):
/// - Each world tick is 60 seconds.
/// - One update credits at most `OFFLINE_CAP_TICKS` (8 hours).
/// - Extra elapsed time is dropped and reported, never simulated later.
/// - A target time behind the high-water mark is a clock rollback: no ticks are
///   credited, no cooldowns advance and the clock does not move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldClock {
    tick: Tick,
    now_ms: UtcMs,
    max_seen_ms: UtcMs,
}

impl WorldClock {
    /// Build a clock from persisted world values.
    pub const fn new(tick: Tick, now_ms: UtcMs, max_seen_ms: UtcMs) -> Self {
        Self {
            tick,
            now_ms,
            max_seen_ms,
        }
    }

    /// Current world tick.
    pub const fn tick(&self) -> Tick {
        self.tick
    }

    /// Current world time.
    pub const fn now_ms(&self) -> UtcMs {
        self.now_ms
    }

    /// Highest wall-clock time this world has seen.
    pub const fn max_seen_ms(&self) -> UtcMs {
        self.max_seen_ms
    }

    /// True when `target_ms` is behind the high-water mark.
    pub const fn is_rollback(&self, target_ms: UtcMs) -> bool {
        target_ms.ms() < self.max_seen_ms.ms()
    }

    /// Advance the clock toward `target_ms` (for example the system time at
    /// launch or at the next live tick).
    ///
    /// * Normal: credits `elapsed = (target - now) / 60 s` ticks, capped at 480.
    ///   The clock moves to the start of the last credited tick plus any sub-tick
    ///   remainder, and the high-water mark rises to `target`.
    /// * Capped: credits 480 ticks, drops the rest, and moves `now_ms` to
    ///   `target_ms` so the dropped time can never be credited later.
    /// * Rollback: credits 0 ticks and changes nothing.
    pub fn catch_up(&mut self, target_ms: UtcMs) -> Result<CatchUp, TimeError> {
        if self.is_rollback(target_ms) {
            return Ok(CatchUp {
                credited_ticks: 0,
                skipped_ticks: 0,
                rollback: true,
            });
        }

        let elapsed_ticks = target_ms.ms().saturating_sub(self.now_ms.ms()) / TICK_MS;
        let credited_ticks = elapsed_ticks.min(OFFLINE_CAP_TICKS);
        let skipped_ticks = elapsed_ticks - credited_ticks;
        let capped = skipped_ticks > 0;

        let new_tick = Tick::from_ticks(
            self.tick
                .checked_add(credited_ticks)
                .ok_or(TimeError::TickOverflow)?
                .ticks(),
        );

        let new_now = if capped {
            target_ms
        } else {
            let advance = credited_ticks
                .checked_mul(TICK_MS)
                .ok_or(TimeError::ClockOverflow)?;
            self.now_ms
                .checked_add(advance)
                .ok_or(TimeError::ClockOverflow)?
        };

        self.tick = new_tick;
        self.now_ms = new_now;
        self.max_seen_ms = UtcMs::from_ms(self.max_seen_ms.ms().max(target_ms.ms()));

        Ok(CatchUp {
            credited_ticks,
            skipped_ticks,
            rollback: false,
        })
    }

    /// Advance the live world by an exact number of ticks (one per live tick,
    /// or a simulation step). The high-water mark rises with the clock.
    pub fn step(&mut self, ticks: u64) -> Result<(), TimeError> {
        let new_tick = self
            .tick
            .checked_add(ticks)
            .ok_or(TimeError::TickOverflow)?;
        let advance = ticks.checked_mul(TICK_MS).ok_or(TimeError::ClockOverflow)?;
        let new_now = self
            .now_ms
            .checked_add(advance)
            .ok_or(TimeError::ClockOverflow)?;
        self.tick = new_tick;
        self.now_ms = new_now;
        self.max_seen_ms = UtcMs::from_ms(self.max_seen_ms.ms().max(new_now.ms()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock_at(now_ms: u64, tick: u64) -> WorldClock {
        WorldClock::new(
            Tick::from_ticks(tick),
            UtcMs::from_ms(now_ms),
            UtcMs::from_ms(now_ms),
        )
    }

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
        assert_eq!(Tick::from_ticks(3).start_ms(), 180_000);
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

    #[test]
    fn two_hours_offline_credits_120_ticks() {
        let start = 1_800_000_000_000;
        let mut clock = clock_at(start, 100);
        let result = clock
            .catch_up(UtcMs::from_ms(start + 120 * TICK_MS))
            .expect("catch up");
        assert_eq!(
            result,
            CatchUp {
                credited_ticks: 120,
                skipped_ticks: 0,
                rollback: false
            }
        );
        assert_eq!(clock.tick(), Tick::from_ticks(220));
        assert_eq!(clock.now_ms(), UtcMs::from_ms(start + 120 * TICK_MS));
    }

    #[test]
    fn ten_hours_offline_credits_eight_hours_and_drops_two() {
        let start = 1_800_000_000_000;
        let mut clock = clock_at(start, 0);
        let target = UtcMs::from_ms(start + 600 * TICK_MS);
        let result = clock.catch_up(target).expect("catch up");
        assert_eq!(result.credited_ticks, OFFLINE_CAP_TICKS);
        assert_eq!(result.skipped_ticks, 120);
        assert!(!result.rollback);
        assert_eq!(clock.tick(), Tick::from_ticks(480));
        // Now sits at wall time so the dropped time cannot be credited later.
        assert_eq!(clock.now_ms(), target);
        assert_eq!(clock.max_seen_ms(), target);
    }

    #[test]
    fn thirty_days_offline_never_credits_more_than_the_cap() {
        let start = 1_800_000_000_000;
        let mut clock = clock_at(start, 7);
        let target = UtcMs::from_ms(start + 43_200 * TICK_MS);
        let first = clock.catch_up(target).expect("catch up");
        assert_eq!(first.credited_ticks, OFFLINE_CAP_TICKS);
        assert_eq!(first.skipped_ticks, 43_200 - OFFLINE_CAP_TICKS);
        assert_eq!(clock.tick(), Tick::from_ticks(487));

        // A second call one minute later credits exactly one tick, not eight hours.
        let later = UtcMs::from_ms(target.ms() + TICK_MS);
        let second = clock.catch_up(later).expect("catch up");
        assert_eq!(second.credited_ticks, 1);
        assert_eq!(second.skipped_ticks, 0);
        assert_eq!(clock.tick(), Tick::from_ticks(488));
    }

    #[test]
    fn partial_tick_remainder_is_kept() {
        let start = 1_800_000_000_000;
        let mut clock = clock_at(start, 0);
        let first = clock
            .catch_up(UtcMs::from_ms(start + 90_000))
            .expect("catch up");
        assert_eq!(first.credited_ticks, 1);
        assert_eq!(clock.now_ms(), UtcMs::from_ms(start + TICK_MS));

        let second = clock
            .catch_up(UtcMs::from_ms(start + 150_000))
            .expect("catch up");
        assert_eq!(second.credited_ticks, 1);
        assert_eq!(clock.tick(), Tick::from_ticks(2));
    }

    #[test]
    fn rollback_credits_nothing_and_freezes_the_clock() {
        let start = 1_800_000_000_000;
        let mut clock = clock_at(start, 10);
        // First move forward one hour.
        clock
            .catch_up(UtcMs::from_ms(start + 60 * TICK_MS))
            .expect("catch up");
        let tick_before = clock.tick();
        let now_before = clock.now_ms();
        let high_before = clock.max_seen_ms();

        // Clock is set back by two days.
        let result = clock
            .catch_up(UtcMs::from_ms(start - 2 * TICKS_PER_DAY * TICK_MS))
            .expect("catch up");
        assert_eq!(
            result,
            CatchUp {
                credited_ticks: 0,
                skipped_ticks: 0,
                rollback: true
            }
        );
        assert_eq!(clock.tick(), tick_before);
        assert_eq!(clock.now_ms(), now_before);
        assert_eq!(clock.max_seen_ms(), high_before);

        // Once real time passes the high-water mark, normal progress resumes.
        let after = clock
            .catch_up(UtcMs::from_ms(high_before.ms() + 2 * TICK_MS))
            .expect("catch up");
        assert_eq!(after.credited_ticks, 2);
        assert!(!after.rollback);
    }

    #[test]
    fn step_advances_live_time_and_high_water_mark() {
        let start = 1_800_000_000_000;
        let mut clock = clock_at(start, 0);
        clock.step(3).expect("step");
        assert_eq!(clock.tick(), Tick::from_ticks(3));
        assert_eq!(clock.now_ms(), UtcMs::from_ms(start + 3 * TICK_MS));
        assert_eq!(clock.max_seen_ms(), clock.now_ms());
    }

    #[test]
    fn step_and_catch_up_report_overflow() {
        let mut clock = WorldClock::new(
            Tick::from_ticks(u64::MAX),
            UtcMs::from_ms(0),
            UtcMs::from_ms(0),
        );
        assert_eq!(clock.step(1), Err(TimeError::TickOverflow));
        let mut clock = WorldClock::new(Tick::from_ticks(0), UtcMs::from_ms(0), UtcMs::from_ms(0));
        assert_eq!(clock.step(1), Ok(()));
        // Same instant again: no new tick, no rollback.
        assert_eq!(
            clock.catch_up(UtcMs::from_ms(TICK_MS)),
            Ok(CatchUp {
                credited_ticks: 0,
                skipped_ticks: 0,
                rollback: false
            })
        );
        // Behind the high-water mark: rollback.
        assert_eq!(
            clock.catch_up(UtcMs::from_ms(0)),
            Ok(CatchUp {
                credited_ticks: 0,
                skipped_ticks: 0,
                rollback: true
            })
        );
    }

    #[test]
    fn day_week_and_season_boundaries() {
        assert_eq!(TICKS_PER_WEEK, 10_080);
        assert_eq!(WEEKS_PER_SEASON, 8);
        assert_eq!(TICKS_PER_SEASON, 80_640);

        assert_eq!(day_of(Tick::from_ticks(0)), 0);
        assert_eq!(day_of(Tick::from_ticks(1_439)), 0);
        assert_eq!(day_of(Tick::from_ticks(1_440)), 1);
        assert!(is_day_boundary(Tick::from_ticks(0)));
        assert!(is_day_boundary(Tick::from_ticks(1_440)));
        assert!(!is_day_boundary(Tick::from_ticks(1_441)));

        assert_eq!(week_of(Tick::from_ticks(10_079)), 0);
        assert_eq!(week_of(Tick::from_ticks(10_080)), 1);
        assert!(is_week_boundary(Tick::from_ticks(10_080)));
        assert!(!is_week_boundary(Tick::from_ticks(1_440)));

        assert_eq!(season_of(Tick::from_ticks(80_639)), 0);
        assert_eq!(season_of(Tick::from_ticks(80_640)), 1);
        assert!(is_season_boundary(Tick::from_ticks(80_640)));
        assert!(!is_season_boundary(Tick::from_ticks(10_080)));

        assert_eq!(ticks_until_next_day(Tick::from_ticks(0)), TICKS_PER_DAY);
        assert_eq!(ticks_until_next_day(Tick::from_ticks(1_439)), 1);
        assert_eq!(ticks_until_next_day(Tick::from_ticks(1_440)), TICKS_PER_DAY);
        assert_eq!(ticks_until_next_week(Tick::from_ticks(10_079)), 1);
        assert_eq!(ticks_until_next_season(Tick::from_ticks(80_639)), 1);

        let (start, end) = week_bounds(Tick::from_ticks(10_080 + 5));
        assert_eq!(start, Tick::from_ticks(10_080));
        assert_eq!(end, Tick::from_ticks(20_160));
        let (start, end) = season_bounds(Tick::from_ticks(80_640 + 100));
        assert_eq!(start, Tick::from_ticks(80_640));
        assert_eq!(end, Tick::from_ticks(161_280));

        assert_eq!(Tick::from_day(2), Some(Tick::from_ticks(2_880)));
        assert_eq!(Tick::from_week(2), Some(Tick::from_ticks(20_160)));
        assert_eq!(Tick::from_season(1), Some(Tick::from_ticks(80_640)));
        assert_eq!(Tick::from_day(u64::MAX), None);
        assert_eq!(Tick::from_season(u64::MAX), None);
    }

    #[test]
    fn catch_up_overflow_is_reported_when_tick_would_overflow() {
        let mut clock = WorldClock::new(
            Tick::from_ticks(u64::MAX - 1),
            UtcMs::from_ms(0),
            UtcMs::from_ms(0),
        );
        assert_eq!(
            clock.catch_up(UtcMs::from_ms(10 * TICK_MS)),
            Err(TimeError::TickOverflow)
        );
    }
}
