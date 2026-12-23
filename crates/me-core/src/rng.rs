//! Seeded, reproducible random streams.
//!
//! The stream seed is BLAKE3 over `(world_seed, tick, domain, entity_id)`, so
//! the same draw does not depend on the order in which other code asks for
//! random numbers. See ADR-004 in docs/ARCHITECTURE.md.

use rand_chacha::ChaCha8Rng;
use rand_core::{RngCore, SeedableRng};

use crate::money::BasisPoints;
use crate::time::Tick;

/// Domain separators. Never reorder existing values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum RngDomain {
    /// Crime success rolls.
    Crime = 1,
    /// Crime reward amounts.
    CrimeReward = 2,
    /// Battle swings and battle losses.
    Battle = 3,
    /// World event selection.
    Event = 4,
    /// Market price drift.
    Market = 5,
    /// Loot and discovery rolls.
    Loot = 6,
    /// Rival daily claim decisions.
    Rival = 7,
    /// Police investigations and raid outcomes.
    Police = 8,
}

impl RngDomain {
    /// Stable numeric id used in the seed.
    pub const fn id(self) -> u32 {
        self as u32
    }
}

/// A deterministic ChaCha8 random stream.
#[derive(Debug, Clone)]
pub struct RngStream {
    rng: ChaCha8Rng,
}

impl RngStream {
    /// Build the stream for one entity in one domain at one tick.
    pub fn keyed(world_seed: u64, tick: Tick, domain: RngDomain, entity_id: &str) -> Self {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"mafia-empire-rng-v1");
        hasher.update(&world_seed.to_le_bytes());
        hasher.update(&tick.ticks().to_le_bytes());
        hasher.update(&domain.id().to_le_bytes());
        hasher.update(entity_id.as_bytes());
        let seed: [u8; 32] = *hasher.finalize().as_bytes();
        Self {
            rng: ChaCha8Rng::from_seed(seed),
        }
    }

    /// Raw 32-bit draw.
    pub fn next_u32(&mut self) -> u32 {
        self.rng.next_u32()
    }

    /// Uniform integer in `[0, bound)`. Returns 0 when `bound` is 0.
    ///
    /// Uses the multiply-shift method: `((u32 * bound) >> 32)`.
    pub fn below(&mut self, bound: u32) -> u32 {
        if bound == 0 {
            return 0;
        }
        let product = u64::from(self.next_u32()) * u64::from(bound);
        (product >> 32) as u32
    }

    /// Uniform integer in `[min, max]`. Both ends are inclusive.
    pub fn range_inclusive(&mut self, min: i32, max: i32) -> i32 {
        if max <= min {
            return min;
        }
        let span = (i64::from(max) - i64::from(min) + 1) as u64;
        let draw = (u64::from(self.next_u32()) * span) >> 32;
        (i64::from(min) + draw as i64) as i32
    }

    /// True with probability `chance_bps / 10_000`.
    pub fn chance(&mut self, chance_bps: BasisPoints) -> bool {
        let threshold = chance_bps.bps().clamp(0, 10_000) as u32;
        self.below(10_000) < threshold
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_key_gives_same_sequence() {
        let mut a = RngStream::keyed(42, Tick::from_ticks(10), RngDomain::Crime, "char-1");
        let mut b = RngStream::keyed(42, Tick::from_ticks(10), RngDomain::Crime, "char-1");
        let draw_a: Vec<u32> = (0..8).map(|_| a.next_u32()).collect();
        let draw_b: Vec<u32> = (0..8).map(|_| b.next_u32()).collect();
        assert_eq!(draw_a, draw_b);
    }

    #[test]
    fn different_key_parts_change_the_stream() {
        let base =
            RngStream::keyed(42, Tick::from_ticks(10), RngDomain::Crime, "char-1").next_u32();
        assert_ne!(
            base,
            RngStream::keyed(43, Tick::from_ticks(10), RngDomain::Crime, "char-1").next_u32()
        );
        assert_ne!(
            base,
            RngStream::keyed(42, Tick::from_ticks(11), RngDomain::Crime, "char-1").next_u32()
        );
        assert_ne!(
            base,
            RngStream::keyed(42, Tick::from_ticks(10), RngDomain::Battle, "char-1").next_u32()
        );
        assert_ne!(
            base,
            RngStream::keyed(42, Tick::from_ticks(10), RngDomain::Crime, "char-2").next_u32()
        );
    }

    #[test]
    fn below_stays_in_range() {
        let mut stream = RngStream::keyed(1, Tick::from_ticks(0), RngDomain::Loot, "x");
        assert_eq!(stream.below(0), 0);
        for _ in 0..1_000 {
            assert!(stream.below(7) < 7);
            assert!(stream.below(10_000) < 10_000);
        }
    }

    #[test]
    fn range_inclusive_covers_both_ends() {
        let mut stream = RngStream::keyed(5, Tick::from_ticks(0), RngDomain::Battle, "b");
        let mut seen_min = false;
        let mut seen_max = false;
        for _ in 0..500 {
            let value = stream.range_inclusive(-3, 3);
            assert!((-3..=3).contains(&value));
            seen_min |= value == -3;
            seen_max |= value == 3;
        }
        assert!(seen_min && seen_max);
        assert_eq!(stream.range_inclusive(4, 4), 4);
        assert_eq!(stream.range_inclusive(9, 2), 9);
    }

    #[test]
    fn chance_matches_basis_points_roughly() {
        let mut stream = RngStream::keyed(7, Tick::from_ticks(0), RngDomain::Crime, "chance");
        let hits = (0..10_000)
            .filter(|_| stream.chance(BasisPoints::from_bps(2_500)))
            .count();
        assert!((2_350..=2_650).contains(&hits), "hits = {hits}");

        let mut stream = RngStream::keyed(7, Tick::from_ticks(0), RngDomain::Crime, "edge");
        for _ in 0..200 {
            assert!(!stream.chance(BasisPoints::from_bps(0)));
            assert!(stream.chance(BasisPoints::from_bps(10_000)));
        }
    }
}
