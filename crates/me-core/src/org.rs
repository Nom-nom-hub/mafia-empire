//! Organization rules: configurable ranks and permissions, treasury postings,
//! promotions and demotions, loyalty and contribution, succession and invites.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ledger::{AccountId, LedgerError, LedgerTransaction, Posting};
use crate::money::MoneyCents;
use crate::time::Tick;

/// Fewest ranks an organization rank template may have (GDD section 10).
pub const MIN_ORG_RANKS: usize = 10;
/// Most ranks an organization rank template may have.
pub const MAX_ORG_RANKS: usize = 20;
/// Starting loyalty of a new member (0..=100).
pub const STARTING_LOYALTY: u32 = 60;
/// Highest loyalty value.
pub const MAX_LOYALTY: u32 = 100;
/// Members at or below this loyalty are wavering.
pub const WAVERING_LOYALTY_MAX: u32 = 30;

/// Organization permissions. The last (Leader) rank always has all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrgPermission {
    Invite,
    Kick,
    TreasuryWithdraw,
    SetSpendLimit,
    ManageAssets,
    DeclareWar,
    Diplomacy,
    EditAnnouncements,
    ManageRoster,
}

impl OrgPermission {
    /// Every organization permission, in a fixed order.
    pub const ALL: [OrgPermission; 9] = [
        Self::Invite,
        Self::Kick,
        Self::TreasuryWithdraw,
        Self::SetSpendLimit,
        Self::ManageAssets,
        Self::DeclareWar,
        Self::Diplomacy,
        Self::EditAnnouncements,
        Self::ManageRoster,
    ];
}

/// One rank of an organization. Ranks are ordered low to high; the last rank
/// is the fixed Leader rank.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrgRank {
    pub id: String,
    pub name: String,
    pub permissions: Vec<OrgPermission>,
    /// Most a member of this rank may withdraw at once (0 = nothing; the
    /// Leader rank has no limit).
    pub spend_limit_cents: i64,
}

/// One member of an organization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub character_id: String,
    pub rank_index: u8,
    pub joined_tick: Tick,
    pub contribution_cents: i64,
    /// 0..=100. Low loyalty drives betrayal risk and leaving.
    pub loyalty: u32,
    pub last_active_tick: Tick,
}

impl Member {
    /// A new member starts at the given rank with starting loyalty.
    pub fn new(character_id: impl Into<String>, rank_index: u8, tick: Tick) -> Self {
        Self {
            character_id: character_id.into(),
            rank_index,
            joined_tick: tick,
            contribution_cents: 0,
            loyalty: STARTING_LOYALTY,
            last_active_tick: tick,
        }
    }
}

/// How reliable a member is, from loyalty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoyaltyState {
    /// Loyal (loyalty above 30).
    Loyal,
    /// Wavering (loyalty 1..=30).
    Wavering,
    /// Disloyal (loyalty 0); the member may leave or betray.
    Disloyal,
}

/// State of an invitation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InviteStatus {
    Pending,
    Accepted,
    Declined,
    Expired,
}

/// An invitation to join an organization at a rank.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invitation {
    pub org_id: String,
    pub character_id: String,
    pub rank_index: u8,
    pub invited_by: String,
    pub created_tick: Tick,
    pub status: InviteStatus,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum OrgError {
    #[error("a rank template needs {MIN_ORG_RANKS}..={MAX_ORG_RANKS} ranks, got {0}")]
    RankCount(usize),
    #[error("rank id at index {0} is empty")]
    EmptyRankId(usize),
    #[error("duplicate rank id '{0}'")]
    DuplicateRankId(String),
    #[error("negative spend limit on rank '{0}'")]
    NegativeSpendLimit(String),
    #[error("rank index {rank} is outside 0..{count}")]
    RankOutOfRange { rank: usize, count: usize },
    #[error("the last rank is the Leader and must carry every permission")]
    LeaderPermissions,
    #[error("member '{0}' was not found")]
    MemberNotFound(String),
    #[error("member '{0}' already exists")]
    AlreadyMember(String),
    #[error("organization permission denied: {0:?}")]
    PermissionDenied(OrgPermission),
    #[error("withdrawal of {requested} cents exceeds the rank spend limit of {limit} cents")]
    SpendLimitExceeded { limit: i64, requested: i64 },
    #[error("amount must be greater than zero")]
    NonPositiveAmount,
    #[error("the Leader rank cannot be invited into, promoted or demoted")]
    LeaderImmutable,
    #[error("an actor cannot manage a member of the same or a higher rank")]
    RankTooHigh,
    #[error("an actor cannot change their own rank")]
    SelfRankChange,
    #[error("the new rank must differ from the current rank")]
    SameRank,
    #[error("'{0}' is not the Leader")]
    NotLeader(String),
    #[error("organization has no member to succeed the leader")]
    NoSuccessor,
    #[error("designated successor '{0}' is not a valid member")]
    SuccessorMissing(String),
    #[error("invitation was already answered")]
    InvitationAnswered,
    #[error("rank index {rank} is not below the actor's rank")]
    InviteRankTooHigh { rank: u8 },
    #[error("tick arithmetic overflow")]
    TickOverflow,
    #[error("contribution arithmetic overflow")]
    ContributionOverflow,
    #[error("ledger error: {0}")]
    Ledger(#[from] LedgerError),
}

/// Validate a rank template: 10..=20 ranks, unique non-empty ids, no negative
/// spend limits, and a Leader rank (the last one) with every permission.
pub fn validate_rank_template(ranks: &[OrgRank]) -> Result<(), OrgError> {
    if !(MIN_ORG_RANKS..=MAX_ORG_RANKS).contains(&ranks.len()) {
        return Err(OrgError::RankCount(ranks.len()));
    }
    let mut seen: Vec<&str> = Vec::with_capacity(ranks.len());
    for (index, rank) in ranks.iter().enumerate() {
        if rank.id.trim().is_empty() {
            return Err(OrgError::EmptyRankId(index));
        }
        if seen.contains(&rank.id.as_str()) {
            return Err(OrgError::DuplicateRankId(rank.id.clone()));
        }
        if rank.spend_limit_cents < 0 {
            return Err(OrgError::NegativeSpendLimit(rank.id.clone()));
        }
        seen.push(&rank.id);
    }
    if let Some(leader) = ranks.last()
        && !OrgPermission::ALL
            .into_iter()
            .all(|permission| leader.permissions.contains(&permission))
    {
        return Err(OrgError::LeaderPermissions);
    }
    Ok(())
}

/// True when `rank_index` is the fixed Leader rank (the last one).
pub fn is_leader_rank(ranks: &[OrgRank], rank_index: u8) -> bool {
    usize::from(rank_index) + 1 == ranks.len()
}

fn check_rank(ranks: &[OrgRank], rank_index: u8) -> Result<(), OrgError> {
    if usize::from(rank_index) >= ranks.len() {
        return Err(OrgError::RankOutOfRange {
            rank: usize::from(rank_index),
            count: ranks.len(),
        });
    }
    Ok(())
}

/// Find a member by character id.
pub fn find_member<'a>(members: &'a [Member], character_id: &str) -> Result<&'a Member, OrgError> {
    members
        .iter()
        .find(|member| member.character_id == character_id)
        .ok_or_else(|| OrgError::MemberNotFound(character_id.to_owned()))
}

/// True when the member holds `permission` at their current rank.
pub fn has_org_permission(ranks: &[OrgRank], member: &Member, permission: OrgPermission) -> bool {
    ranks
        .get(usize::from(member.rank_index))
        .is_some_and(|rank| rank.permissions.contains(&permission))
}

/// Check that `actor_id` may spend `amount` from the treasury.
///
/// The actor needs the TreasuryWithdraw permission. Non-leader ranks may
/// withdraw at most their rank spend limit at once; the Leader has no limit.
pub fn can_spend(
    ranks: &[OrgRank],
    members: &[Member],
    actor_id: &str,
    amount: MoneyCents,
) -> Result<(), OrgError> {
    if amount.cents() <= 0 {
        return Err(OrgError::NonPositiveAmount);
    }
    let actor = find_member(members, actor_id)?;
    if !has_org_permission(ranks, actor, OrgPermission::TreasuryWithdraw) {
        return Err(OrgError::PermissionDenied(OrgPermission::TreasuryWithdraw));
    }
    if is_leader_rank(ranks, actor.rank_index) {
        return Ok(());
    }
    let limit = ranks
        .get(usize::from(actor.rank_index))
        .map(|rank| rank.spend_limit_cents)
        .unwrap_or(0);
    if amount.cents() > limit {
        return Err(OrgError::SpendLimitExceeded {
            limit,
            requested: amount.cents(),
        });
    }
    Ok(())
}

/// Build a treasury deposit: credit the member's account, debit the treasury.
/// The member's contribution counter grows by the amount.
pub fn treasury_deposit(
    tx_id: &str,
    idempotency_key: &str,
    treasury: &AccountId,
    from: &AccountId,
    amount: MoneyCents,
    actor_id: &str,
    members: &mut [Member],
) -> Result<LedgerTransaction, OrgError> {
    if amount.cents() <= 0 {
        return Err(OrgError::NonPositiveAmount);
    }
    let index = members
        .iter()
        .position(|member| member.character_id == actor_id)
        .ok_or_else(|| OrgError::MemberNotFound(actor_id.to_owned()))?;
    let member = &mut members[index];
    member.contribution_cents = member
        .contribution_cents
        .checked_add(amount.cents())
        .ok_or(OrgError::ContributionOverflow)?;
    Ok(LedgerTransaction {
        id: tx_id.to_owned(),
        idempotency_key: idempotency_key.to_owned(),
        postings: vec![
            Posting::credit(from.clone(), amount),
            Posting::debit(treasury.clone(), amount),
        ],
    })
}

/// Build a treasury withdrawal: credit the treasury, debit the receiver.
/// The actor must hold the TreasuryWithdraw permission and stay within the
/// spend limit of their rank.
#[allow(clippy::too_many_arguments)]
pub fn treasury_withdraw(
    tx_id: &str,
    idempotency_key: &str,
    treasury: &AccountId,
    to: &AccountId,
    amount: MoneyCents,
    actor_id: &str,
    ranks: &[OrgRank],
    members: &[Member],
) -> Result<LedgerTransaction, OrgError> {
    can_spend(ranks, members, actor_id, amount)?;
    Ok(LedgerTransaction {
        id: tx_id.to_owned(),
        idempotency_key: idempotency_key.to_owned(),
        postings: vec![
            Posting::credit(treasury.clone(), amount),
            Posting::debit(to.clone(), amount),
        ],
    })
}

fn change_rank(
    ranks: &[OrgRank],
    members: &mut [Member],
    actor_id: &str,
    target_id: &str,
    new_rank: u8,
    promoting: bool,
) -> Result<u8, OrgError> {
    check_rank(ranks, new_rank)?;
    let actor_index = members
        .iter()
        .position(|member| member.character_id == actor_id)
        .ok_or_else(|| OrgError::MemberNotFound(actor_id.to_owned()))?;
    let target_index = members
        .iter()
        .position(|member| member.character_id == target_id)
        .ok_or_else(|| OrgError::MemberNotFound(target_id.to_owned()))?;
    let actor = &members[actor_index];
    let target = &members[target_index];
    if !has_org_permission(ranks, actor, OrgPermission::ManageRoster) {
        return Err(OrgError::PermissionDenied(OrgPermission::ManageRoster));
    }
    if actor_id == target_id {
        return Err(OrgError::SelfRankChange);
    }
    if is_leader_rank(ranks, target.rank_index) {
        return Err(OrgError::LeaderImmutable);
    }
    if new_rank == target.rank_index {
        return Err(OrgError::SameRank);
    }
    if promoting && new_rank < target.rank_index {
        return Err(OrgError::SameRank);
    }
    if !promoting && new_rank > target.rank_index {
        return Err(OrgError::SameRank);
    }
    if new_rank >= actor.rank_index || target.rank_index >= actor.rank_index {
        return Err(OrgError::RankTooHigh);
    }
    members[target_index].rank_index = new_rank;
    Ok(new_rank)
}

/// Promote a member to a higher rank (never into Leader, never above the actor).
pub fn promote(
    ranks: &[OrgRank],
    members: &mut [Member],
    actor_id: &str,
    target_id: &str,
    new_rank: u8,
) -> Result<u8, OrgError> {
    check_rank(ranks, new_rank)?;
    if is_leader_rank(ranks, new_rank) {
        return Err(OrgError::LeaderImmutable);
    }
    change_rank(ranks, members, actor_id, target_id, new_rank, true)
}

/// Demote a member to a lower rank. The Leader rank cannot be demoted.
pub fn demote(
    ranks: &[OrgRank],
    members: &mut [Member],
    actor_id: &str,
    target_id: &str,
    new_rank: u8,
) -> Result<u8, OrgError> {
    change_rank(ranks, members, actor_id, target_id, new_rank, false)
}

/// Add a cash contribution to a member.
pub fn add_contribution(member: &mut Member, amount: MoneyCents) -> Result<(), OrgError> {
    if amount.cents() <= 0 {
        return Err(OrgError::NonPositiveAmount);
    }
    member.contribution_cents = member
        .contribution_cents
        .checked_add(amount.cents())
        .ok_or(OrgError::ContributionOverflow)?;
    Ok(())
}

/// Change loyalty by a signed delta, clamped to 0..=100.
pub fn adjust_loyalty(member: &mut Member, delta: i32) -> u32 {
    let next = i64::from(member.loyalty.min(MAX_LOYALTY)) + i64::from(delta);
    member.loyalty = u32::try_from(next.clamp(0, i64::from(MAX_LOYALTY))).unwrap_or(0);
    member.loyalty
}

/// Payday effect on loyalty and contribution.
///
/// Full pay: +3 loyalty. Partial pay: -8. No pay: -15. Paid money always
/// counts as contribution.
pub fn apply_payday(
    member: &mut Member,
    paid: MoneyCents,
    expected: MoneyCents,
) -> Result<u32, OrgError> {
    if expected.cents() <= 0 || paid.cents() < 0 {
        return Err(OrgError::NonPositiveAmount);
    }
    let delta = if paid.cents() >= expected.cents() {
        3
    } else if paid.cents() == 0 {
        -15
    } else {
        -8
    };
    if paid.cents() > 0 {
        add_contribution(member, paid)?;
    }
    Ok(adjust_loyalty(member, delta))
}

/// Loyalty band of a member.
pub fn loyalty_state(loyalty: u32) -> LoyaltyState {
    if loyalty == 0 {
        LoyaltyState::Disloyal
    } else if loyalty <= WAVERING_LOYALTY_MAX {
        LoyaltyState::Wavering
    } else {
        LoyaltyState::Loyal
    }
}

/// Chance in basis points that a member betrays the organization.
///
/// 0 at loyalty 50 or above; rises by 20 bps per loyalty point below 50,
/// up to 1000 bps (10%) at loyalty 0.
pub fn betrayal_risk_bps(member: &Member) -> u32 {
    let loyalty = member.loyalty.min(MAX_LOYALTY);
    if loyalty >= 50 {
        0
    } else {
        (50 - loyalty) * 20
    }
}

/// Pick the next leader when the leader leaves.
///
/// A designated successor who is a valid member takes over. Without one, the
/// highest-ranking member below Leader wins; ties go to the earliest joined
/// tick, then to the alphabetically first character id. The leader is never
/// picked again, and a missing roster is an error.
pub fn successor_on_departure(
    ranks: &[OrgRank],
    members: &[Member],
    leader_id: &str,
    designated: Option<&str>,
) -> Result<String, OrgError> {
    validate_rank_template(ranks)?;
    let leader = find_member(members, leader_id)?;
    if !is_leader_rank(ranks, leader.rank_index) {
        return Err(OrgError::NotLeader(leader_id.to_owned()));
    }
    if let Some(designated_id) = designated {
        let valid = members.iter().any(|member| {
            member.character_id == designated_id
                && member.character_id != leader_id
                && !is_leader_rank(ranks, member.rank_index)
        });
        return if valid {
            Ok(designated_id.to_owned())
        } else {
            Err(OrgError::SuccessorMissing(designated_id.to_owned()))
        };
    }
    let mut candidates: Vec<&Member> = members
        .iter()
        .filter(|member| !is_leader_rank(ranks, member.rank_index))
        .collect();
    candidates.sort_by(|a, b| {
        b.rank_index
            .cmp(&a.rank_index)
            .then(a.joined_tick.ticks().cmp(&b.joined_tick.ticks()))
            .then(a.character_id.cmp(&b.character_id))
    });
    candidates
        .first()
        .map(|member| member.character_id.clone())
        .ok_or(OrgError::NoSuccessor)
}

/// Invite a character to join at `rank_index`.
///
/// The actor needs the Invite permission and may only invite below their own
/// rank. The target must not be a member already and the Leader rank cannot
/// be offered.
pub fn invite(
    org_id: &str,
    ranks: &[OrgRank],
    members: &[Member],
    actor_id: &str,
    target_id: &str,
    rank_index: u8,
    tick: Tick,
) -> Result<Invitation, OrgError> {
    check_rank(ranks, rank_index)?;
    if is_leader_rank(ranks, rank_index) {
        return Err(OrgError::LeaderImmutable);
    }
    let actor = find_member(members, actor_id)?;
    if !has_org_permission(ranks, actor, OrgPermission::Invite) {
        return Err(OrgError::PermissionDenied(OrgPermission::Invite));
    }
    if actors_rank_not_above(actor, rank_index) {
        return Err(OrgError::InviteRankTooHigh { rank: rank_index });
    }
    if members
        .iter()
        .any(|member| member.character_id == target_id)
    {
        return Err(OrgError::AlreadyMember(target_id.to_owned()));
    }
    Ok(Invitation {
        org_id: org_id.to_owned(),
        character_id: target_id.to_owned(),
        rank_index,
        invited_by: actor_id.to_owned(),
        created_tick: tick,
        status: InviteStatus::Pending,
    })
}

fn actors_rank_not_above(actor: &Member, rank_index: u8) -> bool {
    rank_index >= actor.rank_index
}

/// Accept a pending invitation and add the new member.
pub fn accept_invitation(
    invitation: &mut Invitation,
    ranks: &[OrgRank],
    members: &mut Vec<Member>,
    tick: Tick,
) -> Result<(), OrgError> {
    if invitation.status != InviteStatus::Pending {
        return Err(OrgError::InvitationAnswered);
    }
    check_rank(ranks, invitation.rank_index)?;
    if is_leader_rank(ranks, invitation.rank_index) {
        return Err(OrgError::LeaderImmutable);
    }
    if members
        .iter()
        .any(|member| member.character_id == invitation.character_id)
    {
        return Err(OrgError::AlreadyMember(invitation.character_id.clone()));
    }
    members.push(Member::new(
        invitation.character_id.clone(),
        invitation.rank_index,
        tick,
    ));
    invitation.status = InviteStatus::Accepted;
    Ok(())
}

/// Decline a pending invitation.
pub fn decline_invitation(invitation: &mut Invitation) -> Result<(), OrgError> {
    if invitation.status != InviteStatus::Pending {
        return Err(OrgError::InvitationAnswered);
    }
    invitation.status = InviteStatus::Declined;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::Ledger;

    fn sample_ranks() -> Vec<OrgRank> {
        use OrgPermission::*;
        let table: [(&str, &str, &[OrgPermission], i64); 10] = [
            ("associate", "Associate", &[Invite], 0),
            ("runner", "Runner", &[Invite, ManageRoster], 0),
            ("enforcer", "Enforcer", &[Invite, Kick, ManageRoster], 0),
            (
                "collector",
                "Collector",
                &[Invite, Kick, ManageRoster, ManageAssets],
                0,
            ),
            (
                "capo",
                "Capo",
                &[Invite, Kick, ManageRoster, ManageAssets, EditAnnouncements],
                100_000,
            ),
            (
                "lieutenant",
                "Lieutenant",
                &[
                    Invite,
                    Kick,
                    ManageRoster,
                    ManageAssets,
                    EditAnnouncements,
                    TreasuryWithdraw,
                ],
                250_000,
            ),
            (
                "underboss",
                "Underboss",
                &[
                    Invite,
                    Kick,
                    ManageRoster,
                    ManageAssets,
                    EditAnnouncements,
                    TreasuryWithdraw,
                    SetSpendLimit,
                ],
                500_000,
            ),
            (
                "consigliere",
                "Consigliere",
                &[
                    Invite,
                    Kick,
                    ManageRoster,
                    ManageAssets,
                    EditAnnouncements,
                    TreasuryWithdraw,
                    SetSpendLimit,
                    Diplomacy,
                ],
                500_000,
            ),
            (
                "boss",
                "Boss",
                &[
                    Invite,
                    Kick,
                    ManageRoster,
                    ManageAssets,
                    EditAnnouncements,
                    TreasuryWithdraw,
                    SetSpendLimit,
                    Diplomacy,
                    DeclareWar,
                ],
                1_000_000,
            ),
            ("leader", "Leader", &OrgPermission::ALL, 0),
        ];
        table
            .into_iter()
            .map(|(id, name, permissions, limit)| OrgRank {
                id: id.to_owned(),
                name: name.to_owned(),
                permissions: permissions.to_vec(),
                spend_limit_cents: limit,
            })
            .collect()
    }

    fn sample_members() -> Vec<Member> {
        let mut leader = Member::new("leader", 9, Tick::from_ticks(0));
        leader.loyalty = 100;
        vec![
            leader,
            Member::new("boss", 8, Tick::from_ticks(1)),
            Member::new("capo", 4, Tick::from_ticks(2)),
            Member::new("associate", 0, Tick::from_ticks(3)),
        ]
    }

    #[test]
    fn rank_template_validation() {
        let ranks = sample_ranks();
        assert_eq!(validate_rank_template(&ranks), Ok(()));

        let mut bad = ranks.clone();
        bad.pop();
        assert_eq!(validate_rank_template(&bad), Err(OrgError::RankCount(9)));

        let mut bad = ranks.clone();
        bad[1].id = bad[0].id.clone();
        assert_eq!(
            validate_rank_template(&bad),
            Err(OrgError::DuplicateRankId("associate".to_owned()))
        );

        let mut bad = ranks.clone();
        bad[0].id = String::new();
        assert_eq!(validate_rank_template(&bad), Err(OrgError::EmptyRankId(0)));

        let mut bad = ranks.clone();
        bad[2].spend_limit_cents = -1;
        assert_eq!(
            validate_rank_template(&bad),
            Err(OrgError::NegativeSpendLimit("enforcer".to_owned()))
        );

        let mut bad = ranks.clone();
        bad[9]
            .permissions
            .retain(|p| *p != OrgPermission::DeclareWar);
        assert_eq!(
            validate_rank_template(&bad),
            Err(OrgError::LeaderPermissions)
        );
    }

    #[test]
    fn permissions_and_leader_rank() {
        let ranks = sample_ranks();
        let members = sample_members();
        assert!(is_leader_rank(&ranks, 9));
        assert!(!is_leader_rank(&ranks, 8));

        let leader = find_member(&members, "leader").expect("leader");
        let associate = find_member(&members, "associate").expect("associate");
        assert!(
            OrgPermission::ALL
                .into_iter()
                .all(|p| has_org_permission(&ranks, leader, p))
        );
        assert!(has_org_permission(&ranks, associate, OrgPermission::Invite));
        assert!(!has_org_permission(
            &ranks,
            associate,
            OrgPermission::ManageRoster
        ));
        assert_eq!(
            find_member(&members, "ghost"),
            Err(OrgError::MemberNotFound("ghost".to_owned()))
        );
    }

    #[test]
    fn treasury_deposit_posts_to_the_ledger_and_tracks_contribution() {
        let mut members = sample_members();
        let mut ledger = Ledger::new();
        ledger.open_account("org:treasury", 0).expect("treasury");
        ledger.open_account("source:mint", i64::MAX).expect("mint");
        ledger.open_account("wallet:capo", 0).expect("wallet");
        ledger
            .transfer(
                "tx-mint",
                "key-mint",
                "source:mint",
                "wallet:capo",
                MoneyCents::from_cents(1_000_000),
            )
            .expect("mint");

        let treasury = AccountId::from("org:treasury");
        let wallet = AccountId::from("wallet:capo");
        let deposit = treasury_deposit(
            "tx-dep",
            "key-dep",
            &treasury,
            &wallet,
            MoneyCents::from_cents(400_000),
            "capo",
            &mut members,
        )
        .expect("deposit");
        ledger.post(&deposit).expect("post deposit");

        assert_eq!(
            ledger.balance(&treasury),
            Ok(MoneyCents::from_cents(400_000))
        );
        assert_eq!(ledger.balance(&wallet), Ok(MoneyCents::from_cents(600_000)));
        assert_eq!(ledger.total_balance_cents(), 0);
        assert_eq!(
            find_member(&members, "capo")
                .expect("capo")
                .contribution_cents,
            400_000
        );
        assert_eq!(
            find_member(&members, "associate")
                .expect("associate")
                .contribution_cents,
            0
        );

        // Zero or negative deposits are rejected.
        assert_eq!(
            treasury_deposit(
                "tx-zero",
                "key-zero",
                &treasury,
                &wallet,
                MoneyCents::ZERO,
                "capo",
                &mut members
            ),
            Err(OrgError::NonPositiveAmount)
        );
        assert_eq!(
            treasury_deposit(
                "tx-ghost",
                "key-ghost",
                &treasury,
                &wallet,
                MoneyCents::from_cents(10),
                "ghost",
                &mut members
            ),
            Err(OrgError::MemberNotFound("ghost".to_owned()))
        );
    }

    #[test]
    fn treasury_withdraw_enforces_permission_and_spend_limit() {
        let ranks = sample_ranks();
        let members = sample_members();
        let treasury = AccountId::from("org:treasury");
        let to = AccountId::from("wallet:boss");

        // Capo has no TreasuryWithdraw permission.
        assert_eq!(
            treasury_withdraw(
                "t",
                "k",
                &treasury,
                &to,
                MoneyCents::from_cents(1_000),
                "capo",
                &ranks,
                &members
            ),
            Err(OrgError::PermissionDenied(OrgPermission::TreasuryWithdraw))
        );
        // Associate has no limit and no permission.
        assert_eq!(
            can_spend(&ranks, &members, "associate", MoneyCents::from_cents(1)),
            Err(OrgError::PermissionDenied(OrgPermission::TreasuryWithdraw))
        );
        // A member who is not in the roster is reported as missing.
        assert_eq!(
            can_spend(&ranks, &members, "lieutenant", MoneyCents::from_cents(1)),
            Err(OrgError::MemberNotFound("lieutenant".to_owned()))
        );
        // Boss may withdraw up to 1,000,000 cents at once.
        assert_eq!(
            can_spend(&ranks, &members, "boss", MoneyCents::from_cents(1_000_001)),
            Err(OrgError::SpendLimitExceeded {
                limit: 1_000_000,
                requested: 1_000_001
            })
        );
        let tx = treasury_withdraw(
            "tx-wd",
            "key-wd",
            &treasury,
            &to,
            MoneyCents::from_cents(1_000_000),
            "boss",
            &ranks,
            &members,
        )
        .expect("within limit");
        assert_eq!(tx.postings.len(), 2);
        // Leader has no limit.
        assert!(
            can_spend(
                &ranks,
                &members,
                "leader",
                MoneyCents::from_cents(500_000_000)
            )
            .is_ok()
        );
        assert_eq!(
            can_spend(&ranks, &members, "leader", MoneyCents::ZERO),
            Err(OrgError::NonPositiveAmount)
        );
    }

    #[test]
    fn withdrawals_move_money_through_the_ledger() {
        let ranks = sample_ranks();
        let members = sample_members();
        let mut ledger = Ledger::new();
        ledger.open_account("org:treasury", 0).expect("treasury");
        ledger.open_account("wallet:boss", 0).expect("wallet");
        ledger.open_account("source:dues", i64::MAX).expect("dues");
        ledger
            .transfer(
                "tx-dues",
                "key-dues",
                "source:dues",
                "org:treasury",
                MoneyCents::from_cents(600_000),
            )
            .expect("dues");

        let tx = treasury_withdraw(
            "tx-wd",
            "key-wd",
            &AccountId::from("org:treasury"),
            &AccountId::from("wallet:boss"),
            MoneyCents::from_cents(150_000),
            "boss",
            &ranks,
            &members,
        )
        .expect("withdraw");
        ledger.post(&tx).expect("post");

        assert_eq!(
            ledger.balance(&AccountId::from("org:treasury")),
            Ok(MoneyCents::from_cents(450_000))
        );
        assert_eq!(
            ledger.balance(&AccountId::from("wallet:boss")),
            Ok(MoneyCents::from_cents(150_000))
        );
        assert_eq!(ledger.total_balance_cents(), 0);
    }

    #[test]
    fn promotion_and_demotion_rules() {
        let ranks = sample_ranks();
        let mut members = sample_members();

        // Leader promotes associate to enforcer (index 2).
        assert_eq!(
            promote(&ranks, &mut members, "leader", "associate", 2),
            Ok(2)
        );
        assert_eq!(
            find_member(&members, "associate")
                .expect("associate")
                .rank_index,
            2
        );
        // Leader demotes the enforcer back to runner.
        assert_eq!(
            demote(&ranks, &mut members, "leader", "associate", 1),
            Ok(1)
        );

        // Cannot promote into the Leader rank.
        assert_eq!(
            promote(&ranks, &mut members, "leader", "boss", 9),
            Err(OrgError::LeaderImmutable)
        );
        // The Leader rank can never be demoted, even by a Boss.
        assert_eq!(
            demote(&ranks, &mut members, "boss", "leader", 0),
            Err(OrgError::LeaderImmutable)
        );
        // Self change is refused.
        assert_eq!(
            promote(&ranks, &mut members, "leader", "leader", 8),
            Err(OrgError::SelfRankChange)
        );
        // No change is refused.
        assert_eq!(
            promote(&ranks, &mut members, "leader", "associate", 1),
            Err(OrgError::SameRank)
        );
        // Wrong direction is refused.
        assert_eq!(
            promote(&ranks, &mut members, "leader", "associate", 0),
            Err(OrgError::SameRank)
        );
        assert_eq!(
            demote(&ranks, &mut members, "leader", "associate", 4),
            Err(OrgError::SameRank)
        );
        // Rank too high for the actor: boss cannot promote capo to boss, and
        // an associate cannot demote a capo who outranks them.
        assert_eq!(
            promote(&ranks, &mut members, "boss", "capo", 8),
            Err(OrgError::RankTooHigh)
        );
        assert_eq!(
            demote(&ranks, &mut members, "associate", "capo", 0),
            Err(OrgError::RankTooHigh)
        );
        // Out-of-range rank.
        assert_eq!(
            promote(&ranks, &mut members, "leader", "associate", 99),
            Err(OrgError::RankOutOfRange {
                rank: 99,
                count: 10
            })
        );
        // Unknown member.
        assert_eq!(
            promote(&ranks, &mut members, "leader", "ghost", 2),
            Err(OrgError::MemberNotFound("ghost".to_owned()))
        );
    }

    #[test]
    fn payday_controls_loyalty_and_contribution() {
        let mut member = Member::new("m", 3, Tick::from_ticks(0));
        assert_eq!(member.loyalty, STARTING_LOYALTY);
        let expected = MoneyCents::from_cents(10_000);

        assert_eq!(apply_payday(&mut member, expected, expected), Ok(63));
        assert_eq!(member.contribution_cents, 10_000);

        assert_eq!(
            apply_payday(&mut member, MoneyCents::from_cents(5_000), expected),
            Ok(55)
        );
        assert_eq!(member.contribution_cents, 15_000);

        assert_eq!(
            apply_payday(&mut member, MoneyCents::ZERO, expected),
            Ok(40)
        );
        assert_eq!(member.contribution_cents, 15_000);

        // Loyalty clamps at 0 and 100.
        for _ in 0..20 {
            apply_payday(&mut member, MoneyCents::ZERO, expected).expect("payday");
        }
        assert_eq!(member.loyalty, 0);
        assert_eq!(loyalty_state(member.loyalty), LoyaltyState::Disloyal);
        assert_eq!(betrayal_risk_bps(&member), 1_000);
        for _ in 0..10 {
            apply_payday(&mut member, expected, expected).expect("payday");
        }
        assert_eq!(member.loyalty, 30);
        assert_eq!(loyalty_state(member.loyalty), LoyaltyState::Wavering);
        assert_eq!(betrayal_risk_bps(&member), 400);

        // Guard rails.
        assert_eq!(
            apply_payday(&mut member, MoneyCents::from_cents(-1), expected),
            Err(OrgError::NonPositiveAmount)
        );
        assert_eq!(
            apply_payday(&mut member, expected, MoneyCents::ZERO),
            Err(OrgError::NonPositiveAmount)
        );
        assert_eq!(
            add_contribution(&mut member, MoneyCents::ZERO),
            Err(OrgError::NonPositiveAmount)
        );
    }

    #[test]
    fn loyalty_bands_and_betrayal_risk() {
        assert_eq!(loyalty_state(100), LoyaltyState::Loyal);
        assert_eq!(loyalty_state(31), LoyaltyState::Loyal);
        assert_eq!(loyalty_state(30), LoyaltyState::Wavering);
        assert_eq!(loyalty_state(1), LoyaltyState::Wavering);
        assert_eq!(loyalty_state(0), LoyaltyState::Disloyal);

        let mut member = Member::new("m", 0, Tick::from_ticks(0));
        member.loyalty = 50;
        assert_eq!(betrayal_risk_bps(&member), 0);
        member.loyalty = 49;
        assert_eq!(betrayal_risk_bps(&member), 20);
        member.loyalty = 0;
        assert_eq!(betrayal_risk_bps(&member), 1_000);
        member.loyalty = 500;
        assert_eq!(betrayal_risk_bps(&member), 0);

        member.loyalty = 5;
        assert_eq!(adjust_loyalty(&mut member, -10), 0);
        assert_eq!(adjust_loyalty(&mut member, 500), 100);
    }

    #[test]
    fn succession_uses_designated_then_highest_rank_with_tie_breaks() {
        let ranks = sample_ranks();
        let mut members = sample_members();

        // Designated successor wins.
        assert_eq!(
            successor_on_departure(&ranks, &members, "leader", Some("capo")),
            Ok("capo".to_owned())
        );
        // Missing or invalid designation is an error, not a silent fallback.
        assert_eq!(
            successor_on_departure(&ranks, &members, "leader", Some("ghost")),
            Err(OrgError::SuccessorMissing("ghost".to_owned()))
        );
        assert_eq!(
            successor_on_departure(&ranks, &members, "leader", Some("leader")),
            Err(OrgError::SuccessorMissing("leader".to_owned()))
        );
        // Without a designation the highest rank below Leader takes over.
        assert_eq!(
            successor_on_departure(&ranks, &members, "leader", None),
            Ok("boss".to_owned())
        );
        // Only the leader is not a leader.
        assert_eq!(
            successor_on_departure(&ranks, &members, "boss", None),
            Err(OrgError::NotLeader("boss".to_owned()))
        );

        // Two members at the same rank: earliest joined tick wins.
        members.push(Member::new("boss2", 8, Tick::from_ticks(5)));
        assert_eq!(
            successor_on_departure(&ranks, &members, "leader", None),
            Ok("boss".to_owned())
        );
        // Earlier joined tick wins even against a later alphabetical id.
        members.push(Member::new("boss0", 8, Tick::from_ticks(0)));
        assert_eq!(
            successor_on_departure(&ranks, &members, "leader", None),
            Ok("boss0".to_owned())
        );

        // A roster with only the leader has no successor.
        let only_leader = vec![members[0].clone()];
        assert_eq!(
            successor_on_departure(&ranks, &only_leader, "leader", None),
            Err(OrgError::NoSuccessor)
        );
    }

    #[test]
    fn invitations_follow_rank_and_membership_rules() {
        let ranks = sample_ranks();
        let mut members = sample_members();
        let tick = Tick::from_ticks(50);

        // Boss (rank 8) invites a new face at Associate (0).
        let mut invitation =
            invite("org:1", &ranks, &members, "boss", "newbie", 0, tick).expect("invitation");
        assert_eq!(invitation.status, InviteStatus::Pending);
        accept_invitation(&mut invitation, &ranks, &mut members, Tick::from_ticks(60))
            .expect("accept");
        let joined = find_member(&members, "newbie").expect("newbie");
        assert_eq!(joined.rank_index, 0);
        assert_eq!(joined.joined_tick, Tick::from_ticks(60));
        assert_eq!(invitation.status, InviteStatus::Accepted);
        assert_eq!(
            accept_invitation(&mut invitation, &ranks, &mut members, Tick::from_ticks(61)),
            Err(OrgError::InvitationAnswered)
        );

        // Existing member cannot be invited again.
        assert_eq!(
            invite("org:1", &ranks, &members, "boss", "capo", 0, tick),
            Err(OrgError::AlreadyMember("capo".to_owned()))
        );
        // Cannot invite at or above your own rank.
        assert_eq!(
            invite("org:1", &ranks, &members, "boss", "x", 8, tick),
            Err(OrgError::InviteRankTooHigh { rank: 8 })
        );
        // Cannot invite into the Leader rank.
        assert_eq!(
            invite("org:1", &ranks, &members, "leader", "x", 9, tick),
            Err(OrgError::LeaderImmutable)
        );
        // Associate holds Invite but cannot invite anyone (rank 0).
        assert_eq!(
            invite("org:1", &ranks, &members, "associate", "x", 0, tick),
            Err(OrgError::InviteRankTooHigh { rank: 0 })
        );

        // Decline works once.
        let mut second =
            invite("org:1", &ranks, &members, "boss", "other", 1, tick).expect("invitation");
        decline_invitation(&mut second).expect("decline");
        assert_eq!(second.status, InviteStatus::Declined);
        assert_eq!(
            decline_invitation(&mut second),
            Err(OrgError::InvitationAnswered)
        );
    }
}
