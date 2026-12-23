//! The 11 criminal ranks, their XP thresholds and the permission matrix.

use serde::{Deserialize, Serialize};

/// The criminal ladder from Civilian to Don.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CriminalRank {
    Civilian,
    Associate,
    Runner,
    Enforcer,
    Collector,
    Capo,
    Lieutenant,
    Underboss,
    Consigliere,
    Boss,
    Don,
}

/// Every rank, lowest to highest.
pub const ALL_RANKS: [CriminalRank; 11] = [
    CriminalRank::Civilian,
    CriminalRank::Associate,
    CriminalRank::Runner,
    CriminalRank::Enforcer,
    CriminalRank::Collector,
    CriminalRank::Capo,
    CriminalRank::Lieutenant,
    CriminalRank::Underboss,
    CriminalRank::Consigliere,
    CriminalRank::Boss,
    CriminalRank::Don,
];

/// Total XP needed to hold each rank. Must rise with the rank order.
const RANK_XP: [u64; 11] = [
    0, 250, 900, 2_200, 4_500, 8_000, 13_000, 20_000, 28_000, 38_000, 50_000,
];

/// Actions and opportunities gated by criminal rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Permission {
    StreetCrime,
    UseMarketplace,
    TheftCrime,
    Burglary,
    OwnProperty,
    Extortion,
    Fraud,
    Smuggling,
    HireCrew,
    OwnBusiness,
    IntelligenceOps,
    GroupOperations,
    CreateOrganization,
    Diplomacy,
    InvestInTerritory,
    RunForCouncil,
    DeclareWar,
    HighRiskContracts,
    CorporateCrime,
    BuyMansion,
    RunForMayor,
    CouncilSeat,
}

/// The lowest rank that holds each permission.
const PERMISSION_RANKS: [(Permission, CriminalRank); 22] = [
    (Permission::StreetCrime, CriminalRank::Civilian),
    (Permission::UseMarketplace, CriminalRank::Civilian),
    (Permission::TheftCrime, CriminalRank::Associate),
    (Permission::Burglary, CriminalRank::Associate),
    (Permission::OwnProperty, CriminalRank::Associate),
    (Permission::Extortion, CriminalRank::Runner),
    (Permission::Fraud, CriminalRank::Runner),
    (Permission::Smuggling, CriminalRank::Runner),
    (Permission::HireCrew, CriminalRank::Enforcer),
    (Permission::OwnBusiness, CriminalRank::Enforcer),
    (Permission::IntelligenceOps, CriminalRank::Collector),
    (Permission::GroupOperations, CriminalRank::Collector),
    (Permission::CreateOrganization, CriminalRank::Capo),
    (Permission::Diplomacy, CriminalRank::Capo),
    (Permission::InvestInTerritory, CriminalRank::Capo),
    (Permission::RunForCouncil, CriminalRank::Capo),
    (Permission::DeclareWar, CriminalRank::Lieutenant),
    (Permission::HighRiskContracts, CriminalRank::Lieutenant),
    (Permission::CorporateCrime, CriminalRank::Lieutenant),
    (Permission::BuyMansion, CriminalRank::Boss),
    (Permission::RunForMayor, CriminalRank::Boss),
    (Permission::CouncilSeat, CriminalRank::Don),
];

/// Every permission, in the same order as `PERMISSION_RANKS`.
pub const ALL_PERMISSIONS: [Permission; 22] = [
    Permission::StreetCrime,
    Permission::UseMarketplace,
    Permission::TheftCrime,
    Permission::Burglary,
    Permission::OwnProperty,
    Permission::Extortion,
    Permission::Fraud,
    Permission::Smuggling,
    Permission::HireCrew,
    Permission::OwnBusiness,
    Permission::IntelligenceOps,
    Permission::GroupOperations,
    Permission::CreateOrganization,
    Permission::Diplomacy,
    Permission::InvestInTerritory,
    Permission::RunForCouncil,
    Permission::DeclareWar,
    Permission::HighRiskContracts,
    Permission::CorporateCrime,
    Permission::BuyMansion,
    Permission::RunForMayor,
    Permission::CouncilSeat,
];

impl CriminalRank {
    /// Position on the ladder: Civilian is 0, Don is 10.
    pub const fn index(self) -> u8 {
        match self {
            Self::Civilian => 0,
            Self::Associate => 1,
            Self::Runner => 2,
            Self::Enforcer => 3,
            Self::Collector => 4,
            Self::Capo => 5,
            Self::Lieutenant => 6,
            Self::Underboss => 7,
            Self::Consigliere => 8,
            Self::Boss => 9,
            Self::Don => 10,
        }
    }

    /// Rank from its ladder position.
    pub fn from_index(index: u8) -> Option<Self> {
        ALL_RANKS.get(usize::from(index)).copied()
    }

    /// Stable id used in content files and saves.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Civilian => "civilian",
            Self::Associate => "associate",
            Self::Runner => "runner",
            Self::Enforcer => "enforcer",
            Self::Collector => "collector",
            Self::Capo => "capo",
            Self::Lieutenant => "lieutenant",
            Self::Underboss => "underboss",
            Self::Consigliere => "consigliere",
            Self::Boss => "boss",
            Self::Don => "don",
        }
    }

    /// Total XP needed to hold this rank.
    pub const fn min_xp(self) -> u64 {
        RANK_XP[self.index() as usize]
    }

    /// The next rank up, or `None` for Don.
    pub const fn next(self) -> Option<Self> {
        match self {
            Self::Civilian => Some(Self::Associate),
            Self::Associate => Some(Self::Runner),
            Self::Runner => Some(Self::Enforcer),
            Self::Enforcer => Some(Self::Collector),
            Self::Collector => Some(Self::Capo),
            Self::Capo => Some(Self::Lieutenant),
            Self::Lieutenant => Some(Self::Underboss),
            Self::Underboss => Some(Self::Consigliere),
            Self::Consigliere => Some(Self::Boss),
            Self::Boss => Some(Self::Don),
            Self::Don => None,
        }
    }

    /// The highest rank whose threshold is met by `total_xp`.
    pub fn from_xp(total_xp: u64) -> Self {
        let mut rank = Self::Civilian;
        for candidate in ALL_RANKS {
            if total_xp >= candidate.min_xp() {
                rank = candidate;
            }
        }
        rank
    }

    /// True when this rank is the same as or above `required`.
    pub const fn at_least(self, required: Self) -> bool {
        self.index() >= required.index()
    }
}

impl Permission {
    /// The lowest rank that holds this permission.
    pub fn min_rank(self) -> CriminalRank {
        let mut found = CriminalRank::Don;
        let mut index = 0;
        while index < PERMISSION_RANKS.len() {
            if PERMISSION_RANKS[index].0 == self {
                found = PERMISSION_RANKS[index].1;
            }
            index += 1;
        }
        found
    }
}

/// True when `rank` holds `permission`.
pub fn has_permission(rank: CriminalRank, permission: Permission) -> bool {
    rank.at_least(permission.min_rank())
}

/// Every permission held at `rank`, in `ALL_PERMISSIONS` order.
pub fn permissions_for(rank: CriminalRank) -> Vec<Permission> {
    ALL_PERMISSIONS
        .into_iter()
        .filter(|permission| has_permission(rank, *permission))
        .collect()
}

/// Every permission this rank unlocks that the rank below does not hold.
pub fn permissions_unlocked_at(rank: CriminalRank) -> Vec<Permission> {
    let previous = rank
        .index()
        .checked_sub(1)
        .and_then(CriminalRank::from_index);
    ALL_PERMISSIONS
        .into_iter()
        .filter(|permission| {
            has_permission(rank, *permission)
                && previous.is_none_or(|below| !has_permission(below, *permission))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ladder_has_eleven_ranks_ending_at_don() {
        assert_eq!(ALL_RANKS.len(), 11);
        assert_eq!(ALL_RANKS[0], CriminalRank::Civilian);
        assert_eq!(ALL_RANKS[10], CriminalRank::Don);
        for (index, rank) in ALL_RANKS.into_iter().enumerate() {
            assert_eq!(rank.index() as usize, index);
            assert_eq!(CriminalRank::from_index(index as u8), Some(rank));
        }
        assert_eq!(CriminalRank::from_index(11), None);
    }

    #[test]
    fn xp_thresholds_rise_with_rank() {
        for pair in ALL_RANKS.windows(2) {
            assert!(pair[0].min_xp() < pair[1].min_xp(), "{pair:?}");
        }
        assert_eq!(CriminalRank::Civilian.min_xp(), 0);
        assert_eq!(CriminalRank::Don.min_xp(), 50_000);
    }

    #[test]
    fn rank_from_xp_uses_the_threshold_boundaries() {
        assert_eq!(CriminalRank::from_xp(0), CriminalRank::Civilian);
        assert_eq!(CriminalRank::from_xp(249), CriminalRank::Civilian);
        assert_eq!(CriminalRank::from_xp(250), CriminalRank::Associate);
        assert_eq!(CriminalRank::from_xp(899), CriminalRank::Associate);
        assert_eq!(CriminalRank::from_xp(900), CriminalRank::Runner);
        assert_eq!(CriminalRank::from_xp(49_999), CriminalRank::Boss);
        assert_eq!(CriminalRank::from_xp(50_000), CriminalRank::Don);
        assert_eq!(CriminalRank::from_xp(u64::MAX), CriminalRank::Don);
    }

    #[test]
    fn next_walks_the_ladder_and_stops_at_don() {
        let mut rank = CriminalRank::Civilian;
        let mut steps = 0;
        while let Some(next) = rank.next() {
            assert_eq!(next.index(), rank.index() + 1);
            rank = next;
            steps += 1;
        }
        assert_eq!(steps, 10);
        assert_eq!(rank, CriminalRank::Don);
    }

    #[test]
    fn permission_table_matches_the_design() {
        use Permission::*;
        let expected = [
            (StreetCrime, CriminalRank::Civilian),
            (UseMarketplace, CriminalRank::Civilian),
            (TheftCrime, CriminalRank::Associate),
            (Burglary, CriminalRank::Associate),
            (OwnProperty, CriminalRank::Associate),
            (Extortion, CriminalRank::Runner),
            (Fraud, CriminalRank::Runner),
            (Smuggling, CriminalRank::Runner),
            (HireCrew, CriminalRank::Enforcer),
            (OwnBusiness, CriminalRank::Enforcer),
            (IntelligenceOps, CriminalRank::Collector),
            (GroupOperations, CriminalRank::Collector),
            (CreateOrganization, CriminalRank::Capo),
            (Diplomacy, CriminalRank::Capo),
            (InvestInTerritory, CriminalRank::Capo),
            (RunForCouncil, CriminalRank::Capo),
            (DeclareWar, CriminalRank::Lieutenant),
            (HighRiskContracts, CriminalRank::Lieutenant),
            (CorporateCrime, CriminalRank::Lieutenant),
            (BuyMansion, CriminalRank::Boss),
            (RunForMayor, CriminalRank::Boss),
            (CouncilSeat, CriminalRank::Don),
        ];
        assert_eq!(ALL_PERMISSIONS.len(), expected.len());
        for (permission, rank) in expected {
            assert_eq!(permission.min_rank(), rank, "{permission:?}");
            assert!(
                has_permission(rank, permission),
                "{permission:?} at {rank:?}"
            );
            if let Some(below) = rank
                .index()
                .checked_sub(1)
                .and_then(CriminalRank::from_index)
            {
                assert!(
                    !has_permission(below, permission),
                    "{permission:?} below {rank:?}"
                );
            }
        }
    }

    #[test]
    fn all_permissions_list_covers_every_permission_once() {
        for permission in ALL_PERMISSIONS {
            let count = ALL_PERMISSIONS
                .iter()
                .filter(|other| **other == permission)
                .count();
            assert_eq!(count, 1, "{permission:?}");
            let in_table = PERMISSION_RANKS
                .iter()
                .filter(|(entry, _)| *entry == permission)
                .count();
            assert_eq!(in_table, 1, "{permission:?}");
        }
    }

    #[test]
    fn higher_ranks_never_lose_a_permission() {
        for pair in ALL_RANKS.windows(2) {
            for permission in ALL_PERMISSIONS {
                if has_permission(pair[0], permission) {
                    assert!(
                        has_permission(pair[1], permission),
                        "{permission:?} lost at {:?}",
                        pair[1]
                    );
                }
            }
        }
    }

    #[test]
    fn civilian_and_don_bounds() {
        // Civilian: only street crime and the marketplace.
        let civilian = permissions_for(CriminalRank::Civilian);
        assert_eq!(
            civilian,
            vec![Permission::StreetCrime, Permission::UseMarketplace]
        );
        assert!(!has_permission(
            CriminalRank::Civilian,
            Permission::TheftCrime
        ));

        // Don: everything.
        assert_eq!(
            permissions_for(CriminalRank::Don).len(),
            ALL_PERMISSIONS.len()
        );

        // Unlock lists partition the permissions across the ranks.
        let unlocked: usize = ALL_RANKS
            .into_iter()
            .map(|rank| permissions_unlocked_at(rank).len())
            .sum();
        assert_eq!(unlocked, ALL_PERMISSIONS.len());
        assert!(permissions_unlocked_at(CriminalRank::Don) == vec![Permission::CouncilSeat]);
    }
}
