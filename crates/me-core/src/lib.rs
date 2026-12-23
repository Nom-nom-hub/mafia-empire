//! Pure game rules core for MAFIA EMPIRE.
//!
//! This crate has no I/O, no clock, no threads and no unseeded randomness.
//! See `docs/ARCHITECTURE.md` section 3 for the rules that bind it.

pub mod canonical;
pub mod money;
pub mod time;

pub use canonical::{CanonicalError, ContentHash, hash_bytes, hash_canonical};
pub use money::{BasisPoints, MoneyCents, MoneyError};
pub use time::{OFFLINE_CAP_TICKS, TICK_MS, TICKS_PER_DAY, Tick, UtcMs};
