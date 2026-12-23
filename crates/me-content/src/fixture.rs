//! The seed content pack. Phase 8 makes businesses, districts and properties
//! the full authored catalogue (`catalogue.rs`); the other kind lists stay
//! small until their own content phase.

use me_core::{Attribute, CriminalRank};

use crate::kinds::*;
use crate::{CONTENT_FORMAT_VERSION, ContentCounts, ContentManifest, RULES_VERSION};

/// Content version of the seed pack.
pub const SEED_CONTENT_VERSION: &str = "0.2.0";

/// Build the seed pack. It passes `validate_pack` with zero issues.
pub fn seed_pack() -> ContentPack {
    let mut pack = ContentPack {
        manifest: ContentManifest {
            format_version: CONTENT_FORMAT_VERSION,
            content_version: SEED_CONTENT_VERSION.to_owned(),
            rules_version: RULES_VERSION,
            counts: ContentCounts::default(),
        },
        cities: vec![CityDef {
            id: "vesper_bay".to_owned(),
            name: "Vesper Bay".to_owned(),
            description: "Port city of docks, customs houses and trade routes.".to_owned(),
        }],
        districts: crate::catalogue::districts(),
        crimes: vec![
            CrimeDef {
                id: "pickpocket".to_owned(),
                name: "Pickpocket".to_owned(),
                description: "Lift a wallet from a distracted mark in a crowd.".to_owned(),
                category: CrimeCategory::StreetCrime,
                tier: 1,
                primary_attribute: Attribute::Streetwise,
                secondary_attribute: Some(Attribute::Agility),
                difficulty: 20,
                base_success_bps: 7_500,
                energy_cost: 2,
                cash_cost_cents: 0,
                duration_ticks: 1,
                cooldown_ticks: 0,
                min_crew: 0,
                max_crew: 0,
                reward_cash_min_cents: 500,
                reward_cash_max_cents: 2_500,
                reward_xp: 10,
                heat_gain: 5,
                evidence_points: 2,
                arrest_chance_bps: 500,
                district_types: vec![
                    DistrictType::Downtown,
                    DistrictType::Docks,
                    DistrictType::Nightlife,
                ],
                required_skill: None,
                flags: CrimeFlags {
                    loud: false,
                    quiet: true,
                    violent: false,
                    digital: false,
                },
            },
            CrimeDef {
                id: "dock_shakedown".to_owned(),
                name: "Dock Shakedown".to_owned(),
                description: "Convince dock crews to pay for protection.".to_owned(),
                category: CrimeCategory::Extortion,
                tier: 2,
                primary_attribute: Attribute::Charisma,
                secondary_attribute: Some(Attribute::Nerve),
                difficulty: 35,
                base_success_bps: 5_500,
                energy_cost: 4,
                cash_cost_cents: 0,
                duration_ticks: 2,
                cooldown_ticks: 60,
                min_crew: 1,
                max_crew: 3,
                reward_cash_min_cents: 5_000,
                reward_cash_max_cents: 20_000,
                reward_xp: 40,
                heat_gain: 15,
                evidence_points: 5,
                arrest_chance_bps: 900,
                district_types: vec![DistrictType::Docks, DistrictType::Industrial],
                required_skill: Some("intimidation".to_owned()),
                flags: CrimeFlags {
                    loud: false,
                    quiet: false,
                    violent: true,
                    digital: false,
                },
            },
            CrimeDef {
                id: "wire_transfer_scam".to_owned(),
                name: "Wire Transfer Scam".to_owned(),
                description: "Spoof an invoice and walk the payment through three banks."
                    .to_owned(),
                category: CrimeCategory::Fraud,
                tier: 3,
                primary_attribute: Attribute::Intellect,
                secondary_attribute: Some(Attribute::Cunning),
                difficulty: 55,
                base_success_bps: 4_200,
                energy_cost: 6,
                cash_cost_cents: 50_000,
                duration_ticks: 3,
                cooldown_ticks: 120,
                min_crew: 0,
                max_crew: 2,
                reward_cash_min_cents: 100_000,
                reward_cash_max_cents: 400_000,
                reward_xp: 120,
                heat_gain: 25,
                evidence_points: 10,
                arrest_chance_bps: 1_500,
                district_types: Vec::new(),
                required_skill: None,
                flags: CrimeFlags {
                    loud: false,
                    quiet: true,
                    violent: false,
                    digital: true,
                },
            },
        ],
        businesses: crate::catalogue::businesses(),
        properties: crate::catalogue::properties(),
        items: vec![
            ItemDef {
                id: "crowbar".to_owned(),
                name: "Crowbar".to_owned(),
                description: "Forces a door or a crate with a little more confidence.".to_owned(),
                kind: ItemKind::Tool,
                slot: Some(EquipmentSlot::Tool),
                value_cents: 2_500,
                stackable: false,
                crime_bonus_bps: 300,
                heat_reduction_bps: 0,
                min_rank: CriminalRank::Civilian,
            },
            ItemDef {
                id: "kevlar_vest".to_owned(),
                name: "Kevlar Vest".to_owned(),
                description: "Stops the blade or round that would have ended the job early."
                    .to_owned(),
                kind: ItemKind::Armor,
                slot: Some(EquipmentSlot::Armor),
                value_cents: 45_000,
                stackable: false,
                crime_bonus_bps: 0,
                heat_reduction_bps: 0,
                min_rank: CriminalRank::Associate,
            },
        ],
        vehicles: vec![VehicleDef {
            id: "panel_van".to_owned(),
            name: "Panel Van".to_owned(),
            description: "Plain, roomy and forgettable. The workhorse of a crew.".to_owned(),
            class: VehicleClass::Van,
            min_rank: CriminalRank::Runner,
            price_cents: 2_500_000,
            speed: 55,
            cargo: 70,
            armor: 30,
            stealth: 45,
            crew_capacity: 4,
            upkeep_cents_per_day: 8_000,
            registration_risk_bps: 1_500,
        }],
        skills: vec![
            SkillDef {
                id: "intimidation".to_owned(),
                name: "Intimidation".to_owned(),
                description: "A harder stare and a shorter conversation.".to_owned(),
                tree: SkillTree::Muscle,
                unlock_rank: CriminalRank::Civilian,
                max_rank: 5,
                bonus_bps_per_rank: 200,
            },
            SkillDef {
                id: "lockpicking".to_owned(),
                name: "Lockpicking".to_owned(),
                description: "Locks are only a delay if you know the right tools.".to_owned(),
                tree: SkillTree::Shadow,
                unlock_rank: CriminalRank::Civilian,
                max_rank: 5,
                bonus_bps_per_rank: 250,
            },
        ],
        achievements: vec![
            AchievementDef {
                id: "first_score".to_owned(),
                name: "First Score".to_owned(),
                description: "Complete your first crime operation.".to_owned(),
                category: AchievementCategory::Crime,
                metric: "crimes_completed".to_owned(),
                target: 1,
                reward_xp: 25,
                reward_cents: 0,
            },
            AchievementDef {
                id: "made_man".to_owned(),
                name: "Made Man".to_owned(),
                description: "Reach the rank of Capo.".to_owned(),
                category: AchievementCategory::Empire,
                metric: "rank_index".to_owned(),
                target: 5,
                reward_xp: 200,
                reward_cents: 0,
            },
        ],
        events: vec![
            EventDef {
                id: "port_strike".to_owned(),
                name: "Port Strike".to_owned(),
                description: "Dock workers walk out; docks grow restless and cargo sits still."
                    .to_owned(),
                scope: EventScope::City,
                weight: 20,
                cooldown_ticks: 20_160,
                duration_ticks: 1_440,
                unrest_delta_bps: 500,
                heat_delta: 0,
                cash_delta_bps: 0,
            },
            EventDef {
                id: "market_jolt".to_owned(),
                name: "Market Jolt".to_owned(),
                description: "A sudden price shock across every market in the world.".to_owned(),
                scope: EventScope::World,
                weight: 10,
                cooldown_ticks: 10_080,
                duration_ticks: 720,
                unrest_delta_bps: -200,
                heat_delta: 0,
                cash_delta_bps: -300,
            },
        ],
        org_rank_templates: vec![OrgRankTemplateDef {
            id: "classic_family".to_owned(),
            name: "Classic Family".to_owned(),
            description: "Ten ranks from Associate to a fixed Leader.".to_owned(),
            ranks: seed_org_ranks(),
        }],
        ai_org_templates: vec![
            AiOrgTemplateDef {
                id: "vesper_dockers".to_owned(),
                name: "Vesper Dockers".to_owned(),
                description: "Old dock hands who protect their waterfront and count every crate."
                    .to_owned(),
                temperament: RivalTemperament::Cautious,
                crest_color: "#b22234".to_owned(),
                home_city: "vesper_bay".to_owned(),
                starting_cash_cents: 18_000_000,
                preferred_district_type: DistrictType::Docks,
                preferred_industries: vec![Industry::Logistics, Industry::Contraband],
            },
            AiOrgTemplateDef {
                id: "crimson_court".to_owned(),
                name: "Crimson Court".to_owned(),
                description: "Loud, fast and always ready to take the next block before dawn."
                    .to_owned(),
                temperament: RivalTemperament::Aggressive,
                crest_color: "#d2a548".to_owned(),
                home_city: "vesper_bay".to_owned(),
                starting_cash_cents: 20_000_000,
                preferred_district_type: DistrictType::OldTown,
                preferred_industries: vec![Industry::Nightlife, Industry::Gambling],
            },
            AiOrgTemplateDef {
                id: "ironworks_combine".to_owned(),
                name: "Ironworks Combine".to_owned(),
                description: "Mill owners who count every wagon, wage and contract in the city."
                    .to_owned(),
                temperament: RivalTemperament::Commercial,
                crest_color: "#c26a3a".to_owned(),
                home_city: "vesper_bay".to_owned(),
                starting_cash_cents: 22_000_000,
                preferred_district_type: DistrictType::Industrial,
                preferred_industries: vec![Industry::Construction, Industry::Logistics],
            },
            AiOrgTemplateDef {
                id: "civic_charter".to_owned(),
                name: "Civic Charter Group".to_owned(),
                description: "Old-money families who treat the financial district as their own."
                    .to_owned(),
                temperament: RivalTemperament::Territorial,
                crest_color: "#4a78b8".to_owned(),
                home_city: "vesper_bay".to_owned(),
                starting_cash_cents: 24_000_000,
                preferred_district_type: DistrictType::Financial,
                preferred_industries: vec![Industry::Retail, Industry::Gambling],
            },
            AiOrgTemplateDef {
                id: "greenbelt_ring".to_owned(),
                name: "Greenbelt Ring".to_owned(),
                description: "Quiet operators who hold the parks and the roads around them."
                    .to_owned(),
                temperament: RivalTemperament::Cautious,
                crest_color: "#3f8f5f".to_owned(),
                home_city: "vesper_bay".to_owned(),
                starting_cash_cents: 16_000_000,
                preferred_district_type: DistrictType::Parklands,
                preferred_industries: vec![Industry::Hospitality, Industry::Retail],
            },
        ],
    };
    pack.manifest.counts = ContentCounts::of(&pack);
    pack
}

fn seed_org_ranks() -> Vec<OrgRankDef> {
    use OrgPermission::*;
    let entries: [(&str, &str, &[OrgPermission]); 10] = [
        ("associate", "Associate", &[Invite]),
        ("runner", "Runner", &[Invite, ManageRoster]),
        ("enforcer", "Enforcer", &[Invite, Kick, ManageRoster]),
        (
            "collector",
            "Collector",
            &[Invite, Kick, ManageRoster, ManageAssets],
        ),
        (
            "capo",
            "Capo",
            &[Invite, Kick, ManageRoster, ManageAssets, EditAnnouncements],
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
        ),
        ("leader", "Leader", &OrgPermission::ALL),
    ];
    entries
        .into_iter()
        .map(|(id, name, permissions)| OrgRankDef {
            id: id.to_owned(),
            name: name.to_owned(),
            permissions: permissions.to_vec(),
        })
        .collect()
}
