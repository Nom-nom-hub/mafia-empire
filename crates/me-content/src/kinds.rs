//! Typed content definitions for every kind in a content pack.
//!
//! Every definition is validated data (`docs/ARCHITECTURE.md`, "content as
//! validated data"). Field names match `docs/GAME_DESIGN_DOCUMENT.md` and
//! `docs/DATABASE_SCHEMA.md`. All structs reject unknown fields, so a typo in
//! a content file is an error, not a silent default.

pub use me_core::org::OrgPermission;
use me_core::{Attribute, CriminalRank, PropertyClass};
use serde::{Deserialize, Serialize};

use crate::{ContentCounts, ContentError, ContentManifest, validate_pack};

/// A complete content pack: manifest plus every definition list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentPack {
    pub manifest: ContentManifest,
    pub cities: Vec<CityDef>,
    pub districts: Vec<DistrictDef>,
    pub crimes: Vec<CrimeDef>,
    pub businesses: Vec<BusinessDef>,
    pub properties: Vec<PropertyDef>,
    pub items: Vec<ItemDef>,
    pub vehicles: Vec<VehicleDef>,
    pub skills: Vec<SkillDef>,
    pub achievements: Vec<AchievementDef>,
    pub events: Vec<EventDef>,
    pub org_rank_templates: Vec<OrgRankTemplateDef>,
    pub ai_org_templates: Vec<AiOrgTemplateDef>,
}

impl ContentPack {
    /// Parse JSON and validate it. On a validation failure, every issue is
    /// returned in `ContentError::Invalid`.
    pub fn parse(json: &str) -> Result<Self, ContentError> {
        let pack: Self = serde_json::from_str(json)?;
        let issues = validate_pack(&pack);
        if issues.is_empty() {
            Ok(pack)
        } else {
            Err(ContentError::Invalid(issues))
        }
    }

    /// Actual definition counts of this pack, independent of the manifest.
    pub fn counts(&self) -> ContentCounts {
        ContentCounts::of(self)
    }

    /// BLAKE3 hash of the canonical pack bytes. Part of the handshake.
    pub fn hash(&self) -> Result<me_core::ContentHash, ContentError> {
        Ok(me_core::hash_canonical(self)?)
    }
}

// ---------------------------------------------------------------------------
// Cities and districts
// ---------------------------------------------------------------------------

/// A fictional city. There are 5 in the full pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CityDef {
    pub id: String,
    pub name: String,
    pub description: String,
}

/// The twelve district types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistrictType {
    Docks,
    Downtown,
    Industrial,
    Suburb,
    OldTown,
    Financial,
    Nightlife,
    Residential,
    Campus,
    Airport,
    Parklands,
    Undercity,
}

impl DistrictType {
    /// Every district type, in a fixed order.
    pub const ALL: [DistrictType; 12] = [
        Self::Docks,
        Self::Downtown,
        Self::Industrial,
        Self::Suburb,
        Self::OldTown,
        Self::Financial,
        Self::Nightlife,
        Self::Residential,
        Self::Campus,
        Self::Airport,
        Self::Parklands,
        Self::Undercity,
    ];
}

/// One district of a city. Static content; owner, control and unrest are
/// world state, not content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistrictDef {
    pub id: String,
    pub city_id: String,
    pub name: String,
    pub description: String,
    pub district_type: DistrictType,
    /// Residents.
    pub population: u32,
    /// Average wealth, 0..=10000 bps of the scale maximum.
    pub wealth_bps: i32,
    /// Street crime level, 0..=10000 bps.
    pub crime_rate_bps: i32,
    /// Business opportunity, 0..=10000 bps.
    pub opportunity_bps: i32,
    /// Base influence produced per day at full control.
    pub base_influence_per_day: u32,
    /// Police security level, 0..=10000 bps. It reduces influence gain.
    pub security_bps: i32,
    /// Police precinct number.
    pub police_precinct: u32,
    /// Base cash output per day at full control and zero unrest, in cents.
    pub base_output_cents_per_day: i64,
    /// One-time cost to claim the district, in cents.
    pub claim_cost_cents: i64,
    /// Share of the city's daily output and influence, in basis points (sums to 10000).
    pub city_share_bps: i32,
    /// Ids of bordering districts in the same city.
    pub adjacent: Vec<String>,
}

// ---------------------------------------------------------------------------
// Crimes
// ---------------------------------------------------------------------------

/// The ten crime categories. Full pack: 110 operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrimeCategory {
    StreetCrime,
    Theft,
    Burglary,
    Smuggling,
    Fraud,
    Extortion,
    Organized,
    HighRiskContract,
    Intelligence,
    CorporateCrime,
}

impl CrimeCategory {
    /// Every category, in a fixed order.
    pub const ALL: [CrimeCategory; 10] = [
        Self::StreetCrime,
        Self::Theft,
        Self::Burglary,
        Self::Smuggling,
        Self::Fraud,
        Self::Extortion,
        Self::Organized,
        Self::HighRiskContract,
        Self::Intelligence,
        Self::CorporateCrime,
    ];
}

/// Special flags of a crime operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrimeFlags {
    pub loud: bool,
    pub quiet: bool,
    pub violent: bool,
    pub digital: bool,
}

/// One crime operation. Resolution rules live in `me-core::crime`; this is
/// the data those rules read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrimeDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: CrimeCategory,
    /// Tier 1..=5. It sets the lowest criminal rank that may attempt it.
    pub tier: u8,
    pub primary_attribute: Attribute,
    pub secondary_attribute: Option<Attribute>,
    /// Difficulty 1..=100, compared with the character attribute.
    pub difficulty: u8,
    /// Base success chance in basis points, 0..=10000.
    pub base_success_bps: i32,
    pub energy_cost: u32,
    pub cash_cost_cents: i64,
    pub duration_ticks: u32,
    pub cooldown_ticks: u32,
    pub min_crew: u8,
    pub max_crew: u8,
    pub reward_cash_min_cents: i64,
    pub reward_cash_max_cents: i64,
    pub reward_xp: u32,
    /// Heat added on completion.
    pub heat_gain: u32,
    /// Evidence points added to a police case.
    pub evidence_points: u32,
    pub arrest_chance_bps: i32,
    /// District types where the operation is available. Empty means any.
    pub district_types: Vec<DistrictType>,
    /// Skill that improves the chance, by id. `None` means no skill bonus.
    pub required_skill: Option<String>,
    pub flags: CrimeFlags,
}

// ---------------------------------------------------------------------------
// Businesses
// ---------------------------------------------------------------------------

/// The eight business industries. Full pack: 32 business types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Industry {
    Hospitality,
    Nightlife,
    Gambling,
    Logistics,
    Construction,
    Retail,
    Protection,
    Contraband,
}

impl Industry {
    /// Every industry, in a fixed order.
    pub const ALL: [Industry; 8] = [
        Self::Hospitality,
        Self::Nightlife,
        Self::Gambling,
        Self::Logistics,
        Self::Construction,
        Self::Retail,
        Self::Protection,
        Self::Contraband,
    ];
}

/// What a business role does per staff member hired in that role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BusinessRoleEffect {
    /// Adds revenue basis points per filled role slot.
    Revenue,
    /// Cuts upkeep basis points per filled role slot (capped at 70%).
    Upkeep,
}

/// One named staff role at a business.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessRoleDef {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Daily wage for one staff member in this role, in cents.
    pub wage_cents_per_day: i64,
    pub effect: BusinessRoleEffect,
    /// Effect per filled slot in basis points.
    pub effect_bps: i32,
    /// Highest number of staff in this role.
    pub max_staff: u32,
}

/// One paid upgrade tier for a business. Every business has three tiers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessUpgradeDef {
    /// One-time cost paid from the owner account through the ledger, in cents.
    pub cost_cents: i64,
    /// Total output multiplier at this tier, in basis points (10000 = x1.00).
    pub revenue_bps: i32,
}

/// One business type. Revenue rules live in `me-core::business`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub industry: Industry,
    pub min_rank: CriminalRank,
    pub purchase_cost_cents: i64,
    /// Base revenue per income interval at tier 0, in cents.
    pub base_revenue_cents: i64,
    /// Fixed upkeep per income interval, in cents.
    pub base_upkeep_cents: i64,
    /// Wage per staff member per income interval, in cents.
    pub wage_cents_per_staff: i64,
    pub required_staff: u32,
    pub max_staff: u32,
    /// Named staff roles. The sum of role caps must cover `max_staff`.
    pub roles: Vec<BusinessRoleDef>,
    /// Three paid upgrade tiers, from tier 1 to tier 3.
    pub upgrade_tiers: Vec<BusinessUpgradeDef>,
    /// District types where it may be bought. Empty means any.
    pub district_types: Vec<DistrictType>,
    /// True when district demand scales its revenue.
    pub demand_sensitive: bool,
    /// Extra heat the business adds per day.
    pub heat_per_day: u32,
}

// ---------------------------------------------------------------------------
// Properties
// ---------------------------------------------------------------------------

/// One property type. Ownership and upkeep rules live in `me-core::property`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropertyDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub class: PropertyClass,
    pub min_rank: CriminalRank,
    pub purchase_cost_cents: i64,
    /// District types where it may be bought. Empty means any.
    pub district_types: Vec<DistrictType>,
    pub storage_units: u32,
    pub garage_slots: u8,
    pub crew_bunks: u8,
    /// Number of upgrade tiers, 1..=5.
    pub upgrade_tiers: u8,
    /// Income per day when the property produces income, in cents.
    pub income_cents_per_day: i64,
    /// District bonus the property gives to its owner, in basis points.
    pub district_bonus_bps: i32,
    /// Resistance to police search, 0..=5000 bps.
    pub police_resistance_bps: i32,
}

// ---------------------------------------------------------------------------
// Items and vehicles
// ---------------------------------------------------------------------------

/// The ten item kinds. Full pack: 110 equipment items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Weapon,
    Armor,
    Tool,
    Clothing,
    Intel,
    Blueprint,
    Contact,
    Consumable,
    Luxury,
    Contraband,
}

/// Equipment slots. Only weapon, armor, tool and clothing kinds are equipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EquipmentSlot {
    Weapon,
    Armor,
    Tool,
    Accessory,
}

/// One item definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: ItemKind,
    /// Required for Weapon, Armor, Tool and Clothing kinds; `None` otherwise.
    pub slot: Option<EquipmentSlot>,
    pub value_cents: i64,
    pub stackable: bool,
    /// Bonus to relevant crime checks, in basis points (-5000..=5000).
    pub crime_bonus_bps: i32,
    /// Heat reduction, 0..=5000 bps.
    pub heat_reduction_bps: i32,
    pub min_rank: CriminalRank,
}

/// The eight vehicle classes. Full pack: 44 vehicles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VehicleClass {
    Motorcycle,
    Car,
    Van,
    Truck,
    Armored,
    Luxury,
    Boat,
    Aircraft,
}

/// One vehicle definition. Vehicles are strategic assets, not just transport.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub class: VehicleClass,
    pub min_rank: CriminalRank,
    pub price_cents: i64,
    /// Stats are 1..=100.
    pub speed: u8,
    pub cargo: u8,
    pub armor: u8,
    pub stealth: u8,
    /// Crew seats, 1..=10.
    pub crew_capacity: u8,
    pub upkeep_cents_per_day: i64,
    /// Chance that using the vehicle draws police attention, 0..=10000 bps.
    pub registration_risk_bps: i32,
}

// ---------------------------------------------------------------------------
// Skills
// ---------------------------------------------------------------------------

/// The four skill trees. Full pack: 24 skills, 6 per tree, 5 ranks each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillTree {
    Muscle,
    Shadow,
    Money,
    Power,
}

impl SkillTree {
    /// Every tree, in a fixed order.
    pub const ALL: [SkillTree; 4] = [Self::Muscle, Self::Shadow, Self::Money, Self::Power];
}

/// One skill definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tree: SkillTree,
    /// Lowest criminal rank that may learn the skill. Power skills need Capo.
    pub unlock_rank: CriminalRank,
    /// Highest rank of the skill, 1..=5.
    pub max_rank: u8,
    /// Numeric bonus per rank, in basis points (1..=5000).
    pub bonus_bps_per_rank: i32,
}

// ---------------------------------------------------------------------------
// Achievements and events
// ---------------------------------------------------------------------------

/// The eight achievement categories. Full pack: 56 achievements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AchievementCategory {
    Crime,
    Wealth,
    Empire,
    War,
    Politics,
    Police,
    Social,
    Collection,
}

/// One achievement definition. `metric` names a lifetime record counter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AchievementDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: AchievementCategory,
    pub metric: String,
    pub target: u64,
    pub reward_xp: u64,
    pub reward_cents: i64,
}

/// Scope of a world event. Full pack: 120 events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventScope {
    World,
    City,
    District,
    Organization,
    Character,
}

/// One world event definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub scope: EventScope,
    /// Selection weight, 1..=1000.
    pub weight: u32,
    pub cooldown_ticks: u32,
    pub duration_ticks: u32,
    /// Unrest change while active, in basis points (-10000..=10000).
    pub unrest_delta_bps: i32,
    /// Heat change while active (-100..=100).
    pub heat_delta: i32,
    /// Cash output change while active, in basis points (-10000..=10000).
    pub cash_delta_bps: i32,
}

// ---------------------------------------------------------------------------
// Organization templates
// ---------------------------------------------------------------------------

/// One rank inside an organization rank template. `OrgPermission` comes from
/// `me-core::org`, so content and rules share one permission list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrgRankDef {
    pub id: String,
    pub name: String,
    pub permissions: Vec<OrgPermission>,
}

/// A configurable organization rank template. The last rank is the fixed
/// Leader rank and must carry every permission. 10..=20 ranks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrgRankTemplateDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub ranks: Vec<OrgRankDef>,
}

pub use me_core::rivals::RivalTemperament;

/// A pre-built AI organization template. Full pack: 8 templates; the seed
/// pack authors 5 rival organizations for Vesper Bay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiOrgTemplateDef {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Aggressive, cautious, commercial or territorial.
    pub temperament: RivalTemperament,
    /// Crest colour as `#rrggbb`, shown on the map and rival panels.
    pub crest_color: String,
    /// Home city id.
    pub home_city: String,
    /// Starting cash pool, in cents, held in the crew treasury.
    pub starting_cash_cents: i64,
    /// District type the rival prefers to claim.
    pub preferred_district_type: DistrictType,
    /// Industries it prefers to buy into (at least one, no duplicates).
    pub preferred_industries: Vec<Industry>,
}
