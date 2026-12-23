//! Deterministic world simulation for MAFIA EMPIRE.
//!
//! Phase 0 provides the pure time rules for catch-up and clock rollback.
//! AI organizations, politics, police and events arrive in Phase 7.
//! The seeded replay in `replay` runs a scripted 30-day world on the real rules.

pub mod replay;

pub use replay::{
    DEFAULT_REPLAY_DAYS, REPLAY_RULES_VERSION, ReplayError, RunReport, RunStats, Script,
    ScriptCommand, ScriptCommandOp, WorldState, run_default, run_script,
};

use me_core::{OFFLINE_CAP_TICKS, TICK_MS, Tick, UtcMs};

/// World ticks that completed between `last_tick` and `now_ms`, without a cap.
///
/// If `now_ms` is earlier than the start of `last_tick`, the result is 0.
pub fn ticks_elapsed(last_tick: Tick, now_ms: UtcMs) -> u64 {
    let last_tick_start_ms = last_tick.ticks().saturating_mul(TICK_MS);
    now_ms.ms().saturating_sub(last_tick_start_ms) / TICK_MS
}

/// World ticks a world may advance in one catch-up (after a pause or offline).
///
/// Bounded by `OFFLINE_CAP_TICKS` (8 hours). Moving the clock forward cannot
/// credit more than this in one catch-up.
pub fn catch_up_ticks(last_tick: Tick, now_ms: UtcMs) -> u64 {
    ticks_elapsed(last_tick, now_ms).min(OFFLINE_CAP_TICKS)
}

/// True when the system clock is behind the highest time this world has seen.
///
/// In rollback mode no offline progress is credited and cooldowns do not tick
/// down until real time passes the high-water mark.
pub fn is_clock_rollback(now_ms: UtcMs, max_seen_ms: UtcMs) -> bool {
    now_ms.ms() < max_seen_ms.ms()
}

/// The new high-water mark after seeing `now_ms`.
pub fn next_max_seen(now_ms: UtcMs, max_seen_ms: UtcMs) -> UtcMs {
    UtcMs::from_ms(now_ms.ms().max(max_seen_ms.ms()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_elapsed_counts_whole_ticks() {
        assert_eq!(ticks_elapsed(Tick::from_ticks(0), UtcMs::from_ms(0)), 0);
        assert_eq!(
            ticks_elapsed(Tick::from_ticks(0), UtcMs::from_ms(59_999)),
            0
        );
        assert_eq!(
            ticks_elapsed(Tick::from_ticks(0), UtcMs::from_ms(60_000)),
            1
        );
        assert_eq!(
            ticks_elapsed(
                Tick::from_ticks(10),
                UtcMs::from_ms(10 * TICK_MS + 3 * TICK_MS)
            ),
            3
        );
    }

    #[test]
    fn ticks_elapsed_is_zero_when_now_is_before_last_tick() {
        assert_eq!(ticks_elapsed(Tick::from_ticks(10), UtcMs::from_ms(0)), 0);
    }

    #[test]
    fn catch_up_is_capped_at_eight_hours() {
        // 10 hours offline -> 480 ticks (8 h)
        assert_eq!(
            catch_up_ticks(Tick::from_ticks(0), UtcMs::from_ms(600 * TICK_MS)),
            OFFLINE_CAP_TICKS
        );
        // 2 hours offline -> 120 ticks
        assert_eq!(
            catch_up_ticks(Tick::from_ticks(0), UtcMs::from_ms(120 * TICK_MS)),
            120
        );
        // 30 days offline -> still 480 ticks
        assert_eq!(
            catch_up_ticks(Tick::from_ticks(0), UtcMs::from_ms(43_200 * TICK_MS)),
            OFFLINE_CAP_TICKS
        );
    }

    #[test]
    fn rollback_detection() {
        let high = UtcMs::from_ms(1_800_000_000_000);
        assert!(!is_clock_rollback(high, high));
        assert!(!is_clock_rollback(UtcMs::from_ms(high.ms() + 1), high));
        assert!(is_clock_rollback(UtcMs::from_ms(high.ms() - 1), high));
    }

    #[test]
    fn high_water_mark_never_moves_back() {
        let high = UtcMs::from_ms(1_000);
        assert_eq!(next_max_seen(UtcMs::from_ms(500), high), high);
        assert_eq!(
            next_max_seen(UtcMs::from_ms(1_500), high),
            UtcMs::from_ms(1_500)
        );
    }
}
