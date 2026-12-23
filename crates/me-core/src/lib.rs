//! Pure game rules core for MAFIA EMPIRE.
//!
//! This crate has no I/O, no clock, no threads and no unseeded randomness.
//! See `docs/ARCHITECTURE.md` section 3 for the rules that bind it.

pub mod achievements;
pub mod business;
pub mod canonical;
pub mod character;
pub mod combat;
pub mod cooldowns;
pub mod crime;
pub mod ledger;
pub mod money;
pub mod org;
pub mod police;
pub mod politics;
pub mod property;
pub mod ranks;
pub mod rivals;
pub mod rng;
pub mod territory;
pub mod time;
pub mod war;

pub use achievements::{
    ALL_METRICS, AchievementDef, AchievementError, AchievementMetric, AchievementState,
    AchievementUnlock, CharacterRecord, claim, evaluate, progress_for, validate_defs,
};
pub use business::{
    BusinessError, BusinessIncome, BusinessIncomeInput, BusinessStatus, compute_business_income,
    effective_status,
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
pub use cooldowns::{
    Cooldown, CooldownError, expires_at, is_expired, is_ready, remaining_ticks, schedule_end,
};
pub use crime::{
    ALL_CRIME_TIERS, CrimeCheck, CrimeError, CrimeResolution, CrimeTier, MAX_CHANCE_BPS,
    MIN_CHANCE_BPS, can_attempt_crime, resolve_crime, roll_reward_cents,
};
pub use ledger::{
    AccountId, AccountState, Direction, Ledger, LedgerError, LedgerTransaction, Posting,
};
pub use money::{BasisPoints, MoneyCents, MoneyError};
pub use org::{
    Invitation, InviteStatus, LoyaltyState, MAX_LOYALTY, MAX_ORG_RANKS, MIN_ORG_RANKS, Member,
    OrgError, OrgPermission, OrgRank, STARTING_LOYALTY, WAVERING_LOYALTY_MAX, accept_invitation,
    add_contribution, adjust_loyalty, apply_payday, betrayal_risk_bps, can_spend,
    decline_invitation, demote, find_member, has_org_permission, invite, is_leader_rank,
    loyalty_state, promote, successor_on_departure, treasury_deposit, treasury_withdraw,
    validate_rank_template,
};
pub use police::{
    APPEAL_FEE_BPS, APPEAL_LAWYER_MIN_CENTS, APPEAL_MAX_EVIDENCE, ArrestAttempt,
    ArrestConsequences, BASE_ARREST_CHANCE_BPS, BUY_BACK_MARKUP_BPS, CaseProgress, CaseStatus,
    HEAT_DECAY_PER_DAY, INVESTIGATION_BPS_PER_EVIDENCE_DAY, MAX_CASE_PROGRESS_BPS, MAX_HEAT,
    MAX_JAIL_DAYS, MAX_SEIZURE_SHARE_BPS, MAX_SURVEILLANCE_LEVEL, MAX_WANTED_LEVEL, PoliceCase,
    PoliceError, RecoveryAction, RecoveryOutcome, RecoveryRefusal, SeizableAsset, SeizeResult,
    Seizure, SeizureStatus, Surveillance, WANTED_THRESHOLDS, add_evidence, add_heat,
    advance_investigation, appeal_fee_cents, apply_arrest, arrest_chance_bps, attempt_arrest,
    attempt_recovery, bail_cents, buy_back_price_cents, clamp_heat, close_case, decay_heat,
    is_jailed, jail_remaining_ticks, jail_ticks_for, open_case, reduce_evidence, seize_assets,
    seizure_share_bps, send_to_auction, start_surveillance, surveillance_arrest_bonus_bps,
    surveillance_evidence, surveillance_evidence_per_day, surveillance_reveals_assets,
    tick_surveillance, wanted_level,
};
pub use politics::{
    CAMPAIGN_BPS_PER_STEP, CAMPAIGN_CENTS_PER_STEP, CAMPAIGN_WEEKS, CLEAN_REPUTATION_PER_DAY,
    COUNCIL_SEATS, Candidate, CandidateResult, CrimeClass, ELECTION_CYCLE_TICKS,
    ELECTION_CYCLE_WEEKS, ELECTION_SWING_BPS, ElectionPhase, ElectionResult, FAVOUR_TTL_TICKS,
    Favour, FavourEffect, FavourKind, MAX_CAMPAIGN_BONUS_BPS, MAX_LEVERAGE_BPS, MAX_POLICY_LEVEL,
    OfficeType, Policy, PolicyEffects, PoliticsError, REPUTATION_MAX, REPUTATION_MIN, TERM_WEEKS,
    add_reputation, apply_leak_case, campaign_bonus_bps, city_policy_effects, clamp_reputation,
    clean_reputation_recovery, election_phase, expose_favour, influence_gain, new_favour,
    next_election_tick, policy_arrest_chance, policy_business_revenue, policy_business_tax,
    policy_crime_chance, policy_district_output, policy_district_security, policy_evidence,
    policy_heat_gain, policy_investigation_speed, policy_property_income,
    reputation_damage_for_arrest, resolve_election, use_favour,
};
pub use property::{
    ALL_PROPERTY_CLASSES, MAX_DISTRICT_MODIFIER_BPS, MIN_DISTRICT_MODIFIER_BPS, OwnerKind,
    Ownership, PropertyClass, PropertyError, can_transfer, is_delinquent, property_daily_upkeep,
    property_valuation, seize, transfer,
};
pub use ranks::{
    ALL_PERMISSIONS, ALL_RANKS, CriminalRank, Permission, has_permission, permissions_for,
    permissions_unlocked_at,
};
pub use rivals::{
    CLAIM_SCORE_BORDERS_OWN, CLAIM_SCORE_MAX_EXTRA_BORDERS, CLAIM_SCORE_PER_EXTRA_BORDER,
    CLAIM_SCORE_PLAYER_TARGET, CLAIM_SCORE_PREFERRED_TYPE, CLAIM_SCORE_PRESSED_PLAYER_TARGET,
    RIVAL_PRESS_DAYS, RIVAL_STANCE_WINDOW_DAYS, RIVAL_STANCE_WINDOW_TICKS, RivalStance,
    RivalTemperament, claim_cadence_days, days_until, recent_claim_count, stance_for,
};
pub use rng::{RngDomain, RngStream};
pub use territory::{
    CONTROL_FULL_BPS, CONTROLLER_THRESHOLD_BPS, ContestShift, INFLUENCE_TO_BPS,
    MAX_GAIN_PER_ACTION_BPS, TerritoryError, apply_control, clamp_control, contest_shift,
    district_controller, district_output_cents, influence_gain_bps,
};
pub use time::{
    CatchUp, OFFLINE_CAP_TICKS, TICK_MS, TICKS_PER_DAY, TICKS_PER_SEASON, TICKS_PER_WEEK, Tick,
    TimeError, UtcMs, WEEKS_PER_SEASON, WorldClock, day_of, is_day_boundary, is_season_boundary,
    is_week_boundary, season_bounds, season_of, ticks_until_next_day, ticks_until_next_season,
    ticks_until_next_week, week_bounds, week_of,
};
pub use war::{
    CEASEFIRE_NOTICE_TICKS, CasusBelli, Declaration, MIN_SCORE_LEAD, ProposalStatus, Treaty,
    TreatyAnswer, TreatyKind, TreatyProposal, VictoryCondition, WAR_DECLARATION_COST_CENTS,
    WAR_DECLARATION_RESPECT_COST, War, WarError, WarMetrics, WarOutcome, WarStatus, answer_treaty,
    apply_battle_outcome, break_ceasefire, break_treaty, check_victory, declare_war, end_war,
    has_valid_casus, propose_treaty, resolve_war_battle, sign_ceasefire,
};
