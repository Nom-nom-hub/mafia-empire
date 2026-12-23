//! War rules beyond the combat core: declarations with a casus belli, war
//! score, victory conditions, treaties and ceasefires.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::combat::{BattleInput, BattleOutcome, CombatError, resolve_battle};
use crate::org::{Member, OrgError, OrgPermission, OrgRank, find_member, has_org_permission};
use crate::rng::RngStream;
use crate::time::Tick;

/// Money a declaration costs the attacker, in cents.
pub const WAR_DECLARATION_COST_CENTS: i64 = 500_000;
/// Respect a declaration costs the attacker.
pub const WAR_DECLARATION_RESPECT_COST: i32 = 25;
/// Minimum war score lead for a `ScoreLead` victory condition.
pub const MIN_SCORE_LEAD: i32 = 100;
/// A ceasefire ends a war only if both sides agree; this is the default delay.
pub const CEASEFIRE_NOTICE_TICKS: u64 = 1_440;

/// Why war is declared. `BrokenTreaty` needs a broken treaty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CasusBelli {
    Rivalry,
    DistrictContest,
    BrokenTreaty,
    Contract,
}

/// Lifecycle of a war.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarStatus {
    Declared,
    Active,
    Ceasefire,
    Ended,
}

/// How a war ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarOutcome {
    AttackerVictory,
    DefenderVictory,
    Ceasefire,
    PeaceTreaty,
}

/// Kinds of treaties and agreements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreatyKind {
    NonAggression,
    Alliance,
    Trade,
    DistrictPartition,
    Ceasefire,
    Peace,
}

/// Condition that ends a war in favour of one side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VictoryCondition {
    /// ControlThreshold must be in 5001..=10000. The attacker wins at or above
    /// the threshold; the defender wins at or below `10000 - threshold`.
    ControlThreshold { control_bps: i32 },
    /// Capture of the enemy capital.
    CapitalCapture,
    /// Destroyed enemy asset value reaches `cents`.
    AssetValue { cents: i64 },
    /// Capture of the enemy leader.
    LeaderCapture,
    /// War score lead reaches `lead`.
    ScoreLead { lead: i32 },
}

/// One war between two organizations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct War {
    pub id: String,
    pub attacker_org_id: String,
    pub defender_org_id: String,
    pub casus_belli: CasusBelli,
    pub declared_by: String,
    pub declared_tick: Tick,
    pub status: WarStatus,
    pub attacker_score: i32,
    pub defender_score: i32,
    pub ended_tick: Option<Tick>,
    pub outcome: Option<WarOutcome>,
}

/// Result of a declaration: the war plus what it costs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub war: War,
    pub cost_cents: i64,
    pub respect_cost: i32,
}

/// A signed treaty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Treaty {
    pub id: String,
    pub war_id: Option<String>,
    pub org_a_id: String,
    pub org_b_id: String,
    pub kind: TreatyKind,
    pub signed_tick: Tick,
    pub broken_tick: Option<Tick>,
    pub broken_by: Option<String>,
}

impl Treaty {
    /// True when `org_id` is one of the two parties.
    pub fn has_party(&self, org_id: &str) -> bool {
        self.org_a_id == org_id || self.org_b_id == org_id
    }

    /// True when the treaty joins exactly these two organizations.
    pub fn is_between(&self, first: &str, second: &str) -> bool {
        (self.org_a_id == first && self.org_b_id == second)
            || (self.org_a_id == second && self.org_b_id == first)
    }
}

/// State of a treaty proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalStatus {
    Pending,
    Accepted,
    Rejected,
    Expired,
}

/// A treaty offer that the other side can accept or reject before it expires.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreatyProposal {
    pub id: String,
    pub from_org_id: String,
    pub to_org_id: String,
    pub war_id: Option<String>,
    pub kind: TreatyKind,
    pub created_tick: Tick,
    pub expires_tick: Tick,
    pub status: ProposalStatus,
}

/// Answer to a treaty proposal. `treaty` exists only when accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreatyAnswer {
    pub status: ProposalStatus,
    pub treaty: Option<Treaty>,
}

/// Facts used to check a victory condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WarMetrics {
    /// Attacker control in the contested district, 0..=10000 bps.
    pub attacker_control_bps: i32,
    pub defender_capital_captured: bool,
    pub attacker_capital_captured: bool,
    /// Value of defender assets destroyed by the attacker, in cents.
    pub destroyed_asset_cents: i64,
    pub defender_leader_captured: bool,
    pub attacker_leader_captured: bool,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WarError {
    #[error("organization ids must not be empty")]
    EmptyOrgId,
    #[error("an organization cannot declare war on itself")]
    SelfWar,
    #[error("war id must not be empty")]
    EmptyWarId,
    #[error("organization error: {0}")]
    Org(#[from] OrgError),
    #[error("no valid casus belli {0:?} for this declaration")]
    NoCasusBelli(CasusBelli),
    #[error("war '{0}' is not active")]
    WarNotActive(String),
    #[error("war '{0}' has already ended")]
    WarEnded(String),
    #[error("battle weight must be positive")]
    NonPositiveWeight,
    #[error("victory condition value is out of range")]
    BadCondition,
    #[error("not a party to war '{0}'")]
    NotAWaringParty(String),
    #[error("treaty proposal expired at tick {0}")]
    ProposalExpired(Tick),
    #[error("treaty proposal was already answered")]
    ProposalAnswered,
    #[error("treaty id must not be empty")]
    EmptyTreatyId,
    #[error("treaty '{0}' is already broken")]
    TreatyBroken(String),
    #[error("not a party to treaty '{0}'")]
    NotTreatyParty(String),
    #[error("treaty '{0}' is not a ceasefire")]
    NotACeasefire(String),
    #[error("tick arithmetic overflow")]
    TickOverflow,
    #[error("combat error: {0}")]
    Combat(#[from] CombatError),
}

/// True when `casus` is valid for `attacker_id` against `defender_id`.
///
/// Rivalry, district contest and contract need no paperwork. A broken treaty
/// is valid only when the defender broke a treaty between the two sides.
pub fn has_valid_casus(
    casus: CasusBelli,
    attacker_id: &str,
    defender_id: &str,
    treaties: &[Treaty],
) -> bool {
    match casus {
        CasusBelli::Rivalry | CasusBelli::DistrictContest | CasusBelli::Contract => true,
        CasusBelli::BrokenTreaty => treaties.iter().any(|treaty| {
            treaty.broken_tick.is_some()
                && treaty.broken_by.as_deref() == Some(defender_id)
                && treaty.is_between(attacker_id, defender_id)
        }),
    }
}

/// Declare war. The actor must be a member with the DeclareWar permission,
/// the casus belli must be valid, and the declaration has a fixed cost.
#[allow(clippy::too_many_arguments)]
pub fn declare_war(
    war_id: &str,
    attacker_org_id: &str,
    ranks: &[OrgRank],
    members: &[Member],
    actor_id: &str,
    defender_org_id: &str,
    casus_belli: CasusBelli,
    treaties: &[Treaty],
    tick: Tick,
) -> Result<Declaration, WarError> {
    if war_id.trim().is_empty() {
        return Err(WarError::EmptyWarId);
    }
    if attacker_org_id.trim().is_empty() || defender_org_id.trim().is_empty() {
        return Err(WarError::EmptyOrgId);
    }
    if attacker_org_id == defender_org_id {
        return Err(WarError::SelfWar);
    }
    let actor = find_member(members, actor_id)?;
    if !has_org_permission(ranks, actor, OrgPermission::DeclareWar) {
        return Err(OrgError::PermissionDenied(OrgPermission::DeclareWar).into());
    }
    if !has_valid_casus(casus_belli, attacker_org_id, defender_org_id, treaties) {
        return Err(WarError::NoCasusBelli(casus_belli));
    }
    Ok(Declaration {
        war: War {
            id: war_id.to_owned(),
            attacker_org_id: attacker_org_id.to_owned(),
            defender_org_id: defender_org_id.to_owned(),
            casus_belli,
            declared_by: actor_id.to_owned(),
            declared_tick: tick,
            status: WarStatus::Declared,
            attacker_score: 0,
            defender_score: 0,
            ended_tick: None,
            outcome: None,
        },
        cost_cents: WAR_DECLARATION_COST_CENTS,
        respect_cost: WAR_DECLARATION_RESPECT_COST,
    })
}

/// Apply a resolved battle to the war score. The first battle activates a
/// declared war. A winner gains `weight` points.
pub fn apply_battle_outcome(
    war: &mut War,
    outcome: &BattleOutcome,
    weight: i32,
    _tick: Tick,
) -> Result<(), WarError> {
    match war.status {
        WarStatus::Ended => return Err(WarError::WarEnded(war.id.clone())),
        WarStatus::Ceasefire => return Err(WarError::WarNotActive(war.id.clone())),
        WarStatus::Declared | WarStatus::Active => {}
    }
    if weight <= 0 {
        return Err(WarError::NonPositiveWeight);
    }
    war.status = WarStatus::Active;
    let score = if outcome.attacker_wins {
        &mut war.attacker_score
    } else {
        &mut war.defender_score
    };
    *score = score.checked_add(weight).ok_or(WarError::TickOverflow)?;
    Ok(())
}

/// Resolve one battle with the combat core and add its result to the war.
pub fn resolve_war_battle(
    war: &mut War,
    input: &BattleInput,
    weight: i32,
    rng: &mut RngStream,
    tick: Tick,
) -> Result<BattleOutcome, WarError> {
    match war.status {
        WarStatus::Ended => return Err(WarError::WarEnded(war.id.clone())),
        WarStatus::Ceasefire => return Err(WarError::WarNotActive(war.id.clone())),
        WarStatus::Declared | WarStatus::Active => {}
    }
    if weight <= 0 {
        return Err(WarError::NonPositiveWeight);
    }
    let outcome = resolve_battle(input, rng)?;
    apply_battle_outcome(war, &outcome, weight, tick)?;
    Ok(outcome)
}

/// Check a victory condition against the current war metrics.
///
/// Returns `None` while neither side has met the condition. An ended war
/// cannot be won again.
pub fn check_victory(
    war: &War,
    condition: &VictoryCondition,
    metrics: &WarMetrics,
) -> Result<Option<WarOutcome>, WarError> {
    if war.status == WarStatus::Ended {
        return Err(WarError::WarEnded(war.id.clone()));
    }
    if !(0..=10_000).contains(&metrics.attacker_control_bps) || metrics.destroyed_asset_cents < 0 {
        return Err(WarError::BadCondition);
    }
    let outcome = match *condition {
        VictoryCondition::ControlThreshold { control_bps } => {
            if !(5_001..=10_000).contains(&control_bps) {
                return Err(WarError::BadCondition);
            }
            if metrics.attacker_control_bps >= control_bps {
                Some(WarOutcome::AttackerVictory)
            } else if metrics.attacker_control_bps <= 10_000 - control_bps {
                Some(WarOutcome::DefenderVictory)
            } else {
                None
            }
        }
        VictoryCondition::CapitalCapture => {
            if metrics.defender_capital_captured {
                Some(WarOutcome::AttackerVictory)
            } else if metrics.attacker_capital_captured {
                Some(WarOutcome::DefenderVictory)
            } else {
                None
            }
        }
        VictoryCondition::AssetValue { cents } => {
            if cents <= 0 {
                return Err(WarError::BadCondition);
            }
            if metrics.destroyed_asset_cents >= cents {
                Some(WarOutcome::AttackerVictory)
            } else {
                None
            }
        }
        VictoryCondition::LeaderCapture => {
            if metrics.defender_leader_captured {
                Some(WarOutcome::AttackerVictory)
            } else if metrics.attacker_leader_captured {
                Some(WarOutcome::DefenderVictory)
            } else {
                None
            }
        }
        VictoryCondition::ScoreLead { lead } => {
            if lead < MIN_SCORE_LEAD {
                return Err(WarError::BadCondition);
            }
            let diff = war.attacker_score.saturating_sub(war.defender_score);
            if diff >= lead {
                Some(WarOutcome::AttackerVictory)
            } else if -diff >= lead {
                Some(WarOutcome::DefenderVictory)
            } else {
                None
            }
        }
    };
    Ok(outcome)
}

/// End a war with an outcome.
pub fn end_war(war: &mut War, outcome: WarOutcome, tick: Tick) -> Result<(), WarError> {
    if war.status == WarStatus::Ended {
        return Err(WarError::WarEnded(war.id.clone()));
    }
    war.status = WarStatus::Ended;
    war.ended_tick = Some(tick);
    war.outcome = Some(outcome);
    Ok(())
}

/// Propose a treaty. It stays open until `tick + ttl_ticks` (inclusive).
pub fn propose_treaty(
    id: &str,
    from_org_id: &str,
    to_org_id: &str,
    war_id: Option<&str>,
    kind: TreatyKind,
    tick: Tick,
    ttl_ticks: u64,
) -> Result<TreatyProposal, WarError> {
    if id.trim().is_empty() {
        return Err(WarError::EmptyTreatyId);
    }
    if from_org_id.trim().is_empty() || to_org_id.trim().is_empty() {
        return Err(WarError::EmptyOrgId);
    }
    if from_org_id == to_org_id {
        return Err(WarError::SelfWar);
    }
    let expires_tick = tick.checked_add(ttl_ticks).ok_or(WarError::TickOverflow)?;
    Ok(TreatyProposal {
        id: id.to_owned(),
        from_org_id: from_org_id.to_owned(),
        to_org_id: to_org_id.to_owned(),
        war_id: war_id.map(str::to_owned),
        kind,
        created_tick: tick,
        expires_tick,
        status: ProposalStatus::Pending,
    })
}

/// Accept or reject a treaty proposal.
///
/// An expired proposal is marked `Expired` and returns `ProposalExpired`.
/// Accepting creates a signed treaty; rejecting creates none.
pub fn answer_treaty(
    proposal: &mut TreatyProposal,
    accept: bool,
    treaty_id: &str,
    tick: Tick,
) -> Result<TreatyAnswer, WarError> {
    if proposal.status != ProposalStatus::Pending {
        return Err(WarError::ProposalAnswered);
    }
    if tick.ticks() > proposal.expires_tick.ticks() {
        proposal.status = ProposalStatus::Expired;
        return Err(WarError::ProposalExpired(proposal.expires_tick));
    }
    if !accept {
        proposal.status = ProposalStatus::Rejected;
        return Ok(TreatyAnswer {
            status: ProposalStatus::Rejected,
            treaty: None,
        });
    }
    if treaty_id.trim().is_empty() {
        return Err(WarError::EmptyTreatyId);
    }
    proposal.status = ProposalStatus::Accepted;
    Ok(TreatyAnswer {
        status: ProposalStatus::Accepted,
        treaty: Some(Treaty {
            id: treaty_id.to_owned(),
            war_id: proposal.war_id.clone(),
            org_a_id: proposal.from_org_id.clone(),
            org_b_id: proposal.to_org_id.clone(),
            kind: proposal.kind,
            signed_tick: tick,
            broken_tick: None,
            broken_by: None,
        }),
    })
}

/// Break a treaty. Only a party can break it, and only once.
pub fn break_treaty(treaty: &mut Treaty, org_id: &str, tick: Tick) -> Result<(), WarError> {
    if treaty.broken_tick.is_some() {
        return Err(WarError::TreatyBroken(treaty.id.clone()));
    }
    if !treaty.has_party(org_id) {
        return Err(WarError::NotTreatyParty(treaty.id.clone()));
    }
    treaty.broken_tick = Some(tick);
    treaty.broken_by = Some(org_id.to_owned());
    Ok(())
}

/// Sign a ceasefire between the two parties of an active war.
///
/// The war moves to `Ceasefire`; the returned treaty is broken if war resumes.
pub fn sign_ceasefire(
    war: &mut War,
    treaty_id: &str,
    org_id: &str,
    tick: Tick,
) -> Result<Treaty, WarError> {
    match war.status {
        WarStatus::Ended => return Err(WarError::WarEnded(war.id.clone())),
        WarStatus::Ceasefire => return Err(WarError::WarNotActive(war.id.clone())),
        WarStatus::Declared | WarStatus::Active => {}
    }
    if treaty_id.trim().is_empty() {
        return Err(WarError::EmptyTreatyId);
    }
    if org_id != war.attacker_org_id && org_id != war.defender_org_id {
        return Err(WarError::NotAWaringParty(war.id.clone()));
    }
    war.status = WarStatus::Ceasefire;
    Ok(Treaty {
        id: treaty_id.to_owned(),
        war_id: Some(war.id.clone()),
        org_a_id: war.attacker_org_id.clone(),
        org_b_id: war.defender_org_id.clone(),
        kind: TreatyKind::Ceasefire,
        signed_tick: tick,
        broken_tick: None,
        broken_by: None,
    })
}

/// Break a ceasefire: the treaty is marked broken and the war is active again.
pub fn break_ceasefire(
    war: &mut War,
    treaty: &mut Treaty,
    org_id: &str,
    tick: Tick,
) -> Result<(), WarError> {
    if war.status != WarStatus::Ceasefire {
        return Err(WarError::WarNotActive(war.id.clone()));
    }
    if treaty.kind != TreatyKind::Ceasefire {
        return Err(WarError::NotACeasefire(treaty.id.clone()));
    }
    if treaty.war_id.as_deref() != Some(war.id.as_str()) {
        return Err(WarError::NotTreatyParty(treaty.id.clone()));
    }
    break_treaty(treaty, org_id, tick)?;
    war.status = WarStatus::Active;
    war.outcome = None;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::org::OrgRank;
    use crate::rng::RngDomain;

    fn ranks() -> Vec<OrgRank> {
        use OrgPermission::*;
        let mut ranks: Vec<OrgRank> = (0..10)
            .map(|index| OrgRank {
                id: format!("r{index}"),
                name: format!("Rank {index}"),
                permissions: vec![Invite, ManageRoster],
                spend_limit_cents: 0,
            })
            .collect();
        ranks[9].id = "leader".to_owned();
        ranks[9].permissions = OrgPermission::ALL.to_vec();
        ranks[8].permissions = vec![Invite, ManageRoster, DeclareWar];
        ranks
    }

    fn members() -> Vec<Member> {
        vec![
            Member::new("leader", 9, Tick::from_ticks(0)),
            Member::new("boss", 8, Tick::from_ticks(1)),
            Member::new("low", 1, Tick::from_ticks(2)),
        ]
    }

    fn war() -> War {
        War {
            id: "war-1".to_owned(),
            attacker_org_id: "org:a".to_owned(),
            defender_org_id: "org:b".to_owned(),
            casus_belli: CasusBelli::Rivalry,
            declared_by: "boss".to_owned(),
            declared_tick: Tick::from_ticks(10),
            status: WarStatus::Declared,
            attacker_score: 0,
            defender_score: 0,
            ended_tick: None,
            outcome: None,
        }
    }

    fn battle(attacker_wins: bool) -> BattleOutcome {
        BattleOutcome {
            attacker_wins,
            attack_score: if attacker_wins { 120 } else { 80 },
            defense_score: if attacker_wins { 80 } else { 120 },
            winner_losses_bps: 2_000,
            loser_losses_bps: 6_000,
        }
    }

    #[test]
    fn declaration_needs_a_member_with_permission_and_a_valid_casus() {
        let tick = Tick::from_ticks(10);
        let declaration = declare_war(
            "war-1",
            "org:a",
            &ranks(),
            &members(),
            "boss",
            "org:b",
            CasusBelli::Rivalry,
            &[],
            tick,
        )
        .expect("declaration");
        assert_eq!(declaration.war.status, WarStatus::Declared);
        assert_eq!(declaration.war.attacker_org_id, "org:a");
        assert_eq!(declaration.war.defender_org_id, "org:b");
        assert_eq!(declaration.war.declared_by, "boss");
        assert_eq!(declaration.war.declared_tick, tick);
        assert_eq!(declaration.cost_cents, WAR_DECLARATION_COST_CENTS);
        assert_eq!(declaration.respect_cost, WAR_DECLARATION_RESPECT_COST);

        // Low rank lacks DeclareWar.
        assert_eq!(
            declare_war(
                "w",
                "org:a",
                &ranks(),
                &members(),
                "low",
                "org:b",
                CasusBelli::Rivalry,
                &[],
                tick
            ),
            Err(WarError::Org(OrgError::PermissionDenied(
                OrgPermission::DeclareWar
            )))
        );
        // Unknown actor.
        assert_eq!(
            declare_war(
                "w",
                "org:a",
                &ranks(),
                &members(),
                "ghost",
                "org:b",
                CasusBelli::Rivalry,
                &[],
                tick
            ),
            Err(WarError::Org(OrgError::MemberNotFound("ghost".to_owned())))
        );
        // Self war and empty ids.
        assert_eq!(
            declare_war(
                "w",
                "org:a",
                &ranks(),
                &members(),
                "boss",
                "org:a",
                CasusBelli::Rivalry,
                &[],
                tick
            ),
            Err(WarError::SelfWar)
        );
        assert_eq!(
            declare_war(
                "",
                "org:a",
                &ranks(),
                &members(),
                "boss",
                "org:b",
                CasusBelli::Rivalry,
                &[],
                tick
            ),
            Err(WarError::EmptyWarId)
        );
        assert_eq!(
            declare_war(
                "w",
                " ",
                &ranks(),
                &members(),
                "boss",
                "org:b",
                CasusBelli::Rivalry,
                &[],
                tick
            ),
            Err(WarError::EmptyOrgId)
        );
    }

    #[test]
    fn broken_treaty_casus_requires_the_defender_to_have_broken_a_treaty() {
        let mut treaty = Treaty {
            id: "t1".to_owned(),
            war_id: None,
            org_a_id: "org:a".to_owned(),
            org_b_id: "org:b".to_owned(),
            kind: TreatyKind::NonAggression,
            signed_tick: Tick::from_ticks(1),
            broken_tick: None,
            broken_by: None,
        };
        // Unbroken treaties do not justify a BrokenTreaty war.
        assert!(!has_valid_casus(
            CasusBelli::BrokenTreaty,
            "org:a",
            "org:b",
            &[treaty.clone()]
        ));
        // Broken by a third party: not valid either.
        let mut other = treaty.clone();
        other.org_b_id = "org:c".to_owned();
        other.broken_tick = Some(Tick::from_ticks(5));
        other.broken_by = Some("org:c".to_owned());
        assert!(!has_valid_casus(
            CasusBelli::BrokenTreaty,
            "org:a",
            "org:b",
            &[other]
        ));
        // Broken by the defender: valid.
        break_treaty(&mut treaty, "org:b", Tick::from_ticks(5)).expect("break");
        assert!(has_valid_casus(
            CasusBelli::BrokenTreaty,
            "org:a",
            "org:b",
            &[treaty.clone()]
        ));
        // Not valid in the other direction.
        assert!(!has_valid_casus(
            CasusBelli::BrokenTreaty,
            "org:b",
            "org:a",
            &[treaty]
        ));

        let declaration = declare_war(
            "war-2",
            "org:a",
            &ranks(),
            &members(),
            "leader",
            "org:b",
            CasusBelli::BrokenTreaty,
            &[],
            Tick::from_ticks(6),
        );
        assert_eq!(
            declaration,
            Err(WarError::NoCasusBelli(CasusBelli::BrokenTreaty))
        );
        assert!(has_valid_casus(CasusBelli::Contract, "org:a", "org:b", &[]));
        assert!(has_valid_casus(
            CasusBelli::DistrictContest,
            "org:a",
            "org:b",
            &[]
        ));
    }

    #[test]
    fn battles_add_war_score_and_activate_the_war() {
        let mut war = war();
        apply_battle_outcome(&mut war, &battle(true), 100, Tick::from_ticks(20)).expect("battle");
        assert_eq!(war.status, WarStatus::Active);
        assert_eq!(war.attacker_score, 100);
        assert_eq!(war.defender_score, 0);

        apply_battle_outcome(&mut war, &battle(false), 40, Tick::from_ticks(21)).expect("battle");
        assert_eq!(war.attacker_score, 100);
        assert_eq!(war.defender_score, 40);

        assert_eq!(
            apply_battle_outcome(&mut war, &battle(true), 0, Tick::from_ticks(22)),
            Err(WarError::NonPositiveWeight)
        );
        assert_eq!(war.attacker_score, 100);
    }

    #[test]
    fn war_battle_resolution_is_seeded_and_reproducible() {
        let input = BattleInput {
            attack_value: 1_000,
            defense_value: 1_000,
            assault_bonus_bps: 0,
            defense_bonus_bps: 0,
            intel_advantage_bps: 0,
            district_defense_bps: 0,
        };
        let run = || {
            let mut war = war();
            let mut rng = RngStream::keyed(9, Tick::from_ticks(30), RngDomain::Battle, "w1");
            let outcome = resolve_war_battle(&mut war, &input, 100, &mut rng, Tick::from_ticks(30))
                .expect("battle");
            (war, outcome)
        };
        let (war_a, outcome_a) = run();
        let (war_b, outcome_b) = run();
        assert_eq!(outcome_a, outcome_b);
        assert_eq!(war_a, war_b);
        assert_eq!(war_a.status, WarStatus::Active);
        if outcome_a.attacker_wins {
            assert_eq!(war_a.attacker_score, 100);
            assert_eq!(war_a.defender_score, 0);
        } else {
            assert_eq!(war_a.defender_score, 100);
        }
    }

    #[test]
    fn victory_conditions() {
        let mut war = war();
        war.status = WarStatus::Active;
        war.attacker_score = 300;
        war.defender_score = 150;
        let mut metrics = WarMetrics::default();

        // ScoreLead: needs at least 100.
        assert_eq!(
            check_victory(&war, &VictoryCondition::ScoreLead { lead: 200 }, &metrics),
            Ok(None)
        );
        assert_eq!(
            check_victory(&war, &VictoryCondition::ScoreLead { lead: 150 }, &metrics),
            Ok(Some(WarOutcome::AttackerVictory))
        );
        assert_eq!(
            check_victory(&war, &VictoryCondition::ScoreLead { lead: 99 }, &metrics),
            Err(WarError::BadCondition)
        );
        war.defender_score = 500;
        assert_eq!(
            check_victory(&war, &VictoryCondition::ScoreLead { lead: 150 }, &metrics),
            Ok(Some(WarOutcome::DefenderVictory))
        );

        // ControlThreshold must be above 50%, else refused.
        assert_eq!(
            check_victory(
                &war,
                &VictoryCondition::ControlThreshold { control_bps: 5_000 },
                &metrics
            ),
            Err(WarError::BadCondition)
        );
        metrics.attacker_control_bps = 6_999;
        assert_eq!(
            check_victory(
                &war,
                &VictoryCondition::ControlThreshold { control_bps: 7_000 },
                &metrics
            ),
            Ok(None)
        );
        metrics.attacker_control_bps = 7_000;
        assert_eq!(
            check_victory(
                &war,
                &VictoryCondition::ControlThreshold { control_bps: 7_000 },
                &metrics
            ),
            Ok(Some(WarOutcome::AttackerVictory))
        );
        metrics.attacker_control_bps = 3_000;
        assert_eq!(
            check_victory(
                &war,
                &VictoryCondition::ControlThreshold { control_bps: 7_000 },
                &metrics
            ),
            Ok(Some(WarOutcome::DefenderVictory))
        );
        metrics.attacker_control_bps = 10_001;
        assert_eq!(
            check_victory(
                &war,
                &VictoryCondition::ControlThreshold { control_bps: 7_000 },
                &metrics
            ),
            Err(WarError::BadCondition)
        );

        // Capital capture in both directions.
        let mut metrics = WarMetrics::default();
        assert_eq!(
            check_victory(&war, &VictoryCondition::CapitalCapture, &metrics),
            Ok(None)
        );
        metrics.defender_capital_captured = true;
        assert_eq!(
            check_victory(&war, &VictoryCondition::CapitalCapture, &metrics),
            Ok(Some(WarOutcome::AttackerVictory))
        );
        metrics = WarMetrics {
            attacker_capital_captured: true,
            ..WarMetrics::default()
        };
        assert_eq!(
            check_victory(&war, &VictoryCondition::CapitalCapture, &metrics),
            Ok(Some(WarOutcome::DefenderVictory))
        );

        // Leader capture.
        let mut metrics = WarMetrics::default();
        assert_eq!(
            check_victory(&war, &VictoryCondition::LeaderCapture, &metrics),
            Ok(None)
        );
        metrics.defender_leader_captured = true;
        assert_eq!(
            check_victory(&war, &VictoryCondition::LeaderCapture, &metrics),
            Ok(Some(WarOutcome::AttackerVictory))
        );

        // Asset value.
        let mut metrics = WarMetrics::default();
        assert_eq!(
            check_victory(&war, &VictoryCondition::AssetValue { cents: 0 }, &metrics),
            Err(WarError::BadCondition)
        );
        metrics.destroyed_asset_cents = 1_000_000;
        assert_eq!(
            check_victory(
                &war,
                &VictoryCondition::AssetValue { cents: 1_000_000 },
                &metrics
            ),
            Ok(Some(WarOutcome::AttackerVictory))
        );
        assert_eq!(
            check_victory(
                &war,
                &VictoryCondition::AssetValue { cents: 2_000_000 },
                &metrics
            ),
            Ok(None)
        );
    }

    #[test]
    fn ended_wars_cannot_be_won_or_fought_again() {
        let mut war = war();
        end_war(&mut war, WarOutcome::PeaceTreaty, Tick::from_ticks(50)).expect("end");
        assert_eq!(war.status, WarStatus::Ended);
        assert_eq!(war.ended_tick, Some(Tick::from_ticks(50)));
        assert_eq!(war.outcome, Some(WarOutcome::PeaceTreaty));
        assert_eq!(
            check_victory(
                &war,
                &VictoryCondition::CapitalCapture,
                &WarMetrics::default()
            ),
            Err(WarError::WarEnded("war-1".to_owned()))
        );
        assert_eq!(
            apply_battle_outcome(&mut war, &battle(true), 10, Tick::from_ticks(51)),
            Err(WarError::WarEnded("war-1".to_owned()))
        );
        assert_eq!(
            end_war(&mut war, WarOutcome::AttackerVictory, Tick::from_ticks(52)),
            Err(WarError::WarEnded("war-1".to_owned()))
        );
    }

    #[test]
    fn treaty_proposals_expire_and_accept_or_reject() {
        let mut proposal = propose_treaty(
            "p1",
            "org:a",
            "org:b",
            None,
            TreatyKind::NonAggression,
            Tick::from_ticks(100),
            50,
        )
        .expect("proposal");
        assert_eq!(proposal.expires_tick, Tick::from_ticks(150));
        assert_eq!(proposal.status, ProposalStatus::Pending);

        // Reject.
        let answer =
            answer_treaty(&mut proposal, false, "t1", Tick::from_ticks(110)).expect("answer");
        assert_eq!(answer.status, ProposalStatus::Rejected);
        assert!(answer.treaty.is_none());
        assert_eq!(
            answer_treaty(&mut proposal, true, "t1", Tick::from_ticks(111)),
            Err(WarError::ProposalAnswered)
        );

        // Accept at the last valid tick.
        let mut second = propose_treaty(
            "p2",
            "org:a",
            "org:b",
            Some("war-1"),
            TreatyKind::Alliance,
            Tick::from_ticks(100),
            50,
        )
        .expect("proposal");
        let answer = answer_treaty(&mut second, true, "t2", Tick::from_ticks(150)).expect("answer");
        let treaty = answer.treaty.expect("treaty");
        assert_eq!(answer.status, ProposalStatus::Accepted);
        assert_eq!(treaty.id, "t2");
        assert_eq!(treaty.kind, TreatyKind::Alliance);
        assert_eq!(treaty.war_id.as_deref(), Some("war-1"));
        assert_eq!(treaty.org_a_id, "org:a");
        assert_eq!(treaty.org_b_id, "org:b");
        assert_eq!(treaty.signed_tick, Tick::from_ticks(150));

        // One tick late: expired, and the proposal is marked Expired.
        let mut third = propose_treaty(
            "p3",
            "org:a",
            "org:b",
            None,
            TreatyKind::Trade,
            Tick::from_ticks(100),
            50,
        )
        .expect("proposal");
        assert_eq!(
            answer_treaty(&mut third, true, "t3", Tick::from_ticks(151)),
            Err(WarError::ProposalExpired(Tick::from_ticks(150)))
        );
        assert_eq!(third.status, ProposalStatus::Expired);
        assert_eq!(
            answer_treaty(&mut third, true, "t3", Tick::from_ticks(152)),
            Err(WarError::ProposalAnswered)
        );

        // Input checks.
        assert_eq!(
            propose_treaty(
                "",
                "org:a",
                "org:b",
                None,
                TreatyKind::Trade,
                Tick::from_ticks(0),
                1
            ),
            Err(WarError::EmptyTreatyId)
        );
        assert_eq!(
            propose_treaty(
                "p",
                "org:a",
                "org:a",
                None,
                TreatyKind::Trade,
                Tick::from_ticks(0),
                1
            ),
            Err(WarError::SelfWar)
        );
        assert_eq!(
            propose_treaty(
                "p",
                "org:a",
                "org:b",
                None,
                TreatyKind::Trade,
                Tick::from_ticks(u64::MAX),
                1
            ),
            Err(WarError::TickOverflow)
        );
    }

    #[test]
    fn breaking_treaties_and_ceasefires() {
        let mut treaty = Treaty {
            id: "t1".to_owned(),
            war_id: None,
            org_a_id: "org:a".to_owned(),
            org_b_id: "org:b".to_owned(),
            kind: TreatyKind::Trade,
            signed_tick: Tick::from_ticks(1),
            broken_tick: None,
            broken_by: None,
        };
        assert_eq!(
            break_treaty(&mut treaty, "org:c", Tick::from_ticks(2)),
            Err(WarError::NotTreatyParty("t1".to_owned()))
        );
        break_treaty(&mut treaty, "org:a", Tick::from_ticks(2)).expect("break");
        assert_eq!(treaty.broken_tick, Some(Tick::from_ticks(2)));
        assert_eq!(treaty.broken_by.as_deref(), Some("org:a"));
        assert_eq!(
            break_treaty(&mut treaty, "org:b", Tick::from_ticks(3)),
            Err(WarError::TreatyBroken("t1".to_owned()))
        );

        // Ceasefire: only a party to an open war can sign.
        let mut war = war();
        war.status = WarStatus::Active;
        assert_eq!(
            sign_ceasefire(&mut war, "c1", "org:z", Tick::from_ticks(10)),
            Err(WarError::NotAWaringParty("war-1".to_owned()))
        );
        let mut ceasefire =
            sign_ceasefire(&mut war, "c1", "org:a", Tick::from_ticks(10)).expect("ceasefire");
        assert_eq!(war.status, WarStatus::Ceasefire);
        assert_eq!(ceasefire.kind, TreatyKind::Ceasefire);
        assert_eq!(ceasefire.war_id.as_deref(), Some("war-1"));
        // No battles during a ceasefire.
        assert_eq!(
            apply_battle_outcome(&mut war, &battle(true), 10, Tick::from_ticks(11)),
            Err(WarError::WarNotActive("war-1".to_owned()))
        );
        // Breaking the ceasefire resumes the war and records the betrayal.
        let mut trade = treaty.clone();
        trade.broken_tick = None;
        trade.broken_by = None;
        assert_eq!(
            break_ceasefire(&mut war, &mut trade, "org:a", Tick::from_ticks(12)),
            Err(WarError::NotACeasefire("t1".to_owned()))
        );
        break_ceasefire(&mut war, &mut ceasefire, "org:b", Tick::from_ticks(12)).expect("resume");
        assert_eq!(war.status, WarStatus::Active);
        assert_eq!(ceasefire.broken_by.as_deref(), Some("org:b"));
        assert_eq!(ceasefire.broken_tick, Some(Tick::from_ticks(12)));

        // End the war: a ceasefire cannot be signed on an ended war.
        end_war(&mut war, WarOutcome::DefenderVictory, Tick::from_ticks(20)).expect("end");
        assert_eq!(
            sign_ceasefire(&mut war, "c2", "org:a", Tick::from_ticks(21)),
            Err(WarError::WarEnded("war-1".to_owned()))
        );
    }
}
