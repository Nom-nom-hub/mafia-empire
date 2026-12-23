//! Seeded 30-day replay: a small deterministic world driven by a script.
//!
//! The replay runs on the real rules in `me-core`: crime checks and rewards,
//! cooldowns, business and property income, police heat, cases, surveillance,
//! arrests and seizures, city policies, favours, elections, achievements and a
//! double-entry ledger. The same seed and script always produce the same final
//! state and the same BLAKE3 state hash.

use std::collections::BTreeMap;

use me_core::{AchievementDef, AchievementMetric, AchievementState};
use me_core::{
    ArrestConsequences, BusinessIncomeInput, BusinessStatus, Candidate, CaseProgress,
    CharacterRecord, CrimeCheck, CrimeClass, CrimeTier, CriminalRank, Favour, FavourEffect,
    FavourKind, Ledger, MoneyCents, PoliceCase, Policy, PolicyEffects, RecoveryAction,
    RecoveryOutcome, RngDomain, RngStream, SeizableAsset, Seizure, SeizureStatus, Surveillance,
    TICKS_PER_DAY, Tick, UtcMs, WorldClock, add_evidence, add_heat, add_reputation,
    advance_investigation, apply_arrest, attempt_arrest, attempt_recovery, can_attempt_crime,
    city_policy_effects, clean_reputation_recovery, compute_business_income, cooldowns::Cooldown,
    decay_heat, evaluate, influence_gain, is_day_boundary, is_jailed, jail_ticks_for, new_favour,
    open_case, policy_business_revenue, policy_evidence, policy_heat_gain,
    policy_investigation_speed, policy_property_income, reduce_evidence, resolve_crime,
    resolve_election, roll_reward_cents, schedule_end, start_surveillance,
    surveillance_arrest_bonus_bps, surveillance_evidence, tick_surveillance, use_favour,
    wanted_level,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Rules version recorded in the replay state and report.
pub const REPLAY_RULES_VERSION: u32 = 1;
/// Default length of the replay script, in days.
pub const DEFAULT_REPLAY_DAYS: u64 = 30;
/// Starting wallet balance, in cents.
pub const STARTING_CASH_CENTS: i64 = 600_000;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ReplayError {
    #[error("replay rule failed at {context}: {message}")]
    Rule {
        context: &'static str,
        message: String,
    },
    #[error("script needs at least one day")]
    ZeroDays,
}

fn rule<T>(
    context: &'static str,
    result: Result<T, impl std::fmt::Display>,
) -> Result<T, ReplayError> {
    result.map_err(|error| ReplayError::Rule {
        context,
        message: error.to_string(),
    })
}

// ---------------------------------------------------------------------------
// Replay content (compact, real numbers)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct CrimeSpec {
    id: &'static str,
    tier: u8,
    difficulty: u8,
    base_success_bps: i32,
    reward_min_cents: i64,
    reward_max_cents: i64,
    reward_xp: u64,
    heat_gain: u32,
    evidence_points: u32,
    cooldown_ticks: u64,
    class: CrimeClass,
}

const CRIMES: [CrimeSpec; 4] = [
    CrimeSpec {
        id: "pickpocket",
        tier: 1,
        difficulty: 20,
        base_success_bps: 7_500,
        reward_min_cents: 2_000,
        reward_max_cents: 6_000,
        reward_xp: 20,
        heat_gain: 5,
        evidence_points: 2,
        cooldown_ticks: 60,
        class: CrimeClass::Street,
    },
    CrimeSpec {
        id: "dock_shakedown",
        tier: 2,
        difficulty: 35,
        base_success_bps: 5_500,
        reward_min_cents: 8_000,
        reward_max_cents: 24_000,
        reward_xp: 60,
        heat_gain: 15,
        evidence_points: 5,
        cooldown_ticks: 360,
        class: CrimeClass::Extortion,
    },
    CrimeSpec {
        id: "warehouse_heist",
        tier: 3,
        difficulty: 50,
        base_success_bps: 4_200,
        reward_min_cents: 25_000,
        reward_max_cents: 70_000,
        reward_xp: 180,
        heat_gain: 35,
        evidence_points: 12,
        cooldown_ticks: 1_440,
        class: CrimeClass::Other,
    },
    CrimeSpec {
        id: "port_smuggling",
        tier: 4,
        difficulty: 52,
        base_success_bps: 3_800,
        reward_min_cents: 60_000,
        reward_max_cents: 140_000,
        reward_xp: 400,
        heat_gain: 60,
        evidence_points: 20,
        cooldown_ticks: 2_880,
        class: CrimeClass::Smuggling,
    },
];

fn crime_spec(id: &str) -> Option<&'static CrimeSpec> {
    CRIMES.iter().find(|spec| spec.id == id)
}

#[derive(Debug, Clone, Copy)]
struct BusinessSpec {
    id: &'static str,
    cost_cents: i64,
    base_revenue_cents: i64,
    upkeep_cents: i64,
    wage_cents_per_staff: i64,
    required_staff: u32,
    heat_per_day: u32,
}

const BUSINESSES: [BusinessSpec; 2] = [
    BusinessSpec {
        id: "corner_bar",
        cost_cents: 300_000,
        base_revenue_cents: 9_000,
        upkeep_cents: 2_500,
        wage_cents_per_staff: 900,
        required_staff: 3,
        heat_per_day: 1,
    },
    BusinessSpec {
        id: "dock_warehouse",
        cost_cents: 600_000,
        base_revenue_cents: 24_000,
        upkeep_cents: 6_500,
        wage_cents_per_staff: 1_200,
        required_staff: 4,
        heat_per_day: 0,
    },
];

fn business_spec(id: &str) -> Option<&'static BusinessSpec> {
    BUSINESSES.iter().find(|spec| spec.id == id)
}

#[derive(Debug, Clone, Copy)]
struct PropertySpec {
    id: &'static str,
    cost_cents: i64,
    income_cents_per_day: i64,
    upkeep_cents_per_day: i64,
    police_resistance_bps: i32,
}

const PROPERTIES: [PropertySpec; 2] = [
    PropertySpec {
        id: "safehouse",
        cost_cents: 250_000,
        income_cents_per_day: 0,
        upkeep_cents_per_day: 1_500,
        police_resistance_bps: 1_500,
    },
    PropertySpec {
        id: "apartment_block",
        cost_cents: 500_000,
        income_cents_per_day: 8_000,
        upkeep_cents_per_day: 2_000,
        police_resistance_bps: 0,
    },
];

fn property_spec(id: &str) -> Option<&'static PropertySpec> {
    PROPERTIES.iter().find(|spec| spec.id == id)
}

fn achievement_defs() -> Vec<AchievementDef> {
    vec![
        AchievementDef {
            id: "first_crime".to_owned(),
            metric: AchievementMetric::CrimesCompleted,
            target: 1,
            reward_xp: 50,
            reward_cents: MoneyCents::from_cents(5_000),
        },
        AchievementDef {
            id: "ten_crimes".to_owned(),
            metric: AchievementMetric::CrimesCompleted,
            target: 10,
            reward_xp: 100,
            reward_cents: MoneyCents::from_cents(20_000),
        },
        AchievementDef {
            id: "half_million_earned".to_owned(),
            metric: AchievementMetric::MoneyEarnedCents,
            target: 500_000,
            reward_xp: 250,
            reward_cents: MoneyCents::from_cents(50_000),
        },
        AchievementDef {
            id: "first_business".to_owned(),
            metric: AchievementMetric::BusinessesOwned,
            target: 1,
            reward_xp: 60,
            reward_cents: MoneyCents::from_cents(10_000),
        },
        AchievementDef {
            id: "first_property".to_owned(),
            metric: AchievementMetric::PropertiesOwned,
            target: 1,
            reward_xp: 60,
            reward_cents: MoneyCents::from_cents(10_000),
        },
    ]
}

// ---------------------------------------------------------------------------
// Script
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Script {
    pub commands: Vec<ScriptCommand>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScriptCommand {
    pub at_tick: u64,
    #[serde(flatten)]
    pub op: ScriptCommandOp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ScriptCommandOp {
    Crime { crime: String },
    BuyBusiness { business: String },
    BuyProperty { property: String },
    ImproveBusiness { business: String },
    SetPolicy { policy: Policy, level: u8 },
    RequestFavour { kind: FavourKind },
    UseFavour { kind: FavourKind },
    Campaign { spend_cents: i64 },
}

impl Script {
    /// The built-in 30-day business plan: crimes, purchases, policies, favours
    /// and an election campaign.
    pub fn default_30_day() -> Self {
        let mut commands = Vec::new();
        let mut push = |at_tick: u64, op: ScriptCommandOp| {
            commands.push(ScriptCommand { at_tick, op });
        };
        let day = |d: u64| d * TICKS_PER_DAY;

        // Crime routine: pickpocket early, then shakedowns, heists, smuggling.
        for day_index in 0..30u64 {
            for slot in 0..4u64 {
                push(
                    day(day_index) + 10 + slot * 300,
                    ScriptCommandOp::Crime {
                        crime: "pickpocket".to_owned(),
                    },
                );
            }
            if day_index >= 1 {
                push(
                    day(day_index) + 120,
                    ScriptCommandOp::Crime {
                        crime: "dock_shakedown".to_owned(),
                    },
                );
                push(
                    day(day_index) + 840,
                    ScriptCommandOp::Crime {
                        crime: "dock_shakedown".to_owned(),
                    },
                );
            }
            if day_index >= 3 {
                push(
                    day(day_index) + 480,
                    ScriptCommandOp::Crime {
                        crime: "warehouse_heist".to_owned(),
                    },
                );
            }
            if day_index >= 10 && day_index % 2 == 0 {
                push(
                    day(day_index) + 1_000,
                    ScriptCommandOp::Crime {
                        crime: "port_smuggling".to_owned(),
                    },
                );
            }
        }

        // Assets.
        push(
            day(2) + 600,
            ScriptCommandOp::BuyBusiness {
                business: "corner_bar".to_owned(),
            },
        );
        push(
            day(9) + 600,
            ScriptCommandOp::BuyBusiness {
                business: "dock_warehouse".to_owned(),
            },
        );
        push(
            day(3) + 700,
            ScriptCommandOp::BuyProperty {
                property: "safehouse".to_owned(),
            },
        );
        push(
            day(14) + 700,
            ScriptCommandOp::BuyProperty {
                property: "apartment_block".to_owned(),
            },
        );
        for (day_index, tick_in_day) in [(20, 800), (24, 800), (28, 800)] {
            push(
                day(day_index) + tick_in_day,
                ScriptCommandOp::ImproveBusiness {
                    business: "corner_bar".to_owned(),
                },
            );
        }

        // City policy.
        for (day_index, policy, level) in [
            (12, Policy::PoliceFunding, 2),
            (16, Policy::AntiRacketeering, 1),
            (20, Policy::ContrabandTolerance, 2),
            (24, Policy::Zoning, 1),
            (26, Policy::PortAutonomy, 1),
        ] {
            push(
                day(day_index) + 900,
                ScriptCommandOp::SetPolicy { policy, level },
            );
        }

        // Favours from officials.
        for day_index in [4, 14, 22] {
            push(
                day(day_index) + 950,
                ScriptCommandOp::RequestFavour {
                    kind: FavourKind::LeakCase,
                },
            );
            push(
                day(day_index + 1) + 950,
                ScriptCommandOp::UseFavour {
                    kind: FavourKind::LeakCase,
                },
            );
        }
        push(
            day(11) + 950,
            ScriptCommandOp::RequestFavour {
                kind: FavourKind::PauseInvestigation,
            },
        );
        push(
            day(12) + 950,
            ScriptCommandOp::UseFavour {
                kind: FavourKind::PauseInvestigation,
            },
        );

        // Election campaign on day 27; the vote is on day 28.
        push(
            day(27) + 100,
            ScriptCommandOp::Campaign {
                spend_cents: 300_000,
            },
        );

        commands.sort_by_key(|command| command.at_tick);
        Self { commands }
    }
}

// ---------------------------------------------------------------------------
// World state
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnedBusiness {
    pub id: String,
    pub tier: u8,
    pub staff: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnedProperty {
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldState {
    pub seed: u64,
    pub tick: u64,
    pub clock: WorldClock,
    pub rules_version: u32,
    pub ledger: Ledger,
    pub cash_cents: i64,
    pub attribute_value: u8,
    pub xp: u64,
    pub rank: CriminalRank,
    pub reputation: i32,
    pub heat: u32,
    pub wanted: u8,
    pub jailed_until_tick: u64,
    pub paused_until_tick: u64,
    pub clean_days: u32,
    pub record: CharacterRecord,
    pub cooldowns: BTreeMap<String, Cooldown>,
    pub case: PoliceCase,
    pub next_case_number: u32,
    pub surveillance: Option<Surveillance>,
    pub next_surveillance_number: u32,
    pub seizures: Vec<Seizure>,
    pub businesses: Vec<OwnedBusiness>,
    pub properties: Vec<OwnedProperty>,
    pub policies: Vec<(Policy, u8)>,
    pub influence: u32,
    pub favours: Vec<Favour>,
    pub next_favour_number: u32,
    pub achievements: BTreeMap<String, AchievementState>,
    pub campaign_spend_cents: Option<i64>,
    pub campaign_used: bool,
    pub election_winner: Option<String>,
    pub next_tx: u64,
    pub next_ap: u64,
    pub arrests: u32,
    pub jail_days: u64,
    pub seizures_count: u32,
    pub investigations_advanced: u32,
}

impl WorldState {
    /// Build the starting state for a seed at day 0.
    pub fn new(seed: u64) -> Result<Self, ReplayError> {
        let mut ledger = Ledger::new();
        rule("open wallet", ledger.open_account(WALLET, 0))?;
        rule("open source", ledger.open_account(SOURCE, i64::MAX))?;
        let tick = Tick::from_ticks(0);
        let case = rule("open case", open_case("case-0", "player", CITY, tick))?;
        let mut state = Self {
            seed,
            tick: 0,
            clock: WorldClock::new(tick, UtcMs::from_ms(0), UtcMs::from_ms(0)),
            rules_version: REPLAY_RULES_VERSION,
            ledger,
            cash_cents: 0,
            attribute_value: 32,
            xp: 0,
            rank: CriminalRank::from_xp(0),
            reputation: 0,
            heat: 0,
            wanted: 0,
            jailed_until_tick: 0,
            paused_until_tick: 0,
            clean_days: 0,
            record: CharacterRecord::default(),
            cooldowns: BTreeMap::new(),
            case,
            next_case_number: 1,
            surveillance: None,
            next_surveillance_number: 1,
            seizures: Vec::new(),
            businesses: Vec::new(),
            properties: Vec::new(),
            policies: Vec::new(),
            influence: 0,
            favours: Vec::new(),
            next_favour_number: 1,
            achievements: BTreeMap::new(),
            campaign_spend_cents: None,
            campaign_used: false,
            election_winner: None,
            next_tx: 1,
            next_ap: 1,
            arrests: 0,
            jail_days: 0,
            seizures_count: 0,
            investigations_advanced: 0,
        };
        state.receive(STARTING_CASH_CENTS, "starting cash")?;
        // Starting cash is not income; only real earnings count.
        state.record.money_earned_cents = 0;
        Ok(state)
    }

    fn tx_key(&mut self, prefix: &str) -> String {
        let key = format!("tx-{}-{}", prefix, self.next_tx);
        self.next_tx += 1;
        key
    }

    /// Move money from the external source into the wallet.
    fn receive(&mut self, cents: i64, label: &str) -> Result<(), ReplayError> {
        if cents <= 0 {
            return Ok(());
        }
        let key = self.tx_key("in");
        rule(
            "receive",
            self.ledger.transfer(
                key.clone(),
                key,
                SOURCE,
                WALLET,
                MoneyCents::from_cents(cents),
            ),
        )?;
        self.cash_cents += cents;
        self.record.money_earned_cents = self.record.money_earned_cents.saturating_add(cents);
        let _ = label;
        Ok(())
    }

    /// Move money from the wallet to the external sink.
    fn pay(&mut self, cents: i64) -> Result<bool, ReplayError> {
        if cents <= 0 {
            return Ok(true);
        }
        if self.cash_cents < cents {
            return Ok(false);
        }
        let key = self.tx_key("out");
        rule(
            "pay",
            self.ledger.transfer(
                key.clone(),
                key,
                WALLET,
                SOURCE,
                MoneyCents::from_cents(cents),
            ),
        )?;
        self.cash_cents -= cents;
        self.record.money_lost_cents = self.record.money_lost_cents.saturating_add(cents);
        Ok(true)
    }

    fn case_open(&self) -> bool {
        self.case.status.is_open()
    }

    fn ensure_case_open(&mut self, tick: Tick) -> Result<(), ReplayError> {
        if self.case_open() {
            return Ok(());
        }
        let id = format!("case-{}", self.next_case_number);
        self.next_case_number += 1;
        self.case = rule("open case", open_case(&id, "player", CITY, tick))?;
        self.surveillance = None;
        Ok(())
    }

    fn policy_effects(&self) -> PolicyEffects {
        city_policy_effects(&self.policies).unwrap_or_default()
    }

    fn owns_safehouse(&self) -> bool {
        self.properties
            .iter()
            .any(|property| property.id == "safehouse" && !self.asset_seized("prop:safehouse"))
    }

    fn asset_seized(&self, asset_id: &str) -> bool {
        self.seizures
            .iter()
            .any(|seizure| seizure.asset_id == asset_id && seizure.status == SeizureStatus::Held)
    }

    fn seizable_assets(&self) -> Vec<SeizableAsset> {
        let mut assets = Vec::new();
        for owned in &self.businesses {
            if let Some(spec) = business_spec(&owned.id) {
                let value = spec.cost_cents + i64::from(owned.tier) * 250_000;
                assets.push(SeizableAsset {
                    asset_id: format!("biz:{}", owned.id),
                    value_cents: value,
                });
            }
        }
        for owned in &self.properties {
            if let Some(spec) = property_spec(&owned.id) {
                assets.push(SeizableAsset {
                    asset_id: format!("prop:{}", owned.id),
                    value_cents: spec.cost_cents,
                });
            }
        }
        assets
    }

    fn assets_under_control(&self) -> u32 {
        let spare = self
            .businesses
            .iter()
            .filter(|b| !self.asset_seized(&format!("biz:{}", b.id)))
            .count();
        let props = self
            .properties
            .iter()
            .filter(|p| !self.asset_seized(&format!("prop:{}", p.id)))
            .count();
        let spare = u32::try_from(spare).unwrap_or(u32::MAX);
        let props = u32::try_from(props).unwrap_or(u32::MAX);
        (spare + props).saturating_mul(1_500)
    }

    fn use_favour_of_kind(&mut self, kind: FavourKind, tick: Tick) -> Result<bool, ReplayError> {
        let index = self.favours.iter().position(|favour| {
            favour.kind == kind && favour.used_tick.is_none() && !favour.exposed
        });
        let Some(index) = index else {
            return Ok(false);
        };
        let effect = match use_favour(&mut self.favours[index], tick) {
            Ok(effect) => effect,
            Err(_) => return Ok(false),
        };
        match effect {
            FavourEffect::LeakCase { evidence_reduction } => {
                if self.case_open() {
                    let _ = reduce_evidence(&mut self.case, evidence_reduction);
                }
            }
            FavourEffect::PauseInvestigation { ticks } => {
                self.paused_until_tick = self
                    .paused_until_tick
                    .max(tick.ticks().saturating_add(ticks));
            }
            _ => {}
        }
        Ok(true)
    }

    fn tick_commands(
        &mut self,
        commands: &[ScriptCommand],
        cursor: &mut usize,
        stats: &mut RunStats,
    ) -> Result<(), ReplayError> {
        let tick = Tick::from_ticks(self.tick);
        while *cursor < commands.len() && commands[*cursor].at_tick <= self.tick {
            let command = &commands[*cursor];
            *cursor += 1;
            stats.commands_seen += 1;
            let done = self.apply_command(&command.op, tick)?;
            if done {
                stats.executed += 1;
            } else {
                stats.skipped += 1;
            }
        }
        Ok(())
    }

    fn apply_command(&mut self, op: &ScriptCommandOp, tick: Tick) -> Result<bool, ReplayError> {
        match op {
            ScriptCommandOp::Crime { crime } => self.do_crime(crime, tick),
            ScriptCommandOp::BuyBusiness { business } => {
                if self.businesses.iter().any(|owned| owned.id == *business) {
                    return Ok(false);
                }
                let Some(spec) = business_spec(business) else {
                    return Ok(false);
                };
                if !self.pay(spec.cost_cents)? {
                    return Ok(false);
                }
                self.businesses.push(OwnedBusiness {
                    id: spec.id.to_owned(),
                    tier: 0,
                    staff: spec.required_staff,
                });
                self.record.businesses_owned =
                    u32::try_from(self.businesses.len()).unwrap_or(u32::MAX);
                Ok(true)
            }
            ScriptCommandOp::BuyProperty { property } => {
                if self.properties.iter().any(|owned| owned.id == *property) {
                    return Ok(false);
                }
                let Some(spec) = property_spec(property) else {
                    return Ok(false);
                };
                if !self.pay(spec.cost_cents)? {
                    return Ok(false);
                }
                self.properties.push(OwnedProperty {
                    id: spec.id.to_owned(),
                });
                self.record.properties_owned =
                    u32::try_from(self.properties.len()).unwrap_or(u32::MAX);
                Ok(true)
            }
            ScriptCommandOp::ImproveBusiness { business } => {
                let Some(owned) = self
                    .businesses
                    .iter_mut()
                    .find(|owned| owned.id == *business)
                else {
                    return Ok(false);
                };
                if owned.tier >= me_core::business::MAX_BUSINESS_TIER {
                    return Ok(false);
                }
                let cost = 250_000 * (i64::from(owned.tier) + 1);
                if !self.pay(cost)? {
                    return Ok(false);
                }
                if let Some(owned) = self
                    .businesses
                    .iter_mut()
                    .find(|owned| owned.id == *business)
                {
                    owned.tier += 1;
                }
                Ok(true)
            }
            ScriptCommandOp::SetPolicy { policy, level } => {
                if !(1..=3).contains(level) {
                    return Ok(false);
                }
                if self.policies.iter().any(|(existing, _)| existing == policy) {
                    return Ok(false);
                }
                let cost = u32::from(*level) * 60;
                if self.influence < cost {
                    return Ok(false);
                }
                self.influence -= cost;
                self.policies.push((*policy, *level));
                Ok(true)
            }
            ScriptCommandOp::RequestFavour { kind } => {
                if !self.pay(50_000)? {
                    return Ok(false);
                }
                let id = format!("favour-{}", self.next_favour_number);
                self.next_favour_number += 1;
                let favour = rule(
                    "new favour",
                    new_favour(&id, "player", "official", kind.office(), *kind, tick),
                )?;
                self.favours.push(favour);
                Ok(true)
            }
            ScriptCommandOp::UseFavour { kind } => self.use_favour_of_kind(*kind, tick),
            ScriptCommandOp::Campaign { spend_cents } => {
                if self.campaign_used || *spend_cents < 0 {
                    return Ok(false);
                }
                if !self.pay(*spend_cents)? {
                    return Ok(false);
                }
                self.campaign_used = true;
                self.campaign_spend_cents = Some(*spend_cents);
                Ok(true)
            }
        }
    }

    fn do_crime(&mut self, crime_id: &str, tick: Tick) -> Result<bool, ReplayError> {
        let Some(spec) = crime_spec(crime_id) else {
            return Ok(false);
        };
        let Some(tier) = CrimeTier::from_number(spec.tier) else {
            return Ok(false);
        };
        if !can_attempt_crime(self.rank, tier) {
            return Ok(false);
        }
        if is_jailed(Some(Tick::from_ticks(self.jailed_until_tick)), tick) {
            return Ok(false);
        }
        if self
            .cooldowns
            .get(spec.id)
            .is_some_and(|cooldown| !cooldown.is_ready(tick))
        {
            return Ok(false);
        }
        let effects = self.policy_effects();
        let heat_penalty = i32::try_from(self.heat / 4).unwrap_or(0).min(5_000);
        let check = CrimeCheck {
            base_bps: spec.base_success_bps,
            attribute_value: self.attribute_value,
            difficulty: spec.difficulty,
            skill_rank: 0,
            item_bonus_bps: 0,
            crew_bonus_bps: 0,
            heat_penalty_bps: heat_penalty,
        };
        let mut rng = RngStream::keyed(
            self.seed,
            tick,
            RngDomain::Crime,
            &format!("{}-{}", spec.id, tick.ticks()),
        );
        let resolution = rule("resolve crime", resolve_crime(&check, &mut rng))?;
        let cooldown_ticks = if resolution.success {
            spec.cooldown_ticks
        } else {
            spec.cooldown_ticks / 2
        };
        let ready_at = rule("cooldown", schedule_end(tick, cooldown_ticks))?;
        self.cooldowns
            .insert(spec.id.to_owned(), Cooldown::from_ready_at(ready_at));

        let heat_gain = rule(
            "policy heat",
            policy_heat_gain(spec.heat_gain, spec.class, &effects),
        )?;
        let evidence = rule(
            "policy evidence",
            policy_evidence(spec.evidence_points, &effects),
        )?;

        if resolution.success {
            let mut reward_rng = RngStream::keyed(
                self.seed,
                tick,
                RngDomain::CrimeReward,
                &format!("{}-{}", spec.id, tick.ticks()),
            );
            let reward = rule(
                "reward",
                roll_reward_cents(
                    MoneyCents::from_cents(spec.reward_min_cents),
                    MoneyCents::from_cents(spec.reward_max_cents),
                    &mut reward_rng,
                ),
            )?;
            self.receive(reward.cents(), spec.id)?;
            self.xp = self.xp.saturating_add(spec.reward_xp);
            self.rank = CriminalRank::from_xp(self.xp);
            self.record.crimes_completed = self.record.crimes_completed.saturating_add(1);
            self.heat = rule("heat", add_heat(self.heat, heat_gain, 0))?;
        } else {
            self.record.crimes_failed = self.record.crimes_failed.saturating_add(1);
            self.heat = rule("heat", add_heat(self.heat, heat_gain / 2, 0))?;
        }
        self.ensure_case_open(tick)?;
        if evidence > 0 {
            rule("evidence", add_evidence(&mut self.case, evidence, tick))?;
        }
        Ok(true)
    }

    fn daily_phase(&mut self, tick: Tick, stats: &mut RunStats) -> Result<(), ReplayError> {
        let effects = self.policy_effects();
        let day = tick.ticks() / TICKS_PER_DAY;

        // Heat decays on clean time; a safehouse speeds it up.
        let safehouse_bonus = if self.owns_safehouse() {
            property_spec("safehouse").map_or(0, |spec| spec.police_resistance_bps)
        } else {
            0
        };
        self.heat = rule(
            "heat decay",
            decay_heat(self.heat, TICKS_PER_DAY, safehouse_bonus),
        )?;
        self.wanted = wanted_level(self.heat);

        // Businesses: income, upkeep, wages and heat.
        let owned_businesses = self.businesses.clone();
        for owned in &owned_businesses {
            let Some(spec) = business_spec(&owned.id) else {
                continue;
            };
            if self.asset_seized(&format!("biz:{}", owned.id)) {
                continue;
            }
            let base_revenue = rule(
                "business revenue",
                policy_business_revenue(MoneyCents::from_cents(spec.base_revenue_cents), &effects),
            )?;
            let income = rule(
                "business income",
                compute_business_income(&BusinessIncomeInput {
                    base_revenue_cents: base_revenue.cents(),
                    tier_bps: [10_000, 12_500, 15_500, 19_000]
                        .get(usize::from(owned.tier))
                        .copied()
                        .unwrap_or(10_000),
                    staff: owned.staff,
                    required_staff: spec.required_staff,
                    demand_bps: 8_000,
                    status: BusinessStatus::Operating,
                    upkeep_cents: spec.upkeep_cents,
                    wage_cents_per_staff: spec.wage_cents_per_staff,
                }),
            )?;
            if income.net_cents >= 0 {
                self.receive(income.net_cents, spec.id)?;
            } else if !self.pay(-income.net_cents)? {
                stats.missed_payments += 1;
            }
            if spec.heat_per_day > 0 {
                self.heat = rule("business heat", add_heat(self.heat, spec.heat_per_day, 0))?;
            }
        }

        // Properties: income and upkeep.
        let owned_properties = self.properties.clone();
        for owned in &owned_properties {
            let Some(spec) = property_spec(&owned.id) else {
                continue;
            };
            if self.asset_seized(&format!("prop:{}", owned.id)) {
                continue;
            }
            let income = rule(
                "property income",
                policy_property_income(MoneyCents::from_cents(spec.income_cents_per_day), &effects),
            )?;
            self.receive(income.cents(), spec.id)?;
            if !self.pay(spec.upkeep_cents_per_day)? {
                stats.missed_payments += 1;
            }
        }

        // Political influence from control in the city.
        let control = self
            .assets_under_control()
            .saturating_add(self.influence / 100)
            .min(10_000);
        let control = i32::try_from(control).unwrap_or(10_000);
        let gain = rule("influence", influence_gain(150, control, 500))?;
        self.influence = self.influence.saturating_add(gain);

        // Clean reputation recovery when no arrest lands today.
        let reputation_before = self.reputation;

        // Surveillance follows the player only when the heat is real.
        let tick_ticks = tick.ticks();
        if let Some(mut surveillance) = self.surveillance.take() {
            if tick_surveillance(&mut surveillance, tick) {
                let evidence = rule(
                    "surveillance evidence",
                    surveillance_evidence(&surveillance, TICKS_PER_DAY, tick),
                )?;
                if evidence > 0 && self.case_open() {
                    rule("evidence", add_evidence(&mut self.case, evidence, tick))?;
                }
                self.surveillance = Some(surveillance);
            }
        } else if self.wanted >= 2 && self.case_open() {
            let id = format!("surv-{}", self.next_surveillance_number);
            self.next_surveillance_number += 1;
            let surveillance = rule(
                "start surveillance",
                start_surveillance(
                    &id,
                    &self.case.id,
                    "player",
                    CITY,
                    2,
                    tick,
                    3 * TICKS_PER_DAY,
                ),
            )?;
            self.surveillance = Some(surveillance);
        }

        // Investigation advances only while evidence exists and the case is open.
        if tick_ticks >= self.paused_until_tick && self.case_open() {
            let speed = rule(
                "investigation speed",
                policy_investigation_speed(10_000, &effects),
            )?;
            let progress: CaseProgress = rule(
                "investigation",
                advance_investigation(&mut self.case, TICKS_PER_DAY, speed, tick),
            )?;
            if progress.progress_bps > 0 {
                self.investigations_advanced += 1;
            }
        }

        // Arrest attempt when a warrant is out.
        if self.case.status == me_core::CaseStatus::Warrant {
            let surveillance_bonus = match &self.surveillance {
                Some(surveillance) if surveillance.active => rule(
                    "surveillance bonus",
                    surveillance_arrest_bonus_bps(surveillance.level),
                )?,
                _ => 0,
            };
            let mut rng =
                RngStream::keyed(self.seed, tick, RngDomain::Loot, &format!("arrest-{}", day));
            let attempt = rule(
                "arrest attempt",
                attempt_arrest(
                    &mut self.case,
                    self.wanted,
                    surveillance_bonus.min(5_000),
                    &mut rng,
                    tick,
                ),
            )?;
            if attempt.arrested {
                let assets = self.seizable_assets();
                let consequences: ArrestConsequences = rule(
                    "arrest consequences",
                    apply_arrest(&mut self.case, self.wanted, self.reputation, &assets, tick),
                )?;
                self.arrests += 1;
                self.record.arrests = self.arrests;
                let jail_ticks = rule(
                    "jail",
                    jail_ticks_for(self.case.evidence_points, self.wanted),
                )?;
                self.jail_days = self.jail_days.saturating_add(jail_ticks / TICKS_PER_DAY);
                self.jailed_until_tick = consequences.jailed_until_tick.ticks();
                self.reputation = consequences.reputation_after;
                self.seizures.extend(consequences.seize.seizures.clone());
                self.seizures_count += consequences.seize.seizures.len() as u32;
                // Pay bail when the wallet covers it; otherwise stay in jail.
                if self.pay(consequences.bail_cents.cents())? {
                    self.jailed_until_tick = 0;
                }
                self.heat /= 2;
                self.wanted = wanted_level(self.heat);
                self.surveillance = None;
                self.ensure_case_open(tick)?;
            }
        }

        // Buy back seized assets when affordable.
        let held: Vec<(usize, i64)> = self
            .seizures
            .iter()
            .enumerate()
            .filter(|(_, seizure)| seizure.status == SeizureStatus::Held)
            .map(|(index, seizure)| (index, seizure.seized_value_cents))
            .collect();
        for (index, _) in held {
            let case_snapshot = self.case.clone();
            let outcome = rule(
                "buy back",
                attempt_recovery(
                    &mut self.seizures[index],
                    &case_snapshot,
                    RecoveryAction::BuyBack,
                ),
            )?;
            match outcome {
                RecoveryOutcome::Recovered { cost_cents } => {
                    if !self.pay(cost_cents.cents())? {
                        // Roll back the seizure status: not enough cash after all.
                        self.seizures[index].status = SeizureStatus::Held;
                    }
                }
                RecoveryOutcome::Refused(_) => {}
            }
        }

        // Achievements are checked every day.
        let defs = achievement_defs();
        let unlocks = rule(
            "achievements",
            evaluate(&self.record, &defs, &mut self.achievements, tick),
        )?;
        for unlock in unlocks {
            if let Some(state) = self.achievements.get_mut(&unlock.id)
                && me_core::claim(state)
            {
                self.xp = self.xp.saturating_add(unlock.reward_xp);
                self.rank = CriminalRank::from_xp(self.xp);
                self.receive(unlock.reward_cents.cents(), &unlock.id)?;
            }
        }

        if self.reputation == reputation_before {
            self.reputation = clean_reputation_recovery(self.reputation, 1);
        }

        // Election on day 28.
        if day == 28 {
            let support = 500u32.saturating_add(self.influence / 2);
            let spend = self.campaign_spend_cents.unwrap_or(0);
            let candidates = vec![
                Candidate {
                    id: "player".to_owned(),
                    support,
                    campaign_spend_cents: spend,
                    leverage_bps: 0,
                },
                Candidate {
                    id: "rival_mayor".to_owned(),
                    support: 900,
                    campaign_spend_cents: 0,
                    leverage_bps: 1_500,
                },
            ];
            let mut rng = RngStream::keyed(self.seed, tick, RngDomain::Event, "election-day-28");
            let result = rule("election", resolve_election(&candidates, &mut rng))?;
            self.election_winner = Some(result.winner_id.clone());
            if result.winner_id == "player" {
                self.record.elections_won = self.record.elections_won.saturating_add(1);
                self.reputation = add_reputation(self.reputation, 25);
                self.influence = self.influence.saturating_add(300);
            }
        }

        Ok(())
    }
}

const WALLET: &str = "wallet:player";
const SOURCE: &str = "source:external";
const CITY: &str = "vesper_bay";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunStats {
    pub commands_seen: u32,
    pub executed: u32,
    pub skipped: u32,
    pub missed_payments: u32,
}

/// Result of one replay run, including the hash of the final state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunReport {
    pub seed: u64,
    pub days: u64,
    pub ticks: u64,
    pub rules_version: u32,
    pub state_hash: String,
    pub commands: u32,
    pub executed: u32,
    pub skipped: u32,
    pub crimes_completed: u64,
    pub crimes_failed: u64,
    pub arrests: u32,
    pub seizures: u32,
    pub cash_cents: i64,
    pub ledger_total_cents: i64,
    pub xp: u64,
    pub rank: String,
    pub reputation: i32,
    pub heat: u32,
    pub wanted: u8,
    pub influence: u32,
    pub businesses_owned: usize,
    pub properties_owned: usize,
    pub achievements_unlocked: usize,
    pub investigations_advanced: u32,
    pub election_winner: Option<String>,
    pub final_tick: u64,
}

/// Run a script for `days` days from an empty day-0 state. Pure and deterministic.
pub fn run_script(seed: u64, days: u64, script: &Script) -> Result<RunReport, ReplayError> {
    if days == 0 {
        return Err(ReplayError::ZeroDays);
    }
    let mut state = WorldState::new(seed)?;
    let mut commands = script.commands.clone();
    commands.sort_by_key(|command| command.at_tick);
    let mut stats = RunStats::default();
    let mut cursor = 0usize;
    let total_ticks = days.saturating_mul(TICKS_PER_DAY);

    for tick_index in 0..total_ticks {
        state.tick = tick_index;
        state.tick_commands(&commands, &mut cursor, &mut stats)?;
        if tick_index > 0 && is_day_boundary(Tick::from_ticks(tick_index)) {
            let tick = Tick::from_ticks(tick_index);
            state.tick = tick_index;
            state.daily_phase(tick, &mut stats)?;
        }
    }
    state.tick = total_ticks;
    let final_tick = Tick::from_ticks(total_ticks);
    state.clock = WorldClock::new(
        final_tick,
        UtcMs::from_ms(total_ticks.saturating_mul(me_core::TICK_MS)),
        UtcMs::from_ms(total_ticks.saturating_mul(me_core::TICK_MS)),
    );

    let hash = me_core::hash_canonical(&state).map_err(|error| ReplayError::Rule {
        context: "state hash",
        message: error.to_string(),
    })?;
    let ledger_total = state.ledger.total_balance_cents();
    Ok(RunReport {
        seed,
        days,
        ticks: total_ticks,
        rules_version: REPLAY_RULES_VERSION,
        state_hash: hash.to_hex(),
        commands: stats.commands_seen,
        executed: stats.executed,
        skipped: stats.skipped,
        crimes_completed: state.record.crimes_completed,
        crimes_failed: state.record.crimes_failed,
        arrests: state.arrests,
        seizures: state.seizures_count,
        cash_cents: state.cash_cents,
        ledger_total_cents: ledger_total,
        xp: state.xp,
        rank: state.rank.id().to_owned(),
        reputation: state.reputation,
        heat: state.heat,
        wanted: state.wanted,
        influence: state.influence,
        businesses_owned: state.businesses.len(),
        properties_owned: state.properties.len(),
        achievements_unlocked: state
            .achievements
            .values()
            .filter(|state| state.unlocked)
            .count(),
        investigations_advanced: state.investigations_advanced,
        election_winner: state.election_winner.clone(),
        final_tick: total_ticks,
    })
}

/// Run the built-in 30-day script for a seed.
pub fn run_default(seed: u64) -> Result<RunReport, ReplayError> {
    run_script(seed, DEFAULT_REPLAY_DAYS, &Script::default_30_day())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_script_runs_for_30_days_and_balances_the_ledger() {
        let report = run_default(7).expect("replay");
        let run = run_script(7, 30, &Script::default_30_day()).expect("explicit");
        assert_eq!(report.ticks, 43_200);
        assert_eq!(report.final_tick, 43_200);
        assert_eq!(report.days, 30);
        assert_eq!(report.state_hash, run.state_hash);
        assert!(report.executed > 40, "executed = {}", report.executed);
        assert_eq!(report.ledger_total_cents, 0);
        assert!(report.crimes_completed > 0);
        assert!(report.businesses_owned >= 1);
        assert!(report.achievements_unlocked >= 1);
        assert_eq!(report.state_hash.len(), 64);
    }

    #[test]
    fn same_seed_same_hash_and_other_seed_differs() {
        let a = run_default(42).expect("a");
        let b = run_default(42).expect("b");
        let c = run_default(43).expect("c");
        assert_eq!(a, b);
        assert_ne!(a.state_hash, c.state_hash);
    }

    #[test]
    fn empty_script_still_advances_30_days() {
        let report = run_script(1, 30, &Script::default()).expect("empty");
        assert_eq!(report.ticks, 43_200);
        assert_eq!(report.executed, 0);
        assert_eq!(report.cash_cents, STARTING_CASH_CENTS);
        assert_eq!(report.ledger_total_cents, 0);
        assert_eq!(report.crimes_completed, 0);
    }

    #[test]
    fn zero_days_is_refused() {
        assert_eq!(
            run_script(1, 0, &Script::default()),
            Err(ReplayError::ZeroDays)
        );
    }
}
