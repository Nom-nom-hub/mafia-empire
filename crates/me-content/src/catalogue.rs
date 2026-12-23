//! Phase 8 business catalogue, districts and property market.
//!
//! Everything here is validated data: 32 businesses across 8 industries,
//! 12 districts covering every `DistrictType`, and 12 property listings.

use me_core::{CriminalRank, PropertyClass};

use crate::kinds::*;

fn role(
    id: &str,
    name: &str,
    description: &str,
    wage_cents_per_day: i64,
    effect: BusinessRoleEffect,
    effect_bps: i32,
    max_staff: u32,
) -> BusinessRoleDef {
    BusinessRoleDef {
        id: id.to_owned(),
        name: name.to_owned(),
        description: description.to_owned(),
        wage_cents_per_day,
        effect,
        effect_bps,
        max_staff,
    }
}

/// Three paid upgrade tiers: 25%, 50% and 75% of the purchase price.
fn upgrades(purchase_cost_cents: i64) -> Vec<BusinessUpgradeDef> {
    let cost = |share: i64| purchase_cost_cents * share / 100;
    vec![
        BusinessUpgradeDef {
            cost_cents: cost(25),
            revenue_bps: 12_500,
        },
        BusinessUpgradeDef {
            cost_cents: cost(50),
            revenue_bps: 15_500,
        },
        BusinessUpgradeDef {
            cost_cents: cost(75),
            revenue_bps: 19_000,
        },
    ]
}

#[allow(clippy::too_many_arguments)]
fn biz(
    id: &str,
    name: &str,
    description: &str,
    industry: Industry,
    min_rank: CriminalRank,
    purchase_cost_cents: i64,
    base_revenue_cents: i64,
    base_upkeep_cents: i64,
    required_staff: u32,
    max_staff: u32,
    heat_per_day: u32,
    demand_sensitive: bool,
    district_types: &[DistrictType],
    roles: Vec<BusinessRoleDef>,
) -> BusinessDef {
    let wage_cents_per_staff = roles.first().map(|r| r.wage_cents_per_day).unwrap_or(0);
    BusinessDef {
        id: id.to_owned(),
        name: name.to_owned(),
        description: description.to_owned(),
        industry,
        min_rank,
        purchase_cost_cents,
        base_revenue_cents,
        base_upkeep_cents,
        wage_cents_per_staff,
        required_staff,
        max_staff,
        roles,
        upgrade_tiers: upgrades(purchase_cost_cents),
        district_types: district_types.to_vec(),
        demand_sensitive,
        heat_per_day,
    }
}

#[allow(clippy::too_many_arguments)]
fn district(
    id: &str,
    name: &str,
    description: &str,
    district_type: DistrictType,
    population: u32,
    wealth_bps: i32,
    crime_rate_bps: i32,
    opportunity_bps: i32,
    base_influence_per_day: u32,
    security_bps: i32,
    police_precinct: u32,
    base_output_cents_per_day: i64,
    claim_cost_cents: i64,
    city_share_bps: i32,
    adjacent: &[&str],
) -> DistrictDef {
    DistrictDef {
        id: id.to_owned(),
        city_id: "vesper_bay".to_owned(),
        name: name.to_owned(),
        description: description.to_owned(),
        district_type,
        population,
        wealth_bps,
        crime_rate_bps,
        opportunity_bps,
        base_influence_per_day,
        security_bps,
        police_precinct,
        base_output_cents_per_day,
        claim_cost_cents,
        city_share_bps,
        adjacent: adjacent.iter().map(|id| (*id).to_owned()).collect(),
    }
}

#[allow(clippy::too_many_arguments)]
fn property(
    id: &str,
    name: &str,
    description: &str,
    class: PropertyClass,
    min_rank: CriminalRank,
    purchase_cost_cents: i64,
    district_types: &[DistrictType],
    storage_units: u32,
    garage_slots: u8,
    crew_bunks: u8,
    upgrade_tiers: u8,
    income_cents_per_day: i64,
    district_bonus_bps: i32,
    police_resistance_bps: i32,
) -> PropertyDef {
    PropertyDef {
        id: id.to_owned(),
        name: name.to_owned(),
        description: description.to_owned(),
        class,
        min_rank,
        purchase_cost_cents,
        district_types: district_types.to_vec(),
        storage_units,
        garage_slots,
        crew_bunks,
        upgrade_tiers,
        income_cents_per_day,
        district_bonus_bps,
        police_resistance_bps,
    }
}

/// The twelve districts of Vesper Bay, one for every district type.
pub fn districts() -> Vec<DistrictDef> {
    use DistrictType::*;
    vec![
        district(
            "harbor_row",
            "Harbor Row",
            "Cranes, bonded warehouses and the customs dock. Cargo arrives at night and leaves before dawn.",
            Docks,
            42_000,
            4_200,
            6_100,
            7_400,
            120,
            3_000,
            3,
            180_000,
            4_500_000,
            1_100,
            &["lantern_quarter", "old_town_row", "ironworks", "undercity"],
        ),
        district(
            "lantern_quarter",
            "Lantern Quarter",
            "Bars, clubs and late-night money on the old waterfront. Every doorway has a story.",
            Nightlife,
            28_500,
            5_800,
            4_500,
            8_200,
            150,
            4_500,
            5,
            240_000,
            5_500_000,
            1_200,
            &[
                "harbor_row",
                "maple_heights",
                "civic_plaza",
                "old_town_row",
                "undercity",
            ],
        ),
        district(
            "maple_heights",
            "Maple Heights",
            "Rows of rental flats and family shops away from the docks. Quiet streets, steady rent.",
            Residential,
            36_000,
            5_200,
            2_800,
            6_200,
            100,
            5_000,
            4,
            140_000,
            2_800_000,
            850,
            &[
                "lantern_quarter",
                "cedar_grove",
                "emerald_park",
                "civic_plaza",
            ],
        ),
        district(
            "cedar_grove",
            "Cedar Grove",
            "Quiet streets, trimmed lawns and money that likes to be left alone.",
            Suburb,
            22_000,
            7_600,
            1_800,
            6_800,
            80,
            5_500,
            2,
            120_000,
            4_000_000,
            700,
            &["maple_heights", "emerald_park", "university_heights"],
        ),
        district(
            "old_town_row",
            "Old Town Row",
            "Cobbled lanes, family bakeries and the oldest families in the city. Old rules still hold here.",
            OldTown,
            31_000,
            5_000,
            3_400,
            6_500,
            110,
            3_600,
            6,
            150_000,
            3_500_000,
            800,
            &[
                "harbor_row",
                "lantern_quarter",
                "golden_mile",
                "ironworks",
                "undercity",
            ],
        ),
        district(
            "golden_mile",
            "Golden Mile",
            "Banks, brokerages and glass towers. The clean money is close to the dirty money.",
            Financial,
            18_000,
            9_100,
            1_200,
            7_800,
            170,
            6_500,
            1,
            260_000,
            9_000_000,
            1_400,
            &["old_town_row", "civic_plaza", "sky_harbor"],
        ),
        district(
            "ironworks",
            "Ironworks",
            "Foundries, rail spurs and union halls. The machines run late and nobody counts the trucks.",
            Industrial,
            39_000,
            4_400,
            5_000,
            7_000,
            115,
            3_300,
            7,
            160_000,
            5_000_000,
            1_000,
            &["harbor_row", "old_town_row", "sky_harbor"],
        ),
        district(
            "civic_plaza",
            "Civic Plaza",
            "City hall, courts and newspaper offices. A word in the right ear is worth a crew of ten.",
            Downtown,
            26_000,
            7_000,
            3_000,
            7_600,
            160,
            5_800,
            1,
            220_000,
            7_500_000,
            1_250,
            &[
                "lantern_quarter",
                "maple_heights",
                "golden_mile",
                "university_heights",
            ],
        ),
        district(
            "university_heights",
            "University Heights",
            "Lecture halls, cheap coffee and student flats. Fresh faces, new ideas and small wallets.",
            Campus,
            24_000,
            4_600,
            2_200,
            5_800,
            75,
            4_200,
            8,
            90_000,
            2_500_000,
            500,
            &["cedar_grove", "emerald_park", "civic_plaza"],
        ),
        district(
            "sky_harbor",
            "Sky Harbor",
            "Freight terminals and private hangars on the east edge of the city. Fast cargo, fast exits.",
            Airport,
            12_000,
            6_200,
            3_800,
            6_600,
            90,
            6_000,
            9,
            130_000,
            6_000_000,
            550,
            &["golden_mile", "ironworks"],
        ),
        district(
            "emerald_park",
            "Emerald Park",
            "Green lawns, old trees and the quietest streets in the city. Neighbours watch everything.",
            Parklands,
            15_000,
            6_800,
            1_000,
            4_800,
            60,
            4_000,
            8,
            70_000,
            2_200_000,
            300,
            &["maple_heights", "cedar_grove", "university_heights"],
        ),
        district(
            "undercity",
            "The Undercity",
            "Tunnels, shuttered markets and rooms with no street address. The law rarely comes down here.",
            Undercity,
            20_000,
            2_400,
            8_600,
            7_200,
            95,
            1_800,
            10,
            100_000,
            1_800_000,
            350,
            &["harbor_row", "lantern_quarter", "old_town_row"],
        ),
    ]
}

/// The 32 businesses: four per industry, from cheap fronts to big earners.
pub fn businesses() -> Vec<BusinessDef> {
    use BusinessRoleEffect::{Revenue, Upkeep};
    use CriminalRank::*;
    use DistrictType::*;
    use Industry::*;
    vec![
        // ------------------------------------------------------------------
        // Hospitality
        // ------------------------------------------------------------------
        biz(
            "corner_bar",
            "Corner Bar",
            "A busy bar that washes cash and hears every rumor first.",
            Hospitality,
            Enforcer,
            5_000_000,
            120_000,
            30_000,
            4,
            10,
            10,
            true,
            &[DistrictType::Nightlife, Downtown],
            vec![
                role(
                    "front_of_house",
                    "Front of House",
                    "Runs the floor and keeps paying customers coming back.",
                    1_800,
                    Revenue,
                    500,
                    4,
                ),
                role(
                    "muscle",
                    "Muscle",
                    "Keeps the door calm and cuts losses from trouble.",
                    2_200,
                    Upkeep,
                    600,
                    5,
                ),
                role(
                    "driver",
                    "Driver",
                    "Moves stock and cash after dark without wasted trips.",
                    2_000,
                    Revenue,
                    300,
                    2,
                ),
            ],
        ),
        biz(
            "dockside_diner",
            "Dockside Diner",
            "A twenty-four hour diner that feeds dock crews and asks no questions.",
            Hospitality,
            Associate,
            2_800_000,
            95_000,
            24_000,
            3,
            8,
            6,
            true,
            &[Docks, Industrial, Downtown],
            vec![
                role(
                    "cook",
                    "Cook",
                    "Keeps the grill hot through the night shift.",
                    1_400,
                    Revenue,
                    500,
                    3,
                ),
                role(
                    "server",
                    "Server",
                    "Turns tables fast and remembers regulars.",
                    1_000,
                    Revenue,
                    300,
                    3,
                ),
                role(
                    "cleaner",
                    "Cleaner",
                    "Keeps the kitchen clean and the waste low.",
                    800,
                    Upkeep,
                    500,
                    2,
                ),
            ],
        ),
        biz(
            "cedar_tea_room",
            "Cedar Grove Tea Room",
            "A polite tea room in the quiet part of town. Clean books, clean tables, useful customers.",
            Hospitality,
            Associate,
            3_600_000,
            110_000,
            28_000,
            3,
            9,
            4,
            true,
            &[Suburb, Residential, Parklands],
            vec![
                role(
                    "host",
                    "Host",
                    "Greets guests and keeps the room full.",
                    1_600,
                    Revenue,
                    400,
                    3,
                ),
                role(
                    "baker",
                    "Baker",
                    "Makes the pastries people come back for.",
                    2_000,
                    Revenue,
                    600,
                    3,
                ),
                role(
                    "server",
                    "Server",
                    "Serves the room with a steady hand.",
                    1_100,
                    Revenue,
                    300,
                    3,
                ),
            ],
        ),
        biz(
            "grand_vesper_hotel",
            "Grand Vesper Hotel",
            "The grand old hotel on Civic Plaza. Visitors come for the rooms and leave useful gossip behind.",
            Hospitality,
            Consigliere,
            140_000_000,
            2_200_000,
            420_000,
            8,
            28,
            12,
            true,
            &[Downtown, Financial, Docks],
            vec![
                role(
                    "concierge",
                    "Concierge",
                    "Finds anything for a guest, for a price.",
                    12_000,
                    Revenue,
                    500,
                    8,
                ),
                role(
                    "housekeeper",
                    "Housekeeper",
                    "Keeps every floor spotless and cuts waste.",
                    7_000,
                    Upkeep,
                    500,
                    12,
                ),
                role(
                    "chef",
                    "Chef",
                    "Runs the kitchen and the banquet trade.",
                    9_500,
                    Revenue,
                    400,
                    5,
                ),
                role(
                    "manager",
                    "Manager",
                    "Keeps the books, the staff and the guests in line.",
                    14_000,
                    Revenue,
                    300,
                    3,
                ),
            ],
        ),
        // ------------------------------------------------------------------
        // Nightlife
        // ------------------------------------------------------------------
        biz(
            "neon_arcade",
            "Neon Arcade",
            "Rows of glowing machines and a cash counter that never stops. A good front for younger crowds.",
            Industry::Nightlife,
            Associate,
            6_000_000,
            110_000,
            26_000,
            4,
            12,
            10,
            true,
            &[DistrictType::Nightlife, Downtown, Residential],
            vec![
                role(
                    "attendant",
                    "Attendant",
                    "Keeps the machines running and the tokens moving.",
                    1_600,
                    Revenue,
                    500,
                    5,
                ),
                role(
                    "technician",
                    "Technician",
                    "Fixes broken machines before they cost a night.",
                    2_200,
                    Upkeep,
                    500,
                    3,
                ),
                role(
                    "promoter",
                    "Promoter",
                    "Fills the floor on slow nights.",
                    2_500,
                    Revenue,
                    400,
                    4,
                ),
            ],
        ),
        biz(
            "lantern_jazz_club",
            "Lantern Jazz Club",
            "A smoky jazz club in Lantern Quarter. The band plays late and the back room talks business.",
            Industry::Nightlife,
            Runner,
            9_500_000,
            180_000,
            42_000,
            5,
            16,
            15,
            true,
            &[DistrictType::Nightlife, Downtown],
            vec![
                role(
                    "bartender",
                    "Bartender",
                    "Pours fast and keeps the regulars spending.",
                    2_800,
                    Revenue,
                    500,
                    6,
                ),
                role(
                    "bouncer",
                    "Bouncer",
                    "Keeps trouble outside the door.",
                    3_200,
                    Upkeep,
                    600,
                    4,
                ),
                role(
                    "musician",
                    "Musician",
                    "Draws a crowd that pays for every set.",
                    4_000,
                    Revenue,
                    300,
                    4,
                ),
                role(
                    "manager",
                    "Manager",
                    "Books the acts and watches the till.",
                    3_800,
                    Revenue,
                    200,
                    2,
                ),
            ],
        ),
        biz(
            "harbor_lounge",
            "Harbor Lounge",
            "A dockside lounge with a long bar and a short list of rules. Dock bosses drink here after dark.",
            Industry::Nightlife,
            Enforcer,
            28_000_000,
            460_000,
            110_000,
            6,
            20,
            18,
            true,
            &[Docks, Downtown, DistrictType::Nightlife],
            vec![
                role(
                    "bartender",
                    "Bartender",
                    "Keeps the bar moving and the tabs open.",
                    4_000,
                    Revenue,
                    500,
                    6,
                ),
                role(
                    "doorman",
                    "Doorman",
                    "Controls the door and the guest list.",
                    4_500,
                    Upkeep,
                    500,
                    5,
                ),
                role(
                    "waiter",
                    "Waiter",
                    "Carries bottles and tips across the room.",
                    2_800,
                    Revenue,
                    300,
                    6,
                ),
                role(
                    "manager",
                    "Manager",
                    "Runs the floor and the private booths.",
                    5_200,
                    Revenue,
                    200,
                    3,
                ),
            ],
        ),
        biz(
            "velvet_room",
            "The Velvet Room",
            "A private club behind an unmarked door. The lights are low and the guest list is shorter than the bill.",
            Industry::Nightlife,
            Collector,
            65_000_000,
            950_000,
            230_000,
            7,
            24,
            25,
            true,
            &[DistrictType::Nightlife, Downtown, Financial],
            vec![
                role(
                    "hostess",
                    "Hostess",
                    "Knows every guest and every guest's price.",
                    8_000,
                    Revenue,
                    500,
                    7,
                ),
                role(
                    "bartender",
                    "Bartender",
                    "Mixes drinks at the members' bar.",
                    5_500,
                    Revenue,
                    400,
                    8,
                ),
                role(
                    "security",
                    "Security",
                    "Keeps the room private and the peace firm.",
                    7_500,
                    Upkeep,
                    600,
                    5,
                ),
                role(
                    "dj",
                    "DJ",
                    "Keeps the floor moving until close.",
                    9_000,
                    Revenue,
                    300,
                    4,
                ),
            ],
        ),
        // ------------------------------------------------------------------
        // Gambling
        // ------------------------------------------------------------------
        biz(
            "backroom_card_room",
            "Backroom Card Room",
            "Four tables, one dealer and a back room where the real game starts after midnight.",
            Gambling,
            Runner,
            7_000_000,
            170_000,
            30_000,
            4,
            12,
            20,
            false,
            &[DistrictType::Nightlife, OldTown, Downtown],
            vec![
                role(
                    "dealer",
                    "Dealer",
                    "Runs a clean table and keeps the house edge.",
                    3_500,
                    Revenue,
                    500,
                    5,
                ),
                role(
                    "floor_boss",
                    "Floor Boss",
                    "Watches the tables and spots a cheat.",
                    4_500,
                    Upkeep,
                    500,
                    2,
                ),
                role(
                    "runner",
                    "Runner",
                    "Fetches cash and keeps the game going.",
                    2_500,
                    Revenue,
                    300,
                    5,
                ),
            ],
        ),
        biz(
            "dockside_book",
            "Dockside Book",
            "A dockside betting office. The odds are honest enough to keep customers coming back.",
            Gambling,
            Enforcer,
            16_000_000,
            320_000,
            62_000,
            5,
            16,
            22,
            false,
            &[Docks, Industrial, Downtown],
            vec![
                role(
                    "clerk",
                    "Clerk",
                    "Takes bets and pays out without a fuss.",
                    3_200,
                    Revenue,
                    500,
                    7,
                ),
                role(
                    "oddsmaker",
                    "Oddsmaker",
                    "Sets the line and keeps the book balanced.",
                    4_800,
                    Revenue,
                    400,
                    3,
                ),
                role(
                    "collector",
                    "Collector",
                    "Collects debts before they go bad.",
                    4_000,
                    Upkeep,
                    500,
                    4,
                ),
                role(
                    "enforcer",
                    "Enforcer",
                    "Handles the customers who forget to pay.",
                    5_500,
                    Upkeep,
                    400,
                    2,
                ),
            ],
        ),
        biz(
            "riverboat_casino",
            "Vesper Riverboat",
            "A paddle steamer that sails the bay with three floors of tables and no fixed address.",
            Gambling,
            Lieutenant,
            110_000_000,
            1_650_000,
            480_000,
            10,
            32,
            38,
            false,
            &[Docks, DistrictType::Nightlife, Downtown],
            vec![
                role(
                    "dealer",
                    "Dealer",
                    "Runs the tables on every deck.",
                    8_500,
                    Revenue,
                    500,
                    12,
                ),
                role(
                    "pit_boss",
                    "Pit Boss",
                    "Watches the floor and the drop box.",
                    11_000,
                    Revenue,
                    400,
                    5,
                ),
                role(
                    "security",
                    "Security",
                    "Stands at every gangway and keeps the peace.",
                    7_500,
                    Upkeep,
                    600,
                    10,
                ),
                role(
                    "host",
                    "Host",
                    "Welcomes the high rollers aboard.",
                    9_000,
                    Revenue,
                    300,
                    5,
                ),
            ],
        ),
        biz(
            "golden_casino",
            "Golden Mile Casino",
            "The biggest gaming floor in the city, under the glass towers of Golden Mile.",
            Gambling,
            Boss,
            260_000_000,
            3_200_000,
            800_000,
            12,
            40,
            45,
            false,
            &[Financial, Downtown, DistrictType::Nightlife],
            vec![
                role(
                    "dealer",
                    "Dealer",
                    "Runs the tables for the highest stakes in town.",
                    13_000,
                    Revenue,
                    500,
                    14,
                ),
                role(
                    "pit_boss",
                    "Pit Boss",
                    "Watches every table and every dealer.",
                    18_000,
                    Revenue,
                    400,
                    6,
                ),
                role(
                    "security",
                    "Security",
                    "Guards the floor, the cage and the doors.",
                    11_000,
                    Upkeep,
                    600,
                    12,
                ),
                role(
                    "host",
                    "Host",
                    "Keeps the whales happy and at the tables.",
                    15_000,
                    Revenue,
                    300,
                    8,
                ),
            ],
        ),
        // ------------------------------------------------------------------
        // Logistics
        // ------------------------------------------------------------------
        biz(
            "dockside_cartage",
            "Dockside Cartage",
            "Two trucks and a loading bay near the harbor. Small jobs, quick cash, no questions.",
            Logistics,
            Associate,
            2_500_000,
            62_000,
            16_000,
            3,
            10,
            5,
            true,
            &[Docks, Industrial],
            vec![
                role(
                    "driver",
                    "Driver",
                    "Moves loads across the docks on time.",
                    1_800,
                    Revenue,
                    500,
                    4,
                ),
                role(
                    "loader",
                    "Loader",
                    "Loads and unloads without damage.",
                    1_400,
                    Upkeep,
                    500,
                    4,
                ),
                role(
                    "dispatcher",
                    "Dispatcher",
                    "Keeps the trucks moving and the paperwork straight.",
                    2_200,
                    Revenue,
                    300,
                    2,
                ),
            ],
        ),
        biz(
            "harbor_freight",
            "Harbor Freight Line",
            "A freight office with contracts on three piers and a fleet of plain white trucks.",
            Logistics,
            Enforcer,
            14_000_000,
            270_000,
            76_000,
            6,
            18,
            8,
            true,
            &[Docks, Industrial],
            vec![
                role(
                    "driver",
                    "Driver",
                    "Hauls freight between piers and warehouses.",
                    3_200,
                    Revenue,
                    400,
                    8,
                ),
                role(
                    "operator",
                    "Forklift Operator",
                    "Moves pallets fast and safely.",
                    2_600,
                    Upkeep,
                    500,
                    5,
                ),
                role(
                    "dispatcher",
                    "Dispatcher",
                    "Fills every truck and every slot.",
                    4_000,
                    Revenue,
                    300,
                    3,
                ),
                role(
                    "broker",
                    "Broker",
                    "Finds new cargo and keeps the rates up.",
                    5_000,
                    Revenue,
                    200,
                    2,
                ),
            ],
        ),
        biz(
            "ironworks_hauling",
            "Ironworks Hauling",
            "Heavy trucks and rail spurs beside the foundries. Steel goes out, cash comes in.",
            Logistics,
            Collector,
            42_000_000,
            740_000,
            210_000,
            8,
            26,
            10,
            false,
            &[Industrial, Airport, Docks],
            vec![
                role(
                    "driver",
                    "Driver",
                    "Handles the heavy routes and night runs.",
                    4_800,
                    Revenue,
                    500,
                    12,
                ),
                role(
                    "mechanic",
                    "Mechanic",
                    "Keeps the fleet on the road and off the tow truck.",
                    4_200,
                    Upkeep,
                    500,
                    6,
                ),
                role(
                    "dispatcher",
                    "Dispatcher",
                    "Schedules every load and every driver.",
                    5_500,
                    Revenue,
                    300,
                    5,
                ),
                role(
                    "manager",
                    "Manager",
                    "Runs contracts and keeps the clients calm.",
                    7_000,
                    Revenue,
                    200,
                    3,
                ),
            ],
        ),
        biz(
            "skyway_air_cargo",
            "Skyway Air Cargo",
            "A freight hangar at Sky Harbor with its own loading crew and a customs clerk who owes favors.",
            Logistics,
            Underboss,
            150_000_000,
            2_200_000,
            640_000,
            10,
            32,
            14,
            false,
            &[Airport, Docks, Industrial],
            vec![
                role(
                    "pilot",
                    "Pilot",
                    "Flies the night routes out of Sky Harbor.",
                    13_000,
                    Revenue,
                    500,
                    9,
                ),
                role(
                    "loader",
                    "Loader",
                    "Loads pallets and keeps the weight right.",
                    7_000,
                    Upkeep,
                    500,
                    10,
                ),
                role(
                    "dispatcher",
                    "Dispatcher",
                    "Schedules every flight and every truck.",
                    9_500,
                    Revenue,
                    300,
                    8,
                ),
                role(
                    "broker",
                    "Broker",
                    "Books the cargo and handles the paperwork.",
                    11_000,
                    Revenue,
                    200,
                    5,
                ),
            ],
        ),
        // ------------------------------------------------------------------
        // Construction
        // ------------------------------------------------------------------
        biz(
            "corner_contractors",
            "Corner Contractors",
            "A small crew with a pickup truck and a good name in the neighborhood.",
            Construction,
            Associate,
            3_500_000,
            85_000,
            21_000,
            3,
            10,
            6,
            false,
            &[Residential, Suburb, OldTown],
            vec![
                role(
                    "carpenter",
                    "Carpenter",
                    "Frames houses and finishes the trim.",
                    2_000,
                    Revenue,
                    500,
                    4,
                ),
                role(
                    "laborer",
                    "Laborer",
                    "Moves materials and keeps the site clean.",
                    1_300,
                    Upkeep,
                    500,
                    4,
                ),
                role(
                    "foreman",
                    "Foreman",
                    "Runs the crew and keeps the schedule.",
                    3_000,
                    Revenue,
                    300,
                    2,
                ),
            ],
        ),
        biz(
            "ironworks_builders",
            "Ironworks Builders",
            "A serious contractor with steel crews and city permits on speed dial.",
            Construction,
            Enforcer,
            18_000_000,
            330_000,
            90_000,
            5,
            18,
            7,
            false,
            &[Industrial, Downtown, Docks],
            vec![
                role(
                    "mason",
                    "Mason",
                    "Lays block and concrete to spec.",
                    3_000,
                    Revenue,
                    400,
                    7,
                ),
                role(
                    "welder",
                    "Welder",
                    "Ties steel frames together fast.",
                    3_800,
                    Revenue,
                    500,
                    6,
                ),
                role(
                    "site_boss",
                    "Site Boss",
                    "Keeps the site safe and on time.",
                    5_500,
                    Upkeep,
                    500,
                    3,
                ),
                role(
                    "estimator",
                    "Estimator",
                    "Prices jobs so the crew stays busy.",
                    4_500,
                    Revenue,
                    200,
                    2,
                ),
            ],
        ),
        biz(
            "old_town_restorers",
            "Old Town Restorers",
            "Specialists in old brick and stone. They know every basement and every back entrance in Old Town.",
            Construction,
            Collector,
            38_000_000,
            660_000,
            180_000,
            7,
            22,
            5,
            false,
            &[OldTown, Residential, Downtown],
            vec![
                role(
                    "mason",
                    "Mason",
                    "Restores old brick and stone facades.",
                    4_000,
                    Revenue,
                    500,
                    9,
                ),
                role(
                    "carpenter",
                    "Carpenter",
                    "Rebuilds frames, doors and floors.",
                    3_600,
                    Revenue,
                    400,
                    7,
                ),
                role(
                    "architect",
                    "Architect",
                    "Draws the plans the city will approve.",
                    6_000,
                    Revenue,
                    300,
                    3,
                ),
                role(
                    "site_boss",
                    "Site Boss",
                    "Runs the site and handles the inspectors.",
                    6_500,
                    Upkeep,
                    500,
                    3,
                ),
            ],
        ),
        biz(
            "golden_mile_developments",
            "Golden Mile Developments",
            "A developer that buys whole blocks, redraws the skyline and names buildings after friends.",
            Construction,
            Underboss,
            180_000_000,
            2_600_000,
            750_000,
            10,
            32,
            10,
            false,
            &[Financial, Downtown, Suburb],
            vec![
                role(
                    "project_manager",
                    "Project Manager",
                    "Keeps every site on budget and on schedule.",
                    12_000,
                    Revenue,
                    500,
                    10,
                ),
                role(
                    "architect",
                    "Architect",
                    "Designs the towers and wins the permits.",
                    14_000,
                    Revenue,
                    400,
                    6,
                ),
                role(
                    "site_boss",
                    "Site Boss",
                    "Runs the crews and keeps the sites quiet.",
                    9_000,
                    Upkeep,
                    500,
                    10,
                ),
                role(
                    "estimator",
                    "Estimator",
                    "Prices the bids and protects the margin.",
                    10_500,
                    Revenue,
                    200,
                    6,
                ),
            ],
        ),
        // ------------------------------------------------------------------
        // Retail
        // ------------------------------------------------------------------
        biz(
            "sunset_laundromat",
            "Sunset Laundromat",
            "Coin machines, cash-only signs and a back room nobody asks about.",
            Retail,
            Associate,
            800_000,
            30_000,
            5_000,
            2,
            6,
            5,
            true,
            &[DistrictType::Nightlife, Downtown, Residential],
            vec![
                role(
                    "front_of_house",
                    "Front of House",
                    "Keeps the machines running and the coins coming in.",
                    500,
                    Revenue,
                    500,
                    4,
                ),
                role(
                    "driver",
                    "Driver",
                    "Runs the pickup route and cuts wasted trips.",
                    600,
                    Upkeep,
                    800,
                    2,
                ),
                role(
                    "attendant",
                    "Attendant",
                    "Wipes down machines and keeps the queue moving.",
                    400,
                    Revenue,
                    300,
                    2,
                ),
            ],
        ),
        biz(
            "maple_corner_store",
            "Maple Corner Store",
            "The corner shop every street needs. Lottery tickets in front, favors out the back.",
            Retail,
            Associate,
            2_200_000,
            75_000,
            14_000,
            3,
            10,
            4,
            true,
            &[Residential, Suburb, OldTown, Campus],
            vec![
                role(
                    "clerk",
                    "Clerk",
                    "Serves the counter and knows the regulars.",
                    1_200,
                    Revenue,
                    500,
                    5,
                ),
                role(
                    "stocker",
                    "Stocker",
                    "Keeps the shelves full and the waste low.",
                    1_000,
                    Upkeep,
                    600,
                    4,
                ),
                role(
                    "cashier",
                    "Cashier",
                    "Counts the till and keeps the line moving.",
                    1_100,
                    Revenue,
                    300,
                    2,
                ),
            ],
        ),
        biz(
            "lantern_pawn",
            "Lantern Pawn & Loans",
            "A pawn shop that lends against anything and sells a few things it never bought.",
            Retail,
            Runner,
            5_500_000,
            125_000,
            30_000,
            4,
            12,
            12,
            true,
            &[DistrictType::Nightlife, OldTown, Downtown],
            vec![
                role(
                    "appraiser",
                    "Appraiser",
                    "Knows what is real and what it will fetch.",
                    2_400,
                    Revenue,
                    500,
                    4,
                ),
                role(
                    "clerk",
                    "Counter Clerk",
                    "Takes loans and sells the stock.",
                    1_600,
                    Revenue,
                    300,
                    5,
                ),
                role(
                    "muscle",
                    "Muscle",
                    "Watches the door and the display cases.",
                    2_600,
                    Upkeep,
                    600,
                    3,
                ),
            ],
        ),
        biz(
            "golden_mile_gallery",
            "Golden Mile Gallery",
            "An art gallery with quiet rooms, expensive paintings and buyers who prefer not to be named.",
            Retail,
            Lieutenant,
            54_000_000,
            1_100_000,
            240_000,
            6,
            20,
            8,
            true,
            &[Financial, Downtown, Suburb],
            vec![
                role(
                    "curator",
                    "Curator",
                    "Finds art the right buyers will pay for.",
                    9_000,
                    Revenue,
                    500,
                    5,
                ),
                role(
                    "dealer",
                    "Art Dealer",
                    "Closes sales with quiet collectors.",
                    7_000,
                    Revenue,
                    400,
                    6,
                ),
                role(
                    "restorer",
                    "Restorer",
                    "Cleans and repairs pieces before sale.",
                    5_000,
                    Upkeep,
                    500,
                    4,
                ),
                role(
                    "guard",
                    "Guard",
                    "Watches the floor and the vault.",
                    6_000,
                    Upkeep,
                    400,
                    5,
                ),
            ],
        ),
        // ------------------------------------------------------------------
        // Protection
        // ------------------------------------------------------------------
        biz(
            "harbor_watch",
            "Harbor Watch Services",
            "A small guard firm that watches warehouses and keeps the dock gates honest.",
            Protection,
            Associate,
            1_800_000,
            52_000,
            12_000,
            3,
            10,
            8,
            false,
            &[Docks, Industrial, OldTown],
            vec![
                role(
                    "guard",
                    "Guard",
                    "Walks the yard and checks every gate.",
                    1_600,
                    Revenue,
                    500,
                    5,
                ),
                role(
                    "door_supervisor",
                    "Door Supervisor",
                    "Runs the gate and the visitor log.",
                    2_000,
                    Upkeep,
                    600,
                    3,
                ),
                role(
                    "dispatcher",
                    "Dispatcher",
                    "Answers calls and sends the nearest guard.",
                    1_800,
                    Revenue,
                    300,
                    2,
                ),
            ],
        ),
        biz(
            "maple_security",
            "Maple Security Patrol",
            "Marked cars and polite guards on the quiet streets of Maple Heights and Cedar Grove.",
            Protection,
            Runner,
            6_500_000,
            145_000,
            34_000,
            4,
            14,
            10,
            false,
            &[Residential, Suburb, OldTown],
            vec![
                role(
                    "patrol_guard",
                    "Patrol Guard",
                    "Drives the route and checks the alarms.",
                    2_000,
                    Revenue,
                    500,
                    6,
                ),
                role(
                    "alarm_tech",
                    "Alarm Technician",
                    "Installs and fixes the alarm panels.",
                    2_400,
                    Revenue,
                    300,
                    4,
                ),
                role(
                    "supervisor",
                    "Supervisor",
                    "Keeps the shifts covered and the cars running.",
                    3_000,
                    Upkeep,
                    500,
                    2,
                ),
                role(
                    "driver",
                    "Driver",
                    "Moves guards between posts on time.",
                    1_800,
                    Revenue,
                    200,
                    2,
                ),
            ],
        ),
        biz(
            "old_town_collections",
            "Old Town Collections",
            "A debt office with a firm handshake and a short list of people who did not pay.",
            Protection,
            Collector,
            21_000_000,
            380_000,
            90_000,
            5,
            18,
            20,
            false,
            &[OldTown, Downtown, Residential],
            vec![
                role(
                    "collector",
                    "Collector",
                    "Collects debts and keeps the clients paid.",
                    3_200,
                    Revenue,
                    500,
                    6,
                ),
                role(
                    "driver",
                    "Driver",
                    "Drives the collection route across town.",
                    2_600,
                    Revenue,
                    300,
                    5,
                ),
                role(
                    "enforcer",
                    "Enforcer",
                    "Makes sure the hard cases pay up.",
                    4_500,
                    Upkeep,
                    600,
                    4,
                ),
                role(
                    "clerk",
                    "Clerk",
                    "Keeps the ledger and the payment plans straight.",
                    2_200,
                    Revenue,
                    200,
                    3,
                ),
            ],
        ),
        biz(
            "vesper_executive_protection",
            "Vesper Executive Protection",
            "Discreet close protection for executives, judges and people with something to hide.",
            Protection,
            Consigliere,
            90_000_000,
            1_350_000,
            390_000,
            8,
            26,
            18,
            false,
            &[Financial, Downtown, Suburb, DistrictType::Nightlife],
            vec![
                role(
                    "bodyguard",
                    "Bodyguard",
                    "Stays close to the client and keeps them safe.",
                    9_000,
                    Revenue,
                    500,
                    10,
                ),
                role(
                    "driver",
                    "Driver",
                    "Drives the client out of trouble fast.",
                    6_000,
                    Revenue,
                    300,
                    6,
                ),
                role(
                    "detail_lead",
                    "Detail Lead",
                    "Plans every route and every shift.",
                    12_000,
                    Upkeep,
                    500,
                    5,
                ),
                role(
                    "analyst",
                    "Analyst",
                    "Checks threats before the client leaves home.",
                    8_500,
                    Revenue,
                    200,
                    5,
                ),
            ],
        ),
        // ------------------------------------------------------------------
        // Contraband
        // ------------------------------------------------------------------
        biz(
            "chop_shop",
            "Chop Shop",
            "Stolen cars go in, clean parts and cash come out.",
            Contraband,
            Runner,
            3_000_000,
            200_000,
            20_000,
            2,
            6,
            40,
            false,
            &[Industrial, Docks],
            vec![
                role(
                    "driver",
                    "Driver",
                    "Moves stripped parts and cars without drawing attention.",
                    3_000,
                    Revenue,
                    400,
                    4,
                ),
                role(
                    "muscle",
                    "Muscle",
                    "Watches the yard and stops parts walking out the gate.",
                    3_200,
                    Upkeep,
                    800,
                    2,
                ),
                role(
                    "parts_fence",
                    "Parts Fence",
                    "Finds buyers for clean parts and full cars.",
                    2_800,
                    Revenue,
                    300,
                    2,
                ),
            ],
        ),
        biz(
            "harbor_smugglers_den",
            "Harbor Smuggler's Den",
            "A warehouse at the water's edge with a private dock and a very quiet night crew.",
            Contraband,
            Enforcer,
            12_000_000,
            360_000,
            70_000,
            5,
            16,
            35,
            false,
            &[Docks, Undercity],
            vec![
                role(
                    "smuggler",
                    "Smuggler",
                    "Runs loads past customs after dark.",
                    3_600,
                    Revenue,
                    500,
                    6,
                ),
                role(
                    "lookout",
                    "Lookout",
                    "Watches the water and the street for patrols.",
                    2_200,
                    Upkeep,
                    600,
                    4,
                ),
                role(
                    "boat_hand",
                    "Boat Hand",
                    "Loads and unloads boats at the private dock.",
                    2_800,
                    Revenue,
                    300,
                    4,
                ),
                role(
                    "fence",
                    "Fence",
                    "Sells the cargo to buyers who do not ask.",
                    4_500,
                    Revenue,
                    200,
                    2,
                ),
            ],
        ),
        biz(
            "undercity_chem_lab",
            "Undercity Chem Lab",
            "A sealed lab below the old market. The air is filtered and the product leaves in small boxes.",
            Contraband,
            Capo,
            65_000_000,
            1_400_000,
            350_000,
            7,
            22,
            55,
            false,
            &[Undercity, Industrial, OldTown],
            vec![
                role(
                    "chemist",
                    "Chemist",
                    "Mixes the product and keeps the formula right.",
                    8_500,
                    Revenue,
                    500,
                    5,
                ),
                role(
                    "cook",
                    "Cook",
                    "Runs the vats through every shift.",
                    5_500,
                    Revenue,
                    400,
                    7,
                ),
                role(
                    "guard",
                    "Guard",
                    "Watches the doors and the tunnels.",
                    6_000,
                    Upkeep,
                    600,
                    7,
                ),
                role(
                    "courier",
                    "Courier",
                    "Moves boxes to the buyers in small loads.",
                    4_800,
                    Revenue,
                    300,
                    3,
                ),
            ],
        ),
        biz(
            "vesper_arms_network",
            "Vesper Arms Network",
            "A private warehouse network that moves crates of arms through the docks and into the right hands.",
            Contraband,
            Don,
            220_000_000,
            3_600_000,
            950_000,
            10,
            34,
            65,
            false,
            &[Docks, Undercity, Industrial],
            vec![
                role(
                    "arms_dealer",
                    "Arms Dealer",
                    "Closes the big deals with serious buyers.",
                    15_000,
                    Revenue,
                    500,
                    8,
                ),
                role(
                    "courier",
                    "Courier",
                    "Moves crates between safe warehouses.",
                    8_500,
                    Revenue,
                    300,
                    10,
                ),
                role(
                    "security",
                    "Security",
                    "Guards the crates and the docks.",
                    11_000,
                    Upkeep,
                    600,
                    10,
                ),
                role(
                    "broker",
                    "Broker",
                    "Finds buyers and keeps the network quiet.",
                    14_000,
                    Revenue,
                    400,
                    6,
                ),
            ],
        ),
    ]
}

/// The 12 property listings: 2 safehouses, 8 income properties and 2 starter holdings.
pub fn properties() -> Vec<PropertyDef> {
    use CriminalRank::*;
    use DistrictType::*;
    vec![
        property(
            "lantern_rentals",
            "Lantern Rentals",
            "Two floors of rented rooms above a noisy bar. The rent arrives every night.",
            PropertyClass::Apartment,
            Associate,
            1_200_000,
            &[DistrictType::Nightlife, Residential, Suburb],
            8,
            0,
            0,
            3,
            18_000,
            0,
            0,
        ),
        property(
            "maple_heights_duplex",
            "Maple Heights Duplex",
            "Two flats under one roof in a quiet block. Steady rent from working families.",
            PropertyClass::House,
            Associate,
            1_800_000,
            &[Residential, Suburb],
            16,
            0,
            0,
            3,
            9_000,
            0,
            0,
        ),
        property(
            "old_town_lockup",
            "Old Town Lock-up",
            "A windowless dock lock-up with a heavy door, a van bay and two bunks.",
            PropertyClass::Safehouse,
            Associate,
            900_000,
            &[Docks, Industrial],
            24,
            1,
            2,
            3,
            0,
            0,
            1_500,
        ),
        property(
            "walkup_apartment",
            "Walk-up Apartment",
            "A cheap starter home with a little storage.",
            PropertyClass::Apartment,
            Associate,
            1_500_000,
            &[Residential, Suburb],
            20,
            0,
            0,
            3,
            0,
            0,
            0,
        ),
        property(
            "waterfront_safehouse",
            "Waterfront Safehouse",
            "A quiet dock building that slows police searches and hides heat.",
            PropertyClass::Safehouse,
            Runner,
            4_000_000,
            &[Docks],
            30,
            1,
            4,
            3,
            0,
            0,
            2_000,
        ),
        // Added in Phase 8: more income properties and holdings in every district type.
        property(
            "cedar_grove_house",
            "Cedar Grove House",
            "A quiet family house on a tree-lined street. Good cover, good rent.",
            PropertyClass::House,
            Associate,
            2_400_000,
            &[Suburb, Residential, Parklands, Campus],
            14,
            1,
            0,
            3,
            11_000,
            0,
            0,
        ),
        property(
            "emerald_park_estate",
            "Emerald Park Estate",
            "A walled estate on the edge of the park. Expensive to keep, hard to watch.",
            PropertyClass::Mansion,
            Boss,
            45_000_000,
            &[Parklands, Suburb, Financial],
            40,
            3,
            6,
            4,
            0,
            400,
            1_200,
        ),
        property(
            "harbor_warehouse",
            "Harbor Row Warehouse",
            "A bonded warehouse near the pier. The owner rents space to importers and keeps a quiet corner free.",
            PropertyClass::Warehouse,
            Runner,
            6_500_000,
            &[Docks, Industrial, Undercity],
            60,
            2,
            0,
            3,
            30_000,
            0,
            500,
        ),
        property(
            "golden_mile_office",
            "Golden Mile Office Floor",
            "A floor of offices above a bank. Clean tenants, clean cheques, useful contacts.",
            PropertyClass::Office,
            Enforcer,
            12_000_000,
            &[Financial, Downtown],
            12,
            1,
            0,
            3,
            24_000,
            0,
            0,
        ),
        property(
            "civic_plaza_commercial",
            "Civic Plaza Commercial Block",
            "A row of shops opposite city hall. The rent is steady and the location sends a message.",
            PropertyClass::Commercial,
            Collector,
            24_000_000,
            &[Downtown, OldTown],
            24,
            1,
            0,
            3,
            42_000,
            300,
            0,
        ),
        property(
            "lantern_nightclub",
            "Lantern Quarter Nightclub",
            "A closed nightclub with a full sound system, a cellar and a crowd that follows the music.",
            PropertyClass::Nightclub,
            Collector,
            30_000_000,
            &[DistrictType::Nightlife, Downtown],
            18,
            1,
            2,
            3,
            55_000,
            300,
            0,
        ),
        property(
            "ironworks_foundry",
            "Ironworks Foundry",
            "A small foundry with rail access. It pays well when the furnaces run.",
            PropertyClass::Industrial,
            Underboss,
            52_000_000,
            &[Industrial, Airport, Docks],
            55,
            3,
            2,
            4,
            80_000,
            200,
            500,
        ),
    ]
}

/// Business opportunity bonus for each bordering district the player crew
/// controls, in basis points (2.5% per bordering district).
pub const ADJACENCY_OPPORTUNITY_BONUS_BPS: i32 = 250;
/// Cap on the summed adjacency opportunity bonus, in basis points (10%).
pub const ADJACENCY_OPPORTUNITY_BONUS_CAP_BPS: i32 = 1_000;

/// Maximum guard posts one player-controlled district may hold.
pub const GUARD_MAX_PER_DISTRICT: u32 = 3;
/// Daily wage for one guard post, in cents ($90.00 per day).
pub const GUARD_WAGE_CENTS_PER_DAY: i64 = 9_000;
/// Raid defence added by one guard post.
pub const RIVAL_GUARD_DEFENSE_WEIGHT: i32 = 25;
/// Raid attack added by each rival business.
pub const RIVAL_RAID_RIVAL_BIZ_WEIGHT: i32 = 10;
/// Raid attack added by each rival business upgrade tier.
pub const RIVAL_RAID_RIVAL_TIER_WEIGHT: i32 = 5;
/// Seeded attack roll upper bound (exclusive).
pub const RIVAL_RAID_ATTACK_JITTER_MAX: u32 = 20;
/// Raid defence added by each player business in the district.
pub const RIVAL_RAID_PLAYER_BIZ_WEIGHT: i32 = 9;
/// Raid defence added by each player business upgrade tier in the district.
pub const RIVAL_RAID_PLAYER_TIER_WEIGHT: i32 = 6;
/// Seeded defence roll upper bound (exclusive).
pub const RIVAL_RAID_DEFENSE_JITTER_MAX: u32 = 10;
/// Defence lead needed for a raid to be repelled cleanly.
pub const RIVAL_RAID_REPELLED_MARGIN: i32 = 12;
/// Attack lead that turns a held district into a lost district.
pub const RIVAL_RAID_HELD_MARGIN: i32 = 12;
/// Control share lost when a raid is held with damage, in basis points.
pub const RIVAL_RAID_HELD_CONTROL_LOSS_BPS: i32 = 1_000;
/// Control share floor after a held raid, in basis points.
pub const RIVAL_RAID_MIN_CONTROL_BPS: i32 = 5_000;
/// Guard priority added when a pressed rival picks a raid target.
pub const RIVAL_RAID_PRESSED_BONUS: i32 = 20;
/// Crew muscle base in the player's home district.
pub const RIVAL_CREW_MUSCLE_BASE: i32 = 5;
/// Divisor applied to the character's Strength attribute for crew muscle.
pub const RIVAL_CREW_STRENGTH_DIVISOR: i32 = 2;
/// Crew muscle added per Intimidation skill rank.
pub const RIVAL_CREW_INTIMIDATION_WEIGHT: i32 = 3;
/// Crew muscle added per hired helper.
pub const RIVAL_CREW_HELPER_WEIGHT: i32 = 4;
/// Crew muscle added per crew member.
pub const RIVAL_CREW_MEMBER_WEIGHT: i32 = 2;
/// Base score for a rival upgrade choice.
pub const RIVAL_UPGRADE_SCORE_BASE: i32 = 85;
/// Seeded upgrade-choice roll upper bound (exclusive).
pub const RIVAL_UPGRADE_SCORE_JITTER_MAX: u32 = 10;
/// Cash a rival keeps after paying for a business upgrade, in cents.
pub const RIVAL_UPGRADE_RESERVE_CENTS: i64 = 3_000_000;
/// Upgrade score added for a Commercial rival.
pub const RIVAL_UPGRADE_COMMERCIAL_BONUS: i32 = 55;
/// Upgrade score added for a Cautious rival.
pub const RIVAL_UPGRADE_CAUTIOUS_BONUS: i32 = 25;
/// Upgrade score added for a Territorial rival.
pub const RIVAL_UPGRADE_TERRITORIAL_BONUS: i32 = 10;
/// Upgrade score added for an Aggressive rival (negative: they prefer claims).
pub const RIVAL_UPGRADE_AGGRESSIVE_BONUS: i32 = -25;

// ---------------------------------------------------------------------------
// Phase 12: player wars, peace offers and named guard officers
// ---------------------------------------------------------------------------

/// Maximum training tier for a guard officer.
pub const GUARD_TIER_MAX: u8 = 3;
/// Labels for guard officer tiers 1..=3.
pub const GUARD_TIER_LABELS: [&str; 3] = ["Rookie", "Veteran", "Elite"];
/// Raid defence added by a guard officer, by tier 1..=3.
pub const GUARD_TIER_DEFENSE_BONUS: [i32; 3] = [25, 40, 60];
/// Daily wage for one guard officer, in cents, by tier 1..=3.
pub const GUARD_TIER_WAGE_CENTS_PER_DAY: [i64; 3] = [9_000, 15_000, 24_000];
/// One-time hire cost for a guard officer, in cents, by tier 1..=3.
pub const GUARD_TIER_HIRE_COST_CENTS: [i64; 3] = [50_000, 120_000, 250_000];
/// Deterministic officer names used when a named guard is hired.
pub const GUARD_OFFICER_NAMES: [&str; 20] = [
    "Marco Bellini",
    "Nico Varela",
    "Sal Moretti",
    "Dante Russo",
    "Enzo Gallo",
    "Luca Romano",
    "Tomaso Ricci",
    "Pietro Marino",
    "Gino Falco",
    "Rocco Bruno",
    "Elena Conti",
    "Vera Castellan",
    "Mara Greco",
    "Sofia Vitale",
    "Renzo Barone",
    "Aldo Ferri",
    "Carlo Esposito",
    "Franco Leone",
    "Milo Santoro",
    "Teo Mancini",
];

/// Cost to declare war on one rival, in cents ($5,000.00).
pub const WAR_DECLARATION_COST_CENTS: i64 = 500_000;
/// Cost of one player attack on a rival district, in cents ($2,500.00).
pub const WAR_ATTACK_COST_CENTS: i64 = 250_000;
/// Base war attack leadership added to the player's attack score.
pub const WAR_PLAYER_ATTACK_BASE: i32 = 10;
/// Seeded player attack roll upper bound (exclusive).
pub const WAR_ATTACK_JITTER_MAX: u32 = 20;
/// Base rival defence before temperament and holdings.
pub const WAR_RIVAL_DEFENSE_BASE: i32 = 20;
/// Rival defence added by each rival business.
pub const WAR_RIVAL_BIZ_DEF_WEIGHT: i32 = 8;
/// Rival defence added by each rival business upgrade tier.
pub const WAR_RIVAL_TIER_DEF_WEIGHT: i32 = 5;
/// Rival defence added by each district the rival holds.
pub const WAR_RIVAL_DISTRICT_DEF_WEIGHT: i32 = 6;
/// Seeded rival defence roll upper bound (exclusive).
pub const WAR_DEFENSE_JITTER_MAX: u32 = 10;
/// Defence lead needed for a player attack to be repelled.
pub const WAR_REPELLED_MARGIN: i32 = 12;
/// Attack lead that turns a softened district into a taken district.
pub const WAR_SOFTENED_MARGIN: i32 = 12;
/// Control share lost when a player attack softens a rival district.
pub const WAR_SOFTENED_CONTROL_LOSS_BPS: i32 = 1_500;
/// Control share floor after a softened attack, in basis points.
pub const WAR_MIN_CONTROL_BPS: i32 = 3_500;
/// Rival income lost while softened, in basis points (10%).
pub const WAR_SOFTENED_INCOME_PENALTY_BPS: i32 = 1_000;
/// Days the softened income penalty lasts.
pub const WAR_SOFTENED_PENALTY_DAYS: u64 = 3;
/// One-off gift paid to a rival when a truce is accepted, in cents ($3,000.00).
pub const WAR_TRUCE_GIFT_CENTS: i64 = 300_000;
/// Days an accepted truce stops raids.
pub const WAR_TRUCE_DAYS: u64 = 15;
/// Days before another truce offer to the same rival is allowed.
pub const WAR_TRUCE_COOLDOWN_DAYS: u64 = 10;
/// Tribute demanded from a weaker rival, in cents ($2,500.00).
pub const WAR_TRIBUTE_CENTS: i64 = 250_000;
/// Days before another tribute demand to the same rival is allowed.
pub const WAR_TRIBUTE_COOLDOWN_DAYS: u64 = 7;

/// Price and base-revenue band for one industry, in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndustryBand {
    pub industry: Industry,
    pub min_purchase_cents: i64,
    pub max_purchase_cents: i64,
    pub min_revenue_cents: i64,
    pub max_revenue_cents: i64,
}

/// The balance band each industry must stay inside.
pub fn industry_band(industry: Industry) -> IndustryBand {
    let (min_purchase_cents, max_purchase_cents, min_revenue_cents, max_revenue_cents) =
        match industry {
            Industry::Hospitality => (2_500_000, 200_000_000, 90_000, 3_000_000),
            Industry::Nightlife => (2_000_000, 250_000_000, 100_000, 4_000_000),
            Industry::Gambling => (4_000_000, 300_000_000, 170_000, 5_000_000),
            Industry::Logistics => (1_500_000, 150_000_000, 60_000, 2_500_000),
            Industry::Construction => (3_000_000, 180_000_000, 85_000, 3_000_000),
            Industry::Retail => (800_000, 90_000_000, 30_000, 1_200_000),
            Industry::Protection => (1_200_000, 100_000_000, 50_000, 1_800_000),
            Industry::Contraband => (2_000_000, 300_000_000, 100_000, 5_000_000),
        };
    IndustryBand {
        industry,
        min_purchase_cents,
        max_purchase_cents,
        min_revenue_cents,
        max_revenue_cents,
    }
}

/// Lint the authored catalogue. An empty list means every entry is sound.
pub fn catalogue_lint(pack: &ContentPack) -> Vec<String> {
    use std::collections::BTreeSet;
    let mut issues: Vec<String> = Vec::new();

    if pack.businesses.len() != 32 {
        issues.push(format!(
            "businesses: expected 32, got {}",
            pack.businesses.len()
        ));
    }
    for industry in Industry::ALL {
        let count = pack
            .businesses
            .iter()
            .filter(|business| business.industry == industry)
            .count();
        if count != 4 {
            issues.push(format!(
                "industry {industry:?}: expected 4 businesses, got {count}"
            ));
        }
    }

    let mut business_ids = BTreeSet::new();
    for business in &pack.businesses {
        if !business_ids.insert(business.id.as_str()) {
            issues.push(format!("businesses: duplicate id '{}'", business.id));
        }
        if business.roles.len() < 3 || business.roles.len() > 4 {
            issues.push(format!(
                "businesses.{}: expected 3 to 4 roles, got {}",
                business.id,
                business.roles.len()
            ));
        }
        let mut role_ids = BTreeSet::new();
        let mut role_caps = 0u32;
        for role in &business.roles {
            if !role_ids.insert(role.id.as_str()) {
                issues.push(format!(
                    "businesses.{}.roles: duplicate role id '{}'",
                    business.id, role.id
                ));
            }
            if role.id.trim().is_empty() || role.name.trim().is_empty() {
                issues.push(format!(
                    "businesses.{}.roles: role '{}' has no id or name",
                    business.id, role.id
                ));
            }
            role_caps = role_caps.saturating_add(role.max_staff);
        }
        if role_caps < business.max_staff {
            issues.push(format!(
                "businesses.{}: role caps {role_caps} below max_staff {}",
                business.id, business.max_staff
            ));
        }
        if business.upgrade_tiers.len() != 3 {
            issues.push(format!(
                "businesses.{}: expected 3 upgrade tiers, got {}",
                business.id,
                business.upgrade_tiers.len()
            ));
        }
        let band = industry_band(business.industry);
        if business.purchase_cost_cents < band.min_purchase_cents
            || business.purchase_cost_cents > band.max_purchase_cents
        {
            issues.push(format!(
                "businesses.{}: purchase {} outside {:?} band {}..={}",
                business.id,
                business.purchase_cost_cents,
                business.industry,
                band.min_purchase_cents,
                band.max_purchase_cents
            ));
        }
        if business.base_revenue_cents < band.min_revenue_cents
            || business.base_revenue_cents > band.max_revenue_cents
        {
            issues.push(format!(
                "businesses.{}: revenue {} outside {:?} band {}..={}",
                business.id,
                business.base_revenue_cents,
                business.industry,
                band.min_revenue_cents,
                band.max_revenue_cents
            ));
        }
        let buyable = pack.districts.iter().any(|district| {
            business.district_types.is_empty()
                || business.district_types.contains(&district.district_type)
        });
        if !buyable {
            issues.push(format!(
                "businesses.{}: no district in the pack has a matching type",
                business.id
            ));
        }
    }

    let mut district_ids = BTreeSet::new();
    for district in &pack.districts {
        if !district_ids.insert(district.id.as_str()) {
            issues.push(format!("districts: duplicate id '{}'", district.id));
        }
        if district.description.trim().is_empty() {
            issues.push(format!("districts.{}: missing flavour line", district.id));
        }
        if district.claim_cost_cents <= 0 {
            issues.push(format!(
                "districts.{}: claim cost must be positive",
                district.id
            ));
        }
        for neighbor in &district.adjacent {
            if !pack.districts.iter().any(|d| &d.id == neighbor) {
                issues.push(format!(
                    "districts.{}: unknown adjacent district '{neighbor}'",
                    district.id
                ));
            } else if let Some(other) = pack.districts.iter().find(|d| &d.id == neighbor)
                && !other.adjacent.contains(&district.id)
            {
                issues.push(format!(
                    "districts.{}: adjacency with '{neighbor}' is not symmetric",
                    district.id
                ));
            }
        }
    }
    for district_type in DistrictType::ALL {
        if !pack
            .districts
            .iter()
            .any(|district| district.district_type == district_type)
        {
            issues.push(format!("districts: no district of type {district_type:?}"));
        }
    }
    let share_total: i32 = pack.districts.iter().map(|d| d.city_share_bps).sum();
    if share_total != 10_000 {
        issues.push(format!(
            "districts: city shares add up to {share_total}, expected 10000"
        ));
    }

    let mut property_ids = BTreeSet::new();
    for property in &pack.properties {
        if !property_ids.insert(property.id.as_str()) {
            issues.push(format!("properties: duplicate id '{}'", property.id));
        }
        let buyable = pack.districts.iter().any(|district| {
            property.district_types.is_empty()
                || property.district_types.contains(&district.district_type)
        });
        if !buyable {
            issues.push(format!(
                "properties.{}: no district in the pack has a matching type",
                property.id
            ));
        }
    }
    if pack.properties.len() < 10 {
        issues.push(format!(
            "properties: expected at least 10 listings, got {}",
            pack.properties.len()
        ));
    }
    let safehouses = pack
        .properties
        .iter()
        .filter(|property| property.class == PropertyClass::Safehouse)
        .count();
    if safehouses < 2 {
        issues.push(format!(
            "properties: expected at least 2 safehouses, got {safehouses}"
        ));
    }
    let income_properties = pack
        .properties
        .iter()
        .filter(|property| property.income_cents_per_day > 0)
        .count();
    if income_properties < 3 {
        issues.push(format!(
            "properties: expected at least 3 income properties, got {income_properties}"
        ));
    }
    if let Some(cheapest) = pack.properties.iter().map(|p| p.purchase_cost_cents).min()
        && cheapest > 2_500_000
    {
        issues.push(format!(
            "properties: cheapest listing {cheapest} is above the fresh Associate wallet 2500000"
        ));
    }
    for class in me_core::ALL_PROPERTY_CLASSES {
        if !pack
            .properties
            .iter()
            .any(|property| property.class == class)
        {
            issues.push(format!("properties: no listing of class {class:?}"));
        }
    }

    issues
}

// ---------------------------------------------------------------------------
// Phase 13: district heat, police investigations, jail actions and notoriety
// ---------------------------------------------------------------------------

/// Highest district heat value.
pub const DISTRICT_HEAT_MAX: u32 = 1_000;
/// Heat at which a district becomes watched.
pub const DISTRICT_HEAT_WATCHED_AT: u32 = 150;
/// Heat at which a district becomes hot and an investigation starts.
pub const DISTRICT_HEAT_HOT_AT: u32 = 300;
/// Heat at which a district is in crackdown.
pub const DISTRICT_HEAT_CRACKDOWN_AT: u32 = 600;
/// District heat lost per clean day.
pub const DISTRICT_HEAT_DECAY_PER_DAY: u32 = 25;
/// Extra district heat lost per day while the player lays low.
pub const DISTRICT_HEAT_LAY_LOW_DECAY_PER_DAY: u32 = 150;
/// Multiplier from a crime's character heat gain to district heat.
pub const DISTRICT_HEAT_CRIME_MULTIPLIER: u32 = 10;
/// District heat added when the player declares war on a rival.
pub const DISTRICT_HEAT_WAR_DECLARE: u32 = 30;
/// District heat added to the target when the player attacks a rival district.
pub const DISTRICT_HEAT_WAR_ATTACK: u32 = 80;
/// Extra district heat added when the player takes a rival district.
pub const DISTRICT_HEAT_WAR_TAKEN: u32 = 120;
/// District heat added when a rival raids a player district.
pub const DISTRICT_HEAT_RIVAL_RAID: u32 = 60;
/// Extra district heat added when guards shoot it out during a raid.
pub const DISTRICT_HEAT_GUARD_SHOOTOUT: u32 = 50;
/// Heat at which a district investigation starts.
pub const INVESTIGATION_START_HEAT: u32 = DISTRICT_HEAT_HOT_AT;
/// Days the patrols stage lasts before a warrant is issued.
pub const INVESTIGATION_PATROL_DAYS: u64 = 2;
/// Days the warrant stage lasts before a raid squad is assigned.
pub const INVESTIGATION_WARRANT_DAYS: u64 = 2;
/// Days the raid squad stage lasts before the raid hits.
pub const INVESTIGATION_RAID_SQUAD_DAYS: u64 = 1;
/// Days a lay-low order lasts.
pub const LAY_LOW_DAYS: u64 = 3;
/// Days before a new lay-low order can be given.
pub const LAY_LOW_COOLDOWN_DAYS: u64 = 5;
/// District heat cut immediately when the player starts laying low.
pub const LAY_LOW_HEAT_CUT: u32 = 200;
/// Days a lawyer retainer softens charges.
pub const LAWYER_RETAINER_DAYS: u64 = 5;
/// Days before another lawyer retainer can be paid.
pub const LAWYER_COOLDOWN_DAYS: u64 = 5;
/// Base cost of a lawyer retainer in cents.
pub const LAWYER_RETAINER_BASE_CENTS: i64 = 80_000;
/// Extra lawyer retainer cost per criminal rank step.
pub const LAWYER_RETAINER_RANK_CENTS: i64 = 20_000;
/// Extra lawyer retainer cost per notoriety point.
pub const LAWYER_RETAINER_NOTORIETY_CENTS: i64 = 3_000;
/// Days before another bribe can be paid.
pub const BRIBE_COOLDOWN_DAYS: u64 = 5;
/// Bribe cost per district heat point.
pub const BRIBE_HEAT_CENTS: i64 = 300;
/// Bribe cost per criminal rank step.
pub const BRIBE_RANK_CENTS: i64 = 60_000;
/// Bribe cost per notoriety point.
pub const BRIBE_NOTORIETY_CENTS: i64 = 8_000;
/// Base bribe cost for patrols, warrant and raid-squad officials.
pub const BRIBE_STAGE_BASE_CENTS: [i64; 3] = [150_000, 300_000, 500_000];
/// Lowest criminal rank index that can bribe each stage's official.
pub const BRIBE_STAGE_MIN_RANK_INDEX: [u8; 3] = [1, 2, 3];
/// Base cost of a jail lawyer motion.
pub const JAIL_LAWYER_BASE_CENTS: i64 = 60_000;
/// Extra jail lawyer cost per remaining jail day.
pub const JAIL_LAWYER_DAY_CENTS: i64 = 25_000;
/// Extra jail lawyer cost per criminal rank step.
pub const JAIL_LAWYER_RANK_CENTS: i64 = 10_000;
/// Extra jail lawyer cost per notoriety point.
pub const JAIL_LAWYER_NOTORIETY_CENTS: i64 = 2_000;
/// Days before another jail lawyer motion.
pub const JAIL_LAWYER_COOLDOWN_DAYS: u64 = 1;
/// Base cost of a fixer for early release.
pub const JAIL_FIXER_BASE_CENTS: i64 = 200_000;
/// Extra fixer cost per remaining jail day.
pub const JAIL_FIXER_DAY_CENTS: i64 = 100_000;
/// Extra fixer cost per notoriety point.
pub const JAIL_FIXER_NOTORIETY_CENTS: i64 = 10_000;
/// Days before another fixer payment.
pub const JAIL_FIXER_COOLDOWN_DAYS: u64 = 3;
/// Fixed cost to order the crew to keep businesses running while jailed.
pub const JAIL_CREW_COST_CENTS: i64 = 50_000;
/// Share of normal business income posted while jailed with the crew order.
pub const JAIL_CREW_INCOME_SHARE_BPS: i32 = 5_000;
/// Most recent police records kept.
pub const POLICE_LOG_CAP: usize = 30;
/// Notoriety needed to open tier 3 crimes.
pub const NOTORIETY_TIER3_MIN: u32 = 8;
/// Notoriety added when the player is arrested.
pub const NOTORIETY_ARREST_GAIN: u32 = 8;
/// Notoriety added when the player declares war.
pub const NOTORIETY_WAR_DECLARE_GAIN: u32 = 6;
/// Notoriety added when the player attacks a rival district.
pub const NOTORIETY_WAR_ATTACK_GAIN: u32 = 4;
/// Notoriety added when the player takes a rival district.
pub const NOTORIETY_WAR_TAKEN_GAIN: u32 = 6;
/// Notoriety added when a rival takes a player district.
pub const NOTORIETY_DISTRICT_LOST_GAIN: u32 = 5;
/// Highest notoriety value used for prices and gates.
pub const NOTORIETY_MAX: u32 = 100;

// ---------------------------------------------------------------------------
// Phase 14 run lifecycle
// ---------------------------------------------------------------------------

/// City control share (basis points) for Boss of the City (player) and the
/// rival loss race.
pub const CITY_CONTROL_WIN_BPS: i32 = 7_000;
/// Consecutive days at or above the Boss share needed for Boss of the City or
/// a rival victory.
pub const HOLD_DAYS_TO_WIN: u64 = 10;
/// Higher stretch goal: hold 90% of city district control for 20 days.
pub const STRETCH_CONTROL_BPS: i32 = 9_000;
/// Consecutive days at or above the stretch share needed for City Sovereign.
pub const STRETCH_HOLD_DAYS: u64 = 20;
/// A rival at or above this share is shown as a near-finish threat.
pub const RIVAL_WARNING_BPS: i32 = 6_500;
/// Consecutive days with no businesses, no districts and low cash before collapse.
pub const COLLAPSE_DAYS: u64 = 10;
/// Cash below this amount counts toward collapse, in cents ($1,000.00).
pub const COLLAPSE_CASH_CENTS: i64 = 100_000;
/// Jail days served inside one run before the run is lost.
pub const JAIL_LOSS_DAYS: u64 = 30;
/// Extra jail days a federal task force raid adds before lawyer softening.
pub const FEDERAL_RAID_JAIL_BONUS_DAYS: u64 = 4;
/// Extra shutdown days a federal task force raid adds to a business.
pub const FEDERAL_SHUTDOWN_BONUS_DAYS: u64 = 2;

/// One campaign milestone definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MilestoneDef {
    pub id: &'static str,
    pub title: &'static str,
    pub detail: &'static str,
    pub reward_cents: i64,
    pub reward_reputation: i32,
}

/// Ordered campaign milestones from first business to city control.
pub const MILESTONE_DEFS: &[MilestoneDef] = &[
    MilestoneDef {
        id: "first_business",
        title: "Open your first business",
        detail: "Own at least one operating business.",
        reward_cents: 0,
        reward_reputation: 1,
    },
    MilestoneDef {
        id: "first_district",
        title: "Control your first district",
        detail: "Hold at least one district with your crew.",
        reward_cents: 0,
        reward_reputation: 1,
    },
    MilestoneDef {
        id: "first_million",
        title: "Bank your first $1,000,000",
        detail: "Hold $1,000,000.00 in cash at once.",
        reward_cents: 2_500_000,
        reward_reputation: 5,
    },
    MilestoneDef {
        id: "war_take",
        title: "Win a war and take a district",
        detail: "Take a district from a rival while at war.",
        reward_cents: 0,
        reward_reputation: 4,
    },
    MilestoneDef {
        id: "clean_30",
        title: "Reach 30 days clean",
        detail: "Spend 30 days in a row without an arrest or jail time.",
        reward_cents: 200_000,
        reward_reputation: 2,
    },
    MilestoneDef {
        id: "survive_crackdown",
        title: "Survive a crackdown",
        detail: "Survive a police raid without being arrested.",
        reward_cents: 300_000,
        reward_reputation: 2,
    },
    MilestoneDef {
        id: "truce",
        title: "Sign a truce",
        detail: "Have a rival accept your truce offer.",
        reward_cents: 0,
        reward_reputation: 2,
    },
    MilestoneDef {
        id: "control_40",
        title: "Reach 40% city control",
        detail: "Hold 40% of city district control.",
        reward_cents: 500_000,
        reward_reputation: 5,
    },
    MilestoneDef {
        id: "boss_city",
        title: "Boss of the City",
        detail: "Hold 70% of city district control for 10 days in a row. Play continues.",
        reward_cents: 10_000_000,
        reward_reputation: 25,
    },
    MilestoneDef {
        id: "city_sovereign",
        title: "City Sovereign (stretch goal)",
        detail: "Hold 90% of city district control for 20 days in a row.",
        reward_cents: 25_000_000,
        reward_reputation: 50,
    },
];
