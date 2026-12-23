//! Police: heat and wanted levels from real crimes, evidence-driven
//! investigations, surveillance, arrest risk, jail and bail, asset seizure
//! and a recovery path.
//!
//! Investigations react to what the player did: a case with no evidence never
//! progresses, no matter how many ticks pass.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::money::{BasisPoints, MoneyCents};
use crate::rng::RngStream;
use crate::time::{TICKS_PER_DAY, Tick};

/// Highest heat value.
pub const MAX_HEAT: u32 = 1_000;
/// Highest wanted level.
pub const MAX_WANTED_LEVEL: u8 = 5;
/// Heat needed for wanted levels 0..=5 (index = level).
pub const WANTED_THRESHOLDS: [u32; 6] = [0, 100, 250, 450, 700, 1_000];
/// Heat that decays per clean day without new crimes.
pub const HEAT_DECAY_PER_DAY: u32 = 120;
/// Case progress needed for an arrest warrant (100%).
pub const MAX_CASE_PROGRESS_BPS: i32 = 10_000;
/// Investigation progress in basis points per evidence point per day.
pub const INVESTIGATION_BPS_PER_EVIDENCE_DAY: i32 = 200;
/// Arrest chance base before evidence, wanted level and defence.
pub const BASE_ARREST_CHANCE_BPS: i32 = 1_500;
/// Highest surveillance level.
pub const MAX_SURVEILLANCE_LEVEL: u8 = 3;
/// Most jail time one arrest can give.
pub const MAX_JAIL_DAYS: u64 = 30;
/// Evidence at or below which an appeal is possible.
pub const APPEAL_MAX_EVIDENCE: u32 = 30;
/// Lawyer fee that counts as a real defence for an appeal.
pub const APPEAL_LAWYER_MIN_CENTS: i64 = 250_000;
/// Appeal fee as a share of the seized value.
pub const APPEAL_FEE_BPS: i64 = 1_500;
/// Buy-back price over the seized value.
pub const BUY_BACK_MARKUP_BPS: i64 = 2_000;
/// Most a seizure can take.
pub const MAX_SEIZURE_SHARE_BPS: i32 = 7_000;

/// State of a police case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseStatus {
    Open,
    Investigating,
    Warrant,
    Arrested,
    Trial,
    Closed,
}

impl CaseStatus {
    /// True while the case can take evidence and progress.
    pub const fn is_open(self) -> bool {
        matches!(self, Self::Open | Self::Investigating)
    }
}

/// State of a seized asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeizureStatus {
    /// Held by the city; can be recovered or sent to auction.
    Held,
    /// Sent to the city auction.
    Auctioned,
    /// Returned to the owner through an appeal or buy-back.
    Recovered,
}

/// One asset or cash amount that can be seized.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeizableAsset {
    pub asset_id: String,
    pub value_cents: i64,
}

/// One seizure record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seizure {
    pub asset_id: String,
    pub value_cents: i64,
    pub seized_value_cents: i64,
    pub kept_value_cents: i64,
    pub share_bps: i32,
    pub status: SeizureStatus,
}

/// Result of seizing a list of assets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeizeResult {
    pub share_bps: i32,
    pub seizures: Vec<Seizure>,
    /// Total value taken by the city.
    pub total_seized_cents: i64,
}

/// What an arrest did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrestConsequences {
    pub jailed_until_tick: Tick,
    pub bail_cents: MoneyCents,
    pub reputation_after: i32,
    pub seize: SeizeResult,
}

/// Result of one arrest attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArrestAttempt {
    pub arrested: bool,
    pub roll: u16,
    pub chance_bps: u16,
}

/// Result of one investigation advance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaseProgress {
    pub progress_bps: i32,
    pub warrant_issued: bool,
}

/// What the player can do to recover a seized asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryAction {
    /// Appeal with a lawyer and a favour; needs low evidence.
    Appeal {
        lawyer_fee_cents: i64,
        has_favour: bool,
    },
    /// Buy the asset back at the auction price.
    BuyBack,
}

/// Why a recovery was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryRefusal {
    /// The asset is not held by the city.
    NotHeld,
    /// Evidence is too high for an appeal.
    EvidenceTooHigh { evidence_points: u32 },
    /// No qualified lawyer was paid.
    NoLawyer,
    /// No favour was available to file the appeal.
    NoFavour,
}

/// Outcome of a recovery attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryOutcome {
    Recovered { cost_cents: MoneyCents },
    Refused(RecoveryRefusal),
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PoliceError {
    #[error("identifier '{0}' must not be empty")]
    EmptyId(&'static str),
    #[error("heat reduction {0} bps is outside 0..=9000")]
    HeatReductionOutOfRange(i32),
    #[error("decay bonus {0} bps is outside 0..=10000")]
    DecayBonusOutOfRange(i32),
    #[error("evidence arithmetic overflow")]
    EvidenceOverflow,
    #[error("case status {0:?} cannot accept evidence")]
    CaseNotOpen(CaseStatus),
    #[error("wanted level {0} is outside 0..=5")]
    WantedLevelOutOfRange(u8),
    #[error("investigation speed {0} bps is outside 1000..=20000")]
    SpeedOutOfRange(i32),
    #[error("case has no arrest warrant")]
    NoWarrant,
    #[error("defence bonus {0} bps is outside 0..=5000")]
    DefenceOutOfRange(i32),
    #[error("surveillance level {0} is outside 1..=3")]
    SurveillanceLevelOutOfRange(u8),
    #[error("surveillance duration must be positive")]
    ZeroSurveillanceDuration,
    #[error("case is not in the arrested state")]
    NotArrested,
    #[error("asset value must not be negative")]
    NegativeAssetValue,
    #[error("the case still has evidence; close or clear it before an appeal")]
    EvidenceStillOpen,
    #[error("recovery requires a closed case")]
    CaseNotClosed,
    #[error("tick arithmetic overflow")]
    TickOverflow,
}

// ---------------------------------------------------------------------------
// Heat and wanted level
// ---------------------------------------------------------------------------

/// Clamp heat to 0..=MAX_HEAT.
pub const fn clamp_heat(heat: u32) -> u32 {
    if heat > MAX_HEAT { MAX_HEAT } else { heat }
}

/// Wanted level for a heat value: 0..=5.
pub fn wanted_level(heat: u32) -> u8 {
    let mut level = 0u8;
    let mut index = 0usize;
    while index < WANTED_THRESHOLDS.len() {
        if heat >= WANTED_THRESHOLDS[index] {
            level = index as u8;
        }
        index += 1;
    }
    level
}

/// Add heat from an action. `reduction_bps` (skills, safehouse, items; 0..=9000)
/// cuts the gain before it is added. Heat never goes above MAX_HEAT.
pub fn add_heat(current: u32, gained: u32, reduction_bps: i32) -> Result<u32, PoliceError> {
    if !(0..=9_000).contains(&reduction_bps) {
        return Err(PoliceError::HeatReductionOutOfRange(reduction_bps));
    }
    let openness = u64::try_from(10_000 - reduction_bps).unwrap_or(0);
    let effective = (u64::from(gained) * openness / 10_000) as u32;
    Ok(clamp_heat(current.saturating_add(effective)))
}

/// Heat that decays over `ticks` of clean time. A safehouse or lawyer adds a
/// decay bonus (0..=10000 bps: 5000 = 50% faster). Heat never drops below 0.
pub fn decay_heat(current: u32, ticks: u64, decay_bonus_bps: i32) -> Result<u32, PoliceError> {
    if !(0..=10_000).contains(&decay_bonus_bps) {
        return Err(PoliceError::DecayBonusOutOfRange(decay_bonus_bps));
    }
    if current == 0 || ticks == 0 {
        return Ok(current);
    }
    let bonus = u128::try_from(10_000 + decay_bonus_bps).unwrap_or(10_000);
    let decayed = u128::from(HEAT_DECAY_PER_DAY) * u128::from(ticks) * bonus
        / (u128::from(TICKS_PER_DAY) * 10_000);
    let decayed = u32::try_from(decayed).unwrap_or(u32::MAX);
    Ok(current.saturating_sub(decayed))
}

// ---------------------------------------------------------------------------
// Cases and investigation
// ---------------------------------------------------------------------------

/// A police case against one subject in one city.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoliceCase {
    pub id: String,
    pub subject_id: String,
    pub city_id: String,
    pub status: CaseStatus,
    pub evidence_points: u32,
    /// Investigation progress 0..=10000 bps. At 10000 a warrant is issued.
    pub progress_bps: i32,
    pub opened_tick: Tick,
    pub warrant_tick: Option<Tick>,
    pub closed_tick: Option<Tick>,
    pub closed_reason: Option<String>,
    pub last_action_tick: Tick,
}

/// Open a new case. Nothing happens until evidence arrives.
pub fn open_case(
    id: &str,
    subject_id: &str,
    city_id: &str,
    tick: Tick,
) -> Result<PoliceCase, PoliceError> {
    if id.trim().is_empty() {
        return Err(PoliceError::EmptyId("case id"));
    }
    if subject_id.trim().is_empty() {
        return Err(PoliceError::EmptyId("subject id"));
    }
    if city_id.trim().is_empty() {
        return Err(PoliceError::EmptyId("city id"));
    }
    Ok(PoliceCase {
        id: id.to_owned(),
        subject_id: subject_id.to_owned(),
        city_id: city_id.to_owned(),
        status: CaseStatus::Open,
        evidence_points: 0,
        progress_bps: 0,
        opened_tick: tick,
        warrant_tick: None,
        closed_tick: None,
        closed_reason: None,
        last_action_tick: tick,
    })
}

/// Add evidence from a crime, operation or witness. Only open cases accept it.
pub fn add_evidence(case: &mut PoliceCase, points: u32, tick: Tick) -> Result<u32, PoliceError> {
    if !case.status.is_open() {
        return Err(PoliceError::CaseNotOpen(case.status));
    }
    if points == 0 {
        return Ok(case.evidence_points);
    }
    case.evidence_points = case
        .evidence_points
        .checked_add(points)
        .ok_or(PoliceError::EvidenceOverflow)?;
    if case.status == CaseStatus::Open {
        case.status = CaseStatus::Investigating;
    }
    case.last_action_tick = tick;
    Ok(case.evidence_points)
}

/// Advance the investigation over `ticks` of world time.
///
/// Progress per day is `evidence * 200 bps`, scaled by `speed_bps`
/// (10000 = normal, up to 10000 extra from policies). With no evidence, a
/// closed case, a warrant already issued, or a non-positive speed, nothing
/// happens: the timer alone does not move a case. At 100% a warrant is issued.
pub fn advance_investigation(
    case: &mut PoliceCase,
    ticks: u64,
    speed_bps: i32,
    tick: Tick,
) -> Result<CaseProgress, PoliceError> {
    if !(1_000..=20_000).contains(&speed_bps) {
        return Err(PoliceError::SpeedOutOfRange(speed_bps));
    }
    let unchanged = CaseProgress {
        progress_bps: case.progress_bps,
        warrant_issued: false,
    };
    if !case.status.is_open() || case.evidence_points == 0 || ticks == 0 || speed_bps <= 0 {
        return Ok(unchanged);
    }
    let gain = i128::from(case.evidence_points)
        * i128::from(INVESTIGATION_BPS_PER_EVIDENCE_DAY)
        * i128::from(ticks)
        * i128::from(speed_bps)
        / (i128::from(TICKS_PER_DAY) * 10_000);
    let next = (i128::from(case.progress_bps) + gain).min(i128::from(MAX_CASE_PROGRESS_BPS));
    case.progress_bps = i32::try_from(next).unwrap_or(MAX_CASE_PROGRESS_BPS);
    case.last_action_tick = tick;
    if case.progress_bps >= MAX_CASE_PROGRESS_BPS {
        case.status = CaseStatus::Warrant;
        case.warrant_tick = Some(tick);
        return Ok(CaseProgress {
            progress_bps: MAX_CASE_PROGRESS_BPS,
            warrant_issued: true,
        });
    }
    Ok(CaseProgress {
        progress_bps: case.progress_bps,
        warrant_issued: false,
    })
}

/// Drop evidence points (for example a leaked case) without ending the case.
/// Evidence never goes below zero.
pub fn reduce_evidence(case: &mut PoliceCase, points: u32) -> Result<u32, PoliceError> {
    if !case.status.is_open() {
        return Err(PoliceError::CaseNotOpen(case.status));
    }
    case.evidence_points = case.evidence_points.saturating_sub(points);
    Ok(case.evidence_points)
}

/// Close a case with a reason. A warrant cannot be closed this way after arrest.
pub fn close_case(case: &mut PoliceCase, reason: &str, tick: Tick) -> Result<(), PoliceError> {
    if case.status == CaseStatus::Closed {
        return Ok(());
    }
    case.status = CaseStatus::Closed;
    case.closed_tick = Some(tick);
    case.closed_reason = Some(reason.to_owned());
    case.last_action_tick = tick;
    Ok(())
}

// ---------------------------------------------------------------------------
// Surveillance
// ---------------------------------------------------------------------------

/// A surveillance operation on a subject in a city.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Surveillance {
    pub id: String,
    pub case_id: String,
    pub subject_id: String,
    pub city_id: String,
    pub level: u8,
    pub starts_tick: Tick,
    pub ends_tick: Tick,
    pub active: bool,
}

/// Start surveillance. Level 1..=3; the duration must be positive.
pub fn start_surveillance(
    id: &str,
    case_id: &str,
    subject_id: &str,
    city_id: &str,
    level: u8,
    now: Tick,
    duration_ticks: u64,
) -> Result<Surveillance, PoliceError> {
    if id.trim().is_empty() {
        return Err(PoliceError::EmptyId("surveillance id"));
    }
    if case_id.trim().is_empty() {
        return Err(PoliceError::EmptyId("case id"));
    }
    if subject_id.trim().is_empty() {
        return Err(PoliceError::EmptyId("subject id"));
    }
    if city_id.trim().is_empty() {
        return Err(PoliceError::EmptyId("city id"));
    }
    if !(1..=MAX_SURVEILLANCE_LEVEL).contains(&level) {
        return Err(PoliceError::SurveillanceLevelOutOfRange(level));
    }
    if duration_ticks == 0 {
        return Err(PoliceError::ZeroSurveillanceDuration);
    }
    let ends_tick = now
        .checked_add(duration_ticks)
        .ok_or(PoliceError::TickOverflow)?;
    Ok(Surveillance {
        id: id.to_owned(),
        case_id: case_id.to_owned(),
        subject_id: subject_id.to_owned(),
        city_id: city_id.to_owned(),
        level,
        starts_tick: now,
        ends_tick,
        active: true,
    })
}

/// Evidence points that active surveillance adds per day (2 per level).
pub fn surveillance_evidence_per_day(level: u8) -> Result<u32, PoliceError> {
    if !(1..=MAX_SURVEILLANCE_LEVEL).contains(&level) {
        return Err(PoliceError::SurveillanceLevelOutOfRange(level));
    }
    Ok(u32::from(level) * 2)
}

/// Surveillance at level 2 or higher reveals hidden assets.
pub fn surveillance_reveals_assets(level: u8) -> Result<bool, PoliceError> {
    if !(1..=MAX_SURVEILLANCE_LEVEL).contains(&level) {
        return Err(PoliceError::SurveillanceLevelOutOfRange(level));
    }
    Ok(level >= 2)
}

/// Extra arrest chance from surveillance, in basis points (300 per level).
pub fn surveillance_arrest_bonus_bps(level: u8) -> Result<i32, PoliceError> {
    if !(1..=MAX_SURVEILLANCE_LEVEL).contains(&level) {
        return Err(PoliceError::SurveillanceLevelOutOfRange(level));
    }
    Ok(i32::from(level) * 300)
}

/// Update the active flag at `now`. Returns true while surveillance runs;
/// it stops at `ends_tick`.
pub fn tick_surveillance(surveillance: &mut Surveillance, now: Tick) -> bool {
    surveillance.active = now.ticks() < surveillance.ends_tick.ticks();
    surveillance.active
}

/// Evidence that surveillance produced over `ticks` (truncated to whole
/// evidence points) while it is active.
pub fn surveillance_evidence(
    surveillance: &Surveillance,
    ticks: u64,
    now: Tick,
) -> Result<u32, PoliceError> {
    if !surveillance.active || now.ticks() < surveillance.starts_tick.ticks() {
        return Ok(0);
    }
    let per_day = surveillance_evidence_per_day(surveillance.level)?;
    let gained = u64::from(per_day) * ticks / TICKS_PER_DAY;
    Ok(u32::try_from(gained).unwrap_or(u32::MAX))
}

// ---------------------------------------------------------------------------
// Warrant, arrest risk and legal consequences
// ---------------------------------------------------------------------------

/// Arrest chance for a case with a warrant.
///
/// `chance = 1500 + min(evidence, 100) * 60 + wanted * 400 - defence_bps`,
/// clamped to 5%..95%. `defence_bps` models lawyers and counter-surveillance.
pub fn arrest_chance_bps(
    case: &PoliceCase,
    wanted: u8,
    defence_bps: i32,
) -> Result<BasisPoints, PoliceError> {
    if wanted > MAX_WANTED_LEVEL {
        return Err(PoliceError::WantedLevelOutOfRange(wanted));
    }
    if !(0..=5_000).contains(&defence_bps) {
        return Err(PoliceError::DefenceOutOfRange(defence_bps));
    }
    let evidence = i32::try_from(case.evidence_points.min(100)).unwrap_or(100);
    let raw = BASE_ARREST_CHANCE_BPS + evidence * 60 + i32::from(wanted) * 400 - defence_bps;
    Ok(BasisPoints::from_bps(raw.clamp(500, 9_500)))
}

/// Attempt an arrest on a case that has a warrant. The roll is drawn from the
/// seeded stream, so the same stream gives the same result. On success the
/// case moves to `Arrested`; on failure it stays at `Warrant`.
pub fn attempt_arrest(
    case: &mut PoliceCase,
    wanted: u8,
    defence_bps: i32,
    rng: &mut RngStream,
    tick: Tick,
) -> Result<ArrestAttempt, PoliceError> {
    if case.status != CaseStatus::Warrant {
        return Err(PoliceError::NoWarrant);
    }
    let chance = arrest_chance_bps(case, wanted, defence_bps)?;
    let roll = rng.below(10_000);
    let arrested = roll < chance.bps() as u32;
    if arrested {
        case.status = CaseStatus::Arrested;
    }
    case.last_action_tick = tick;
    Ok(ArrestAttempt {
        arrested,
        roll: u16::try_from(roll).unwrap_or(u16::MAX),
        chance_bps: u16::try_from(chance.bps()).unwrap_or(0),
    })
}

/// Jail time for an arrest: `1 + evidence / 10 + wanted` days, capped at 30
/// days, converted to ticks.
pub fn jail_ticks_for(evidence_points: u32, wanted: u8) -> Result<u64, PoliceError> {
    if wanted > MAX_WANTED_LEVEL {
        return Err(PoliceError::WantedLevelOutOfRange(wanted));
    }
    let days = 1 + u64::from(evidence_points / 10) + u64::from(wanted);
    Ok(days.min(MAX_JAIL_DAYS) * TICKS_PER_DAY)
}

/// Bail amount: 50,000 cents plus 15,000 per evidence point and 100,000 per
/// wanted level, capped at 50,000,000 cents.
pub fn bail_cents(evidence_points: u32, wanted: u8) -> Result<MoneyCents, PoliceError> {
    if wanted > MAX_WANTED_LEVEL {
        return Err(PoliceError::WantedLevelOutOfRange(wanted));
    }
    let raw =
        50_000i64 + 15_000 * i64::from(evidence_points.min(1_000)) + 100_000 * i64::from(wanted);
    Ok(MoneyCents::from_cents(raw.min(50_000_000)))
}

/// True while `now` is before the jail release tick.
pub fn is_jailed(jail_until_tick: Option<Tick>, now: Tick) -> bool {
    jail_until_tick.is_some_and(|until| now.ticks() < until.ticks())
}

/// Ticks left in jail (0 when free).
pub fn jail_remaining_ticks(jail_until_tick: Tick, now: Tick) -> u64 {
    jail_until_tick.ticks().saturating_sub(now.ticks())
}

/// Share of assets the city seizes, in basis points: 10% base, 10% per wanted
/// level and 2% per 10 evidence points, capped at 70%.
pub fn seizure_share_bps(wanted: u8, evidence_points: u32) -> Result<i32, PoliceError> {
    if wanted > MAX_WANTED_LEVEL {
        return Err(PoliceError::WantedLevelOutOfRange(wanted));
    }
    let raw = 1_000
        + 1_000 * i32::from(wanted)
        + i32::try_from(evidence_points / 10).unwrap_or(0).min(100) * 200;
    Ok(raw.clamp(0, MAX_SEIZURE_SHARE_BPS))
}

/// Seize part of each asset: `seized = value * share`, rounded half up.
pub fn seize_assets(
    wanted: u8,
    evidence_points: u32,
    assets: &[SeizableAsset],
) -> Result<SeizeResult, PoliceError> {
    let share_bps = seizure_share_bps(wanted, evidence_points)?;
    let mut seizures = Vec::with_capacity(assets.len());
    let mut total_seized_cents: i64 = 0;
    for asset in assets {
        if asset.value_cents < 0 {
            return Err(PoliceError::NegativeAssetValue);
        }
        let seized =
            i64::try_from((i128::from(asset.value_cents) * i128::from(share_bps) + 5_000) / 10_000)
                .unwrap_or(i64::MAX);
        let kept = asset.value_cents - seized;
        total_seized_cents = total_seized_cents.saturating_add(seized);
        seizures.push(Seizure {
            asset_id: asset.asset_id.clone(),
            value_cents: asset.value_cents,
            seized_value_cents: seized,
            kept_value_cents: kept,
            share_bps,
            status: SeizureStatus::Held,
        });
    }
    Ok(SeizeResult {
        share_bps,
        seizures,
        total_seized_cents,
    })
}

/// Apply the legal consequences of an arrest: jail time, bail amount, a
/// reputation hit and asset seizure. The case moves to `Closed` with reason
/// `arrested` (cases reset after arrest).
pub fn apply_arrest(
    case: &mut PoliceCase,
    wanted: u8,
    current_reputation: i32,
    assets: &[SeizableAsset],
    tick: Tick,
) -> Result<ArrestConsequences, PoliceError> {
    if case.status != CaseStatus::Arrested {
        return Err(PoliceError::NotArrested);
    }
    if wanted > MAX_WANTED_LEVEL {
        return Err(PoliceError::WantedLevelOutOfRange(wanted));
    }
    let jail_ticks = jail_ticks_for(case.evidence_points, wanted)?;
    let jailed_until_tick = tick
        .checked_add(jail_ticks)
        .ok_or(PoliceError::TickOverflow)?;
    let bail_cents = bail_cents(case.evidence_points, wanted)?;
    let reputation_after = crate::politics::add_reputation(
        current_reputation,
        crate::politics::reputation_damage_for_arrest(wanted, case.evidence_points),
    );
    let seize = seize_assets(wanted, case.evidence_points, assets)?;
    close_case(case, "arrested", tick)?;
    Ok(ArrestConsequences {
        jailed_until_tick,
        bail_cents,
        reputation_after,
        seize,
    })
}

// ---------------------------------------------------------------------------
// Recovery path
// ---------------------------------------------------------------------------

/// Fee for a successful appeal: 15% of the seized value, rounded half up.
pub fn appeal_fee_cents(seized_value_cents: i64) -> Result<MoneyCents, PoliceError> {
    if seized_value_cents < 0 {
        return Err(PoliceError::NegativeAssetValue);
    }
    let fee = (i128::from(seized_value_cents) * i128::from(APPEAL_FEE_BPS) + 5_000) / 10_000;
    Ok(MoneyCents::from_cents(
        i64::try_from(fee).unwrap_or(i64::MAX),
    ))
}

/// Price to buy a seized asset back: seized value plus 20%, rounded half up.
pub fn buy_back_price_cents(seized_value_cents: i64) -> Result<MoneyCents, PoliceError> {
    if seized_value_cents < 0 {
        return Err(PoliceError::NegativeAssetValue);
    }
    let price = (i128::from(seized_value_cents) * i128::from(10_000 + BUY_BACK_MARKUP_BPS) + 5_000)
        / 10_000;
    Ok(MoneyCents::from_cents(
        i64::try_from(price).unwrap_or(i64::MAX),
    ))
}

/// Try to recover one seized asset.
///
/// Buy-back always works while the asset is held. An appeal works when the
/// case is closed, evidence is at or below 30 points, a qualified lawyer was
/// paid and a favour is available. A refused attempt changes nothing.
pub fn attempt_recovery(
    seizure: &mut Seizure,
    case: &PoliceCase,
    action: RecoveryAction,
) -> Result<RecoveryOutcome, PoliceError> {
    if seizure.status != SeizureStatus::Held {
        return Ok(RecoveryOutcome::Refused(RecoveryRefusal::NotHeld));
    }
    match action {
        RecoveryAction::BuyBack => {
            let cost_cents = buy_back_price_cents(seizure.seized_value_cents)?;
            seizure.status = SeizureStatus::Recovered;
            Ok(RecoveryOutcome::Recovered { cost_cents })
        }
        RecoveryAction::Appeal {
            lawyer_fee_cents,
            has_favour,
        } => {
            if case.status != CaseStatus::Closed {
                return Ok(RecoveryOutcome::Refused(RecoveryRefusal::NotHeld));
            }
            if case.evidence_points > APPEAL_MAX_EVIDENCE {
                return Ok(RecoveryOutcome::Refused(RecoveryRefusal::EvidenceTooHigh {
                    evidence_points: case.evidence_points,
                }));
            }
            if lawyer_fee_cents < APPEAL_LAWYER_MIN_CENTS {
                return Ok(RecoveryOutcome::Refused(RecoveryRefusal::NoLawyer));
            }
            if !has_favour {
                return Ok(RecoveryOutcome::Refused(RecoveryRefusal::NoFavour));
            }
            let cost_cents = appeal_fee_cents(seizure.seized_value_cents)?;
            seizure.status = SeizureStatus::Recovered;
            Ok(RecoveryOutcome::Recovered { cost_cents })
        }
    }
}

/// Send a held asset to the city auction. It can no longer be appealed or
/// bought back through this path.
pub fn send_to_auction(seizure: &mut Seizure) -> Result<(), PoliceError> {
    if seizure.status != SeizureStatus::Held {
        return Ok(());
    }
    seizure.status = SeizureStatus::Auctioned;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::RngDomain;

    fn case_with(points: u32) -> PoliceCase {
        let mut case =
            open_case("case-1", "char-1", "vesper_bay", Tick::from_ticks(0)).expect("case");
        if points > 0 {
            add_evidence(&mut case, points, Tick::from_ticks(1)).expect("evidence");
        }
        case
    }

    fn warrant_case(points: u32) -> PoliceCase {
        let mut case = case_with(points);
        case.status = CaseStatus::Warrant;
        case.progress_bps = MAX_CASE_PROGRESS_BPS;
        case.warrant_tick = Some(Tick::from_ticks(2));
        case
    }

    fn arrest_rng(seed: u64) -> RngStream {
        RngStream::keyed(seed, Tick::from_ticks(10), RngDomain::Loot, "arrest:case-1")
    }

    #[test]
    fn heat_rises_from_actions_and_maps_to_wanted_levels() {
        assert_eq!(wanted_level(0), 0);
        assert_eq!(wanted_level(99), 0);
        assert_eq!(wanted_level(100), 1);
        assert_eq!(wanted_level(249), 1);
        assert_eq!(wanted_level(250), 2);
        assert_eq!(wanted_level(450), 3);
        assert_eq!(wanted_level(700), 4);
        assert_eq!(wanted_level(1_000), 5);
        assert_eq!(wanted_level(5_000), 5);

        // Heat gain, reduced by skills and safehouses.
        assert_eq!(add_heat(0, 25, 0), Ok(25));
        assert_eq!(add_heat(0, 25, 2_000), Ok(20));
        assert_eq!(add_heat(0, 25, 9_000), Ok(2));
        assert_eq!(add_heat(1_000, 50, 0), Ok(MAX_HEAT));
        assert_eq!(add_heat(900, 200, 0), Ok(MAX_HEAT));
        assert_eq!(
            add_heat(0, 10, 9_001),
            Err(PoliceError::HeatReductionOutOfRange(9_001))
        );
        assert_eq!(
            add_heat(0, 10, -1),
            Err(PoliceError::HeatReductionOutOfRange(-1))
        );
        // A sequence of crimes raises the wanted level.
        let mut heat = 0;
        for _ in 0..4 {
            heat = add_heat(heat, 30, 0).expect("heat");
        }
        assert_eq!(heat, 120);
        assert_eq!(wanted_level(heat), 1);
    }

    #[test]
    fn heat_decays_with_clean_time_and_safehouse_bonus() {
        assert_eq!(decay_heat(300, TICKS_PER_DAY, 0), Ok(180));
        assert_eq!(decay_heat(300, 2 * TICKS_PER_DAY, 0), Ok(60));
        assert_eq!(decay_heat(300, 10 * TICKS_PER_DAY, 0), Ok(0));
        // Safehouse: 50% faster decay.
        assert_eq!(decay_heat(300, TICKS_PER_DAY, 5_000), Ok(120));
        // Partial day: 12 ticks = 1.2% of a day -> 1.44 heat -> 1.
        assert_eq!(decay_heat(300, 12, 0), Ok(299));
        assert_eq!(decay_heat(0, TICKS_PER_DAY, 0), Ok(0));
        assert_eq!(decay_heat(300, 0, 0), Ok(300));
        assert_eq!(
            decay_heat(300, TICKS_PER_DAY, 10_001),
            Err(PoliceError::DecayBonusOutOfRange(10_001))
        );
    }

    #[test]
    fn investigation_does_nothing_on_a_timer_alone() {
        // A case with no evidence never progresses, even after 30 days.
        let mut case = case_with(0);
        let result = advance_investigation(
            &mut case,
            30 * TICKS_PER_DAY,
            10_000,
            Tick::from_ticks(43_200),
        )
        .expect("advance");
        assert_eq!(
            result,
            CaseProgress {
                progress_bps: 0,
                warrant_issued: false
            }
        );
        assert_eq!(case.status, CaseStatus::Open);
        assert_eq!(case.progress_bps, 0);
        assert_eq!(case.warrant_tick, None);

        // Opened directly as Investigating but still empty: no progress.
        let mut empty = case_with(0);
        empty.status = CaseStatus::Investigating;
        assert_eq!(
            advance_investigation(&mut empty, 1_000, 10_000, Tick::from_ticks(1_000))
                .expect("advance")
                .progress_bps,
            0
        );
    }

    #[test]
    fn evidence_from_crimes_drives_the_case_to_a_warrant() {
        let mut case = open_case("c", "char-1", "vesper_bay", Tick::from_ticks(0)).expect("case");
        // Each crime adds evidence; the first one moves the case to Investigating.
        assert_eq!(add_evidence(&mut case, 5, Tick::from_ticks(10)), Ok(5));
        assert_eq!(case.status, CaseStatus::Investigating);
        assert_eq!(case.last_action_tick, Tick::from_ticks(10));
        // Zero evidence changes nothing.
        assert_eq!(add_evidence(&mut case, 0, Tick::from_ticks(11)), Ok(5));
        assert_eq!(case.last_action_tick, Tick::from_ticks(10));

        // 5 evidence * 200 bps per day = 1000 bps per day at normal speed.
        let day = advance_investigation(&mut case, TICKS_PER_DAY, 10_000, Tick::from_ticks(1_440))
            .expect("advance");
        assert_eq!(
            day,
            CaseProgress {
                progress_bps: 1_000,
                warrant_issued: false
            }
        );
        // Under police funding speed 11000: 5 * 200 * 1.1 = 1100 bps per day.
        let fast = advance_investigation(&mut case, TICKS_PER_DAY, 11_000, Tick::from_ticks(2_880))
            .expect("advance");
        assert_eq!(fast.progress_bps, 2_100);
        // After 8 more days at normal speed the case hits 100%: 2100 + 8*1000 = 10100 -> 10000.
        let mut warrant = None;
        for day_index in 0..8 {
            let tick = Tick::from_ticks(2_880 + (day_index + 1) * TICKS_PER_DAY);
            let step =
                advance_investigation(&mut case, TICKS_PER_DAY, 10_000, tick).expect("advance");
            if step.warrant_issued {
                warrant = Some(tick);
            }
        }
        assert_eq!(case.progress_bps, MAX_CASE_PROGRESS_BPS);
        assert_eq!(case.status, CaseStatus::Warrant);
        assert_eq!(case.warrant_tick, warrant);
        assert!(warrant.is_some());
        // A warrant also needs the case to have been driven by evidence: the
        // progress per day matches evidence * 200 * speed.
        let mut slow = case_with(2);
        let step = advance_investigation(&mut slow, TICKS_PER_DAY, 10_000, Tick::from_ticks(1_440))
            .expect("advance");
        assert_eq!(step.progress_bps, 400);
        // Negative speed is rejected before any change.
        assert_eq!(
            advance_investigation(&mut slow, 10, 999, Tick::from_ticks(1_500)),
            Err(PoliceError::SpeedOutOfRange(999))
        );

        // Cases that are not open accept no evidence and do not progress.
        case.status = CaseStatus::Warrant;
        assert_eq!(
            add_evidence(&mut case, 5, Tick::from_ticks(100_000)),
            Err(PoliceError::CaseNotOpen(CaseStatus::Warrant))
        );
        assert_eq!(
            advance_investigation(&mut case, TICKS_PER_DAY, 10_000, Tick::from_ticks(100_000))
                .expect("advance")
                .progress_bps,
            MAX_CASE_PROGRESS_BPS
        );
    }

    #[test]
    fn leaking_evidence_slows_the_case() {
        let mut case = case_with(20);
        assert_eq!(reduce_evidence(&mut case, 15), Ok(5));
        assert_eq!(reduce_evidence(&mut case, 100), Ok(0));
        let waited = advance_investigation(
            &mut case,
            10 * TICKS_PER_DAY,
            10_000,
            Tick::from_ticks(20_000),
        )
        .expect("advance");
        assert_eq!(waited.progress_bps, 0);
        case.status = CaseStatus::Closed;
        assert_eq!(
            reduce_evidence(&mut case, 1),
            Err(PoliceError::CaseNotOpen(CaseStatus::Closed))
        );
    }

    #[test]
    fn case_validation_and_closing() {
        assert_eq!(
            open_case("", "s", "c", Tick::from_ticks(0)),
            Err(PoliceError::EmptyId("case id"))
        );
        assert_eq!(
            open_case("i", "", "c", Tick::from_ticks(0)),
            Err(PoliceError::EmptyId("subject id"))
        );
        assert_eq!(
            open_case("i", "s", " ", Tick::from_ticks(0)),
            Err(PoliceError::EmptyId("city id"))
        );

        let mut case = case_with(3);
        close_case(&mut case, "no evidence", Tick::from_ticks(10)).expect("close");
        assert_eq!(case.status, CaseStatus::Closed);
        assert_eq!(case.closed_tick, Some(Tick::from_ticks(10)));
        assert_eq!(case.closed_reason.as_deref(), Some("no evidence"));
        // Closing twice keeps the first close.
        close_case(&mut case, "again", Tick::from_ticks(20)).expect("close");
        assert_eq!(case.closed_reason.as_deref(), Some("no evidence"));
    }

    #[test]
    fn surveillance_grows_evidence_and_has_level_effects() {
        let now = Tick::from_ticks(100);
        let surveillance = start_surveillance(
            "s1",
            "case-1",
            "char-1",
            "vesper_bay",
            2,
            now,
            3 * TICKS_PER_DAY,
        )
        .expect("surveillance");
        assert_eq!(
            surveillance.ends_tick,
            Tick::from_ticks(100 + 3 * TICKS_PER_DAY)
        );
        assert_eq!(surveillance.level, 2);

        assert_eq!(surveillance_evidence_per_day(1), Ok(2));
        assert_eq!(surveillance_evidence_per_day(2), Ok(4));
        assert_eq!(surveillance_evidence_per_day(3), Ok(6));
        assert_eq!(surveillance_reveals_assets(1), Ok(false));
        assert_eq!(surveillance_reveals_assets(2), Ok(true));
        assert_eq!(surveillance_reveals_assets(3), Ok(true));
        assert_eq!(surveillance_arrest_bonus_bps(1), Ok(300));
        assert_eq!(surveillance_arrest_bonus_bps(3), Ok(900));

        // Two days of level-2 surveillance produce 8 evidence points.
        assert_eq!(
            surveillance_evidence(&surveillance, 2 * TICKS_PER_DAY, now),
            Ok(8)
        );
        // Half a day produces 2 points.
        assert_eq!(
            surveillance_evidence(&surveillance, TICKS_PER_DAY / 2, now),
            Ok(2)
        );

        // Surveillance stops at its end tick.
        let mut running = surveillance.clone();
        assert!(tick_surveillance(
            &mut running,
            Tick::from_ticks(100 + TICKS_PER_DAY)
        ));
        assert!(!tick_surveillance(&mut running, surveillance.ends_tick));
        assert!(!running.active);
        assert_eq!(
            surveillance_evidence(&running, TICKS_PER_DAY, surveillance.ends_tick),
            Ok(0)
        );

        // Validation.
        assert_eq!(
            start_surveillance("s", "c", "x", "city", 0, now, 10),
            Err(PoliceError::SurveillanceLevelOutOfRange(0))
        );
        assert_eq!(
            start_surveillance("s", "c", "x", "city", 4, now, 10),
            Err(PoliceError::SurveillanceLevelOutOfRange(4))
        );
        assert_eq!(
            start_surveillance("s", "c", "x", "city", 1, now, 0),
            Err(PoliceError::ZeroSurveillanceDuration)
        );
        assert_eq!(
            start_surveillance("", "c", "x", "city", 1, now, 10),
            Err(PoliceError::EmptyId("surveillance id"))
        );
        assert_eq!(
            surveillance_evidence_per_day(0),
            Err(PoliceError::SurveillanceLevelOutOfRange(0))
        );
    }

    #[test]
    fn arrest_chance_and_attempts_react_to_evidence_and_wanted_level() {
        let case = case_with(10);
        // 1500 + 10*60 + 2*400 = 2900
        assert_eq!(
            arrest_chance_bps(&case, 2, 0),
            Ok(BasisPoints::from_bps(2_900))
        );
        // A lawyer with 500 bps defence lowers it.
        assert_eq!(
            arrest_chance_bps(&case, 2, 500),
            Ok(BasisPoints::from_bps(2_400))
        );
        // Clamped to 5% at the bottom and 95% at the top.
        let empty = case_with(0);
        assert_eq!(
            arrest_chance_bps(&empty, 0, 5_000),
            Ok(BasisPoints::from_bps(500))
        );
        let big = case_with(500);
        assert_eq!(
            arrest_chance_bps(&big, 5, 0),
            Ok(BasisPoints::from_bps(9_500))
        );
        assert_eq!(
            arrest_chance_bps(&big, 5, 5_000),
            Ok(BasisPoints::from_bps(4_500))
        );
        assert_eq!(
            arrest_chance_bps(&case, 6, 0),
            Err(PoliceError::WantedLevelOutOfRange(6))
        );
        assert_eq!(
            arrest_chance_bps(&case, 1, 5_001),
            Err(PoliceError::DefenceOutOfRange(5_001))
        );

        // No warrant, no arrest attempt.
        let mut no_warrant = case_with(10);
        assert_eq!(
            attempt_arrest(
                &mut no_warrant,
                2,
                0,
                &mut arrest_rng(1),
                Tick::from_ticks(10)
            ),
            Err(PoliceError::NoWarrant)
        );

        // Deterministic for the same stream, and the roll matches the chance.
        let run = || {
            let mut case = warrant_case(10);
            let attempt = attempt_arrest(&mut case, 2, 0, &mut arrest_rng(7), Tick::from_ticks(10))
                .expect("attempt");
            (case, attempt)
        };
        let (case_a, attempt_a) = run();
        let (case_b, attempt_b) = run();
        assert_eq!(attempt_a, attempt_b);
        assert_eq!(case_a, case_b);
        assert_eq!(attempt_a.chance_bps, 2_900);
        assert_eq!(attempt_a.arrested, u32::from(attempt_a.roll) < 2_900);
        if attempt_a.arrested {
            assert_eq!(case_a.status, CaseStatus::Arrested);
        } else {
            assert_eq!(case_a.status, CaseStatus::Warrant);
        }
        assert_eq!(case_a.last_action_tick, Tick::from_ticks(10));

        // Over many seeds the arrest rate tracks the chance (29%).
        let mut arrests = 0;
        for seed in 0..1_000u64 {
            let mut case = warrant_case(10);
            let attempt =
                attempt_arrest(&mut case, 2, 0, &mut arrest_rng(seed), Tick::from_ticks(10))
                    .expect("attempt");
            if attempt.arrested {
                arrests += 1;
            }
        }
        assert!((230..=350).contains(&arrests), "arrests = {arrests}");

        // A strong defence makes arrest unlikely; a huge case makes it near certain.
        let mut never = 0;
        for seed in 0..200u64 {
            let mut case = warrant_case(100);
            if attempt_arrest(&mut case, 5, 0, &mut arrest_rng(seed), Tick::from_ticks(10))
                .expect("attempt")
                .arrested
            {
                never += 1;
            }
        }
        assert!((180..=200).contains(&never), "arrests = {never}");
    }

    #[test]
    fn jail_time_and_bail_follow_evidence_and_wanted_level() {
        assert_eq!(jail_ticks_for(0, 0), Ok(TICKS_PER_DAY));
        assert_eq!(jail_ticks_for(10, 1), Ok(3 * TICKS_PER_DAY));
        assert_eq!(jail_ticks_for(1_000, 5), Ok(MAX_JAIL_DAYS * TICKS_PER_DAY));
        assert_eq!(
            jail_ticks_for(0, 6),
            Err(PoliceError::WantedLevelOutOfRange(6))
        );

        assert_eq!(bail_cents(0, 0), Ok(MoneyCents::from_cents(50_000)));
        assert_eq!(
            bail_cents(10, 2),
            Ok(MoneyCents::from_cents(50_000 + 150_000 + 200_000))
        );
        assert_eq!(
            bail_cents(1_000, 5),
            Ok(MoneyCents::from_cents(50_000 + 15_000_000 + 500_000))
        );
        // Evidence is capped at 1000, so the bail tops out at 15,550,000 cents.
        assert_eq!(
            bail_cents(u32::MAX, 5),
            Ok(MoneyCents::from_cents(15_550_000))
        );
        assert_eq!(bail_cents(0, 6), Err(PoliceError::WantedLevelOutOfRange(6)));

        let until = Tick::from_ticks(100);
        assert!(is_jailed(Some(until), Tick::from_ticks(99)));
        assert!(!is_jailed(Some(until), Tick::from_ticks(100)));
        assert!(!is_jailed(None, Tick::from_ticks(0)));
        assert_eq!(jail_remaining_ticks(until, Tick::from_ticks(40)), 60);
        assert_eq!(jail_remaining_ticks(until, Tick::from_ticks(200)), 0);
    }

    #[test]
    fn seizure_share_rises_with_wanted_level_and_evidence() {
        assert_eq!(seizure_share_bps(0, 0), Ok(1_000));
        assert_eq!(seizure_share_bps(2, 10), Ok(1_000 + 2_000 + 200));
        assert_eq!(seizure_share_bps(5, 100), Ok(MAX_SEIZURE_SHARE_BPS));
        assert_eq!(
            seizure_share_bps(6, 0),
            Err(PoliceError::WantedLevelOutOfRange(6))
        );

        let assets = vec![
            SeizableAsset {
                asset_id: "cash".to_owned(),
                value_cents: 100_000,
            },
            SeizableAsset {
                asset_id: "van".to_owned(),
                value_cents: 2_500_001,
            },
        ];
        // Share 10%: 10,000 of cash, 250,000.1 -> 250,000 of van.
        let result = seize_assets(0, 0, &assets).expect("seize");
        assert_eq!(result.share_bps, 1_000);
        assert_eq!(result.total_seized_cents, 260_000);
        assert_eq!(result.seizures[0].seized_value_cents, 10_000);
        assert_eq!(result.seizures[0].kept_value_cents, 90_000);
        assert_eq!(result.seizures[1].seized_value_cents, 250_000);
        assert_eq!(result.seizures[1].kept_value_cents, 2_250_001);
        assert!(
            result
                .seizures
                .iter()
                .all(|s| s.status == SeizureStatus::Held)
        );

        // Half-up rounding: 5 cents at 10% = 0.5 -> 1.
        let small = vec![SeizableAsset {
            asset_id: "coin".to_owned(),
            value_cents: 5,
        }];
        let rounded = seize_assets(0, 0, &small).expect("seize");
        assert_eq!(rounded.seizures[0].seized_value_cents, 1);
        assert_eq!(rounded.seizures[0].kept_value_cents, 4);

        // Empty list and zero values are fine; negative values are refused.
        assert_eq!(
            seize_assets(3, 50, &[]).expect("seize").total_seized_cents,
            0
        );
        assert_eq!(
            seize_assets(
                0,
                0,
                &[SeizableAsset {
                    asset_id: "x".to_owned(),
                    value_cents: -1
                }]
            ),
            Err(PoliceError::NegativeAssetValue)
        );
    }

    #[test]
    fn arrest_applies_jail_bail_reputation_and_seizure_then_resets_the_case() {
        let mut case = warrant_case(20);
        // Not arrested yet: consequences cannot be applied.
        assert_eq!(
            apply_arrest(&mut case, 3, 100, &[], Tick::from_ticks(10)),
            Err(PoliceError::NotArrested)
        );
        case.status = CaseStatus::Arrested;
        let assets = vec![SeizableAsset {
            asset_id: "cash".to_owned(),
            value_cents: 1_000_000,
        }];
        // Wanted 3, evidence 20: share = 1000 + 3000 + 400 = 4400 bps; 44% of 1,000,000 = 440,000.
        let result =
            apply_arrest(&mut case, 3, 100, &assets, Tick::from_ticks(10)).expect("consequences");
        // Jail: 1 + 20/10 + 3 = 6 days.
        assert_eq!(
            result.jailed_until_tick,
            Tick::from_ticks(10 + 6 * TICKS_PER_DAY)
        );
        // Bail: 50,000 + 15,000*20 + 100,000*3 = 650,000.
        assert_eq!(result.bail_cents, MoneyCents::from_cents(650_000));
        // Reputation: -(25 + 10*3 + 20/10) = -57.
        assert_eq!(result.reputation_after, 43);
        assert_eq!(result.seize.share_bps, 4_400);
        assert_eq!(result.seize.total_seized_cents, 440_000);
        assert_eq!(result.seize.seizures[0].status, SeizureStatus::Held);
        // The case is reset and closed with reason "arrested".
        assert_eq!(case.status, CaseStatus::Closed);
        assert_eq!(case.closed_reason.as_deref(), Some("arrested"));
        assert_eq!(case.closed_tick, Some(Tick::from_ticks(10)));
    }

    #[test]
    fn recovery_path_has_clear_rules() {
        let value = 440_000i64;
        // Appeal fee: 15% of seized value. Buy-back: 20% over seized value.
        assert_eq!(appeal_fee_cents(value), Ok(MoneyCents::from_cents(66_000)));
        assert_eq!(
            buy_back_price_cents(value),
            Ok(MoneyCents::from_cents(528_000))
        );
        assert_eq!(appeal_fee_cents(-1), Err(PoliceError::NegativeAssetValue));
        assert_eq!(
            buy_back_price_cents(-1),
            Err(PoliceError::NegativeAssetValue)
        );

        let mut seizure = Seizure {
            asset_id: "cash".to_owned(),
            value_cents: 1_000_000,
            seized_value_cents: value,
            kept_value_cents: 560_000,
            share_bps: 4_400,
            status: SeizureStatus::Held,
        };
        let mut case = case_with(10);
        close_case(&mut case, "released", Tick::from_ticks(5)).expect("close");

        // Evidence too high: 20 points is above the appeal limit of 30? No:
        // 10 is fine; test a 40-point case first.
        let mut heavy = case_with(40);
        close_case(&mut heavy, "released", Tick::from_ticks(5)).expect("close");
        let refused = attempt_recovery(
            &mut seizure,
            &heavy,
            RecoveryAction::Appeal {
                lawyer_fee_cents: 300_000,
                has_favour: true,
            },
        )
        .expect("recovery");
        assert_eq!(
            refused,
            RecoveryOutcome::Refused(RecoveryRefusal::EvidenceTooHigh {
                evidence_points: 40
            })
        );
        assert_eq!(seizure.status, SeizureStatus::Held);

        // No qualified lawyer.
        let refused = attempt_recovery(
            &mut seizure,
            &case,
            RecoveryAction::Appeal {
                lawyer_fee_cents: APPEAL_LAWYER_MIN_CENTS - 1,
                has_favour: true,
            },
        )
        .expect("recovery");
        assert_eq!(refused, RecoveryOutcome::Refused(RecoveryRefusal::NoLawyer));

        // No favour.
        let refused = attempt_recovery(
            &mut seizure,
            &case,
            RecoveryAction::Appeal {
                lawyer_fee_cents: 300_000,
                has_favour: false,
            },
        )
        .expect("recovery");
        assert_eq!(refused, RecoveryOutcome::Refused(RecoveryRefusal::NoFavour));

        // An open case blocks an appeal.
        let open = case_with(10);
        let refused = attempt_recovery(
            &mut seizure,
            &open,
            RecoveryAction::Appeal {
                lawyer_fee_cents: 300_000,
                has_favour: true,
            },
        )
        .expect("recovery");
        assert_eq!(refused, RecoveryOutcome::Refused(RecoveryRefusal::NotHeld));

        // Everything in order: the appeal succeeds at the appeal fee.
        let recovered = attempt_recovery(
            &mut seizure,
            &case,
            RecoveryAction::Appeal {
                lawyer_fee_cents: 300_000,
                has_favour: true,
            },
        )
        .expect("recovery");
        assert_eq!(
            recovered,
            RecoveryOutcome::Recovered {
                cost_cents: MoneyCents::from_cents(66_000)
            }
        );
        assert_eq!(seizure.status, SeizureStatus::Recovered);
        // A second attempt is refused: it is no longer held.
        let second =
            attempt_recovery(&mut seizure, &case, RecoveryAction::BuyBack).expect("recovery");
        assert_eq!(second, RecoveryOutcome::Refused(RecoveryRefusal::NotHeld));

        // Buy-back always works on a held asset, even with heavy evidence.
        let mut auctioned = Seizure {
            status: SeizureStatus::Held,
            ..seizure.clone()
        };
        let bought =
            attempt_recovery(&mut auctioned, &heavy, RecoveryAction::BuyBack).expect("recovery");
        assert_eq!(
            bought,
            RecoveryOutcome::Recovered {
                cost_cents: MoneyCents::from_cents(528_000)
            }
        );
        assert_eq!(auctioned.status, SeizureStatus::Recovered);

        // Sending to auction removes the asset from this recovery path.
        let mut sent = seizure.clone();
        sent.status = SeizureStatus::Held;
        send_to_auction(&mut sent).expect("auction");
        assert_eq!(sent.status, SeizureStatus::Auctioned);
        let refused =
            attempt_recovery(&mut sent, &case, RecoveryAction::BuyBack).expect("recovery");
        assert_eq!(refused, RecoveryOutcome::Refused(RecoveryRefusal::NotHeld));
    }
}
