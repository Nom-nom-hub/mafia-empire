//! Pure game rules core for MAFIA EMPIRE.
//!
//! This crate has no I/O, no clock, no threads and no unseeded randomness.
//! See `docs/ARCHITECTURE.md` section 3 for the rules that bind it.

pub mod business;
pub mod canonical;
pub mod character;
pub mod combat;
pub mod crime;
pub mod ledger;
pub mod money;
pub mod property;
pub mod ranks;
pub mod rng;
pub mod territory;
pub mod time;

pub use business::{
    BusinessError, BusinessIncome, BusinessIncomeInput, BusinessStatus, compute_business_income,
    effective_status, tier_multiplier_bps,
};
pub use canonical::{CanonicalError, ContentHash, hash_bytes, hash_canonical};
pub use character::{
    ALL_ATTRIBUTES, ALL_BACKGROUNDS, Attribute, AttributeSet, Background, CharacterError,
    MAX_ATTRIBUTE, MAX_LEVEL, MIN_ATTRIBUTE, STARTING_ATTRIBUTE_SUM, attribute_points_for_level,
    level_for_xp, rank_for_xp, skill_points_for_level, xp_for_level,
};
pub use combat::{
    BattleInput, BattleOutcome, CombatError, MAX_DISTRICT_DEFENSE_BPS, MAX_INTEL_ADVANTAGE_BPS,
    MAX_ROLE_BONUS_BPS, SWING_BPS, decide, losses_bps, resolve_battle,
};
pub use crime::{
    ALL_CRIME_TIERS, CrimeCheck, CrimeError, CrimeResolution, CrimeTier, MAX_CHANCE_BPS,
    MIN_CHANCE_BPS, can_attempt_crime, resolve_crime, roll_reward_cents,
};
pub use ledger::{
    AccountId, AccountState, Direction, Ledger, LedgerError, LedgerTransaction, Posting,
};
pub use money::{BasisPoints, MoneyCents, MoneyError};
pub use property::{
    ALL_PROPERTY_CLASSES, MAX_DISTRICT_MODIFIER_BPS, MIN_DISTRICT_MODIFIER_BPS, OwnerKind,
    Ownership, PropertyClass, PropertyError, can_transfer, is_delinquent, property_daily_upkeep,
    property_valuation, seize, transfer,
};
pub use ranks::{
    ALL_PERMISSIONS, ALL_RANKS, CriminalRank, Permission, has_permission, permissions_for,
    permissions_unlocked_at,
};
pub use rng::{RngDomain, RngStream};
pub use territory::{
    CONTROL_FULL_BPS, CONTROLLER_THRESHOLD_BPS, ContestShift, INFLUENCE_TO_BPS,
    MAX_GAIN_PER_ACTION_BPS, TerritoryError, apply_control, clamp_control, contest_shift,
    district_controller, district_output_cents, influence_gain_bps,
};
pub use time::{
    CatchUp, OFFLINE_CAP_TICKS, TICK_MS, TICKS_PER_DAY, Tick, TimeError, UtcMs, WorldClock,
};
