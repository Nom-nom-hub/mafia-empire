//! Validator tests: the seed pack passes, and every documented invalid case
//! is rejected with the exact field path.

use me_content::kinds::*;
use me_content::*;
use me_core::{CriminalRank, PropertyClass};

/// Assert that a pack has an issue at `path` whose message contains `needle`.
fn expect_issue(pack: &ContentPack, path: &str, needle: &str) {
    let issues = validate_pack(pack);
    assert!(
        issues
            .iter()
            .any(|issue| issue.path == path && issue.message.contains(needle)),
        "expected an issue at '{path}' containing '{needle}', got:\n{issues:#?}"
    );
}

/// Assert that a pack has no issue whose path starts with `prefix`.
fn expect_no_issue_under(pack: &ContentPack, prefix: &str) {
    let issues = validate_pack(pack);
    assert!(
        !issues.iter().any(|issue| issue.path.starts_with(prefix)),
        "expected no issue under '{prefix}', got:\n{issues:#?}"
    );
}

fn mutate_crime(change: impl FnOnce(&mut CrimeDef)) -> ContentPack {
    let mut pack = seed_pack();
    change(&mut pack.crimes[0]);
    pack
}

fn mutate_business(change: impl FnOnce(&mut BusinessDef)) -> ContentPack {
    let mut pack = seed_pack();
    change(&mut pack.businesses[0]);
    pack
}

fn mutate_property(change: impl FnOnce(&mut PropertyDef)) -> ContentPack {
    let mut pack = seed_pack();
    change(&mut pack.properties[0]);
    pack
}

fn mutate_item(change: impl FnOnce(&mut ItemDef)) -> ContentPack {
    let mut pack = seed_pack();
    change(&mut pack.items[0]);
    pack
}

fn mutate_vehicle(change: impl FnOnce(&mut VehicleDef)) -> ContentPack {
    let mut pack = seed_pack();
    change(&mut pack.vehicles[0]);
    pack
}

fn mutate_skill(change: impl FnOnce(&mut SkillDef)) -> ContentPack {
    let mut pack = seed_pack();
    change(&mut pack.skills[0]);
    pack
}

fn mutate_achievement(change: impl FnOnce(&mut AchievementDef)) -> ContentPack {
    let mut pack = seed_pack();
    change(&mut pack.achievements[0]);
    pack
}

fn mutate_event(change: impl FnOnce(&mut EventDef)) -> ContentPack {
    let mut pack = seed_pack();
    change(&mut pack.events[0]);
    pack
}

#[test]
fn seed_pack_is_valid() {
    let pack = seed_pack();
    let issues = validate_pack(&pack);
    assert!(issues.is_empty(), "seed pack issues:\n{issues:#?}");
    assert_eq!(pack.manifest.counts, pack.counts());
}

#[test]
fn seed_pack_round_trips_through_json_and_parses() {
    let pack = seed_pack();
    let json = serde_json::to_string(&pack).expect("serialize");
    let parsed = ContentPack::parse(&json).expect("parse");
    assert_eq!(parsed, pack);

    let hash = pack.hash().expect("hash");
    let reparsed_hash = parsed.hash().expect("hash");
    assert_eq!(hash, reparsed_hash);
    assert_eq!(hash.to_hex().len(), 64);
}

#[test]
fn pack_hash_changes_when_content_changes() {
    let base = seed_pack().hash().expect("hash");
    let changed = mutate_crime(|crime| crime.reward_xp += 1)
        .hash()
        .expect("hash");
    assert_ne!(base, changed);
    assert_eq!(base, seed_pack().hash().expect("hash"));
}

#[test]
fn duplicate_ids_are_rejected_for_every_kind() {
    macro_rules! push_duplicate {
        ($field:ident) => {{
            let mut pack = seed_pack();
            let count = pack.$field.len();
            let duplicate = pack.$field[0].clone();
            pack.$field.push(duplicate);
            let path = format!("{}[{}].id", stringify!($field), count);
            let issues = validate_pack(&pack);
            assert!(
                issues
                    .iter()
                    .any(|issue| issue.path == path && issue.message.contains("duplicate id")),
                "duplicate {} not detected at {path}:\n{issues:#?}",
                stringify!($field)
            );
        }};
    }
    push_duplicate!(cities);
    push_duplicate!(districts);
    push_duplicate!(crimes);
    push_duplicate!(businesses);
    push_duplicate!(properties);
    push_duplicate!(items);
    push_duplicate!(vehicles);
    push_duplicate!(skills);
    push_duplicate!(achievements);
    push_duplicate!(events);
    push_duplicate!(org_rank_templates);
    push_duplicate!(ai_org_templates);
}

#[test]
fn bad_id_formats_are_rejected() {
    let mut pack = seed_pack();
    pack.cities[0].id = "Vesper Bay".to_owned();
    expect_issue(&pack, "cities[0].id", "lowercase a-z");

    let mut pack = seed_pack();
    pack.cities[0].id = format!("a{}", "b".repeat(64));
    expect_issue(&pack, "cities[0].id", "1..=64");

    let mut pack = seed_pack();
    pack.cities[0].id = String::new();
    expect_issue(&pack, "cities[0].id", "lowercase a-z");

    let mut pack = seed_pack();
    pack.crimes[0].id = "pick-pocket".to_owned();
    expect_issue(&pack, "crimes[0].id", "lowercase a-z");
}

#[test]
fn empty_or_overlong_text_is_rejected() {
    let mut pack = seed_pack();
    pack.cities[0].name = "   ".to_owned();
    expect_issue(&pack, "cities[0].name", "must not be empty");

    let mut pack = seed_pack();
    pack.cities[0].description = String::new();
    expect_issue(&pack, "cities[0].description", "must not be empty");

    let mut pack = seed_pack();
    pack.crimes[0].name = "x".repeat(81);
    expect_issue(&pack, "crimes[0].name", "at most 80 characters");

    let mut pack = seed_pack();
    pack.crimes[0].description = "x".repeat(601);
    expect_issue(&pack, "crimes[0].description", "at most 600 characters");
}

#[test]
fn unknown_references_are_rejected() {
    let mut pack = seed_pack();
    pack.districts[0].city_id = "ghost_town".to_owned();
    expect_issue(&pack, "districts[0].city_id", "unknown city 'ghost_town'");

    let mut pack = seed_pack();
    pack.crimes[0].required_skill = Some("safe_cracking".to_owned());
    expect_issue(
        &pack,
        "crimes[0].required_skill",
        "unknown skill 'safe_cracking'",
    );

    let mut pack = seed_pack();
    pack.ai_org_templates[0].home_city = "nowhere".to_owned();
    expect_issue(
        &pack,
        "ai_org_templates[0].home_city",
        "unknown city 'nowhere'",
    );
}

#[test]
fn district_adjacency_rules() {
    // A district cannot border itself.
    let mut pack = seed_pack();
    pack.districts[0].adjacent = vec!["harbor_row".to_owned()];
    expect_issue(&pack, "districts[0].adjacent[0]", "border itself");

    // Unknown neighbor.
    let mut pack = seed_pack();
    pack.districts[0].adjacent = vec!["moon_base".to_owned()];
    expect_issue(
        &pack,
        "districts[0].adjacent[0]",
        "unknown district 'moon_base'",
    );

    // Duplicate neighbor.
    let mut pack = seed_pack();
    pack.districts[0].adjacent = vec!["lantern_quarter".to_owned(), "lantern_quarter".to_owned()];
    expect_issue(
        &pack,
        "districts[0].adjacent[1]",
        "duplicate adjacent district",
    );

    // Neighbor in another city.
    let mut pack = seed_pack();
    pack.cities.push(CityDef {
        id: "caldera_flats".to_owned(),
        name: "Caldera Flats".to_owned(),
        description: "Factory town of unions and rail yards.".to_owned(),
    });
    let mut other = pack.districts[1].clone();
    other.id = "foundry_row".to_owned();
    other.city_id = "caldera_flats".to_owned();
    other.name = "Foundry Row".to_owned();
    other.adjacent = Vec::new();
    pack.districts.push(other);
    pack.districts[0].adjacent = vec!["foundry_row".to_owned()];
    expect_issue(
        &pack,
        "districts[0].adjacent[0]",
        "is in a different city ('caldera_flats')",
    );
    // The new district itself is valid: only the cross-city edge is an issue.
    expect_no_issue_under(&pack, "districts[2]");
}

#[test]
fn every_city_needs_at_least_one_district() {
    let mut pack = seed_pack();
    pack.cities.push(CityDef {
        id: "empty_city".to_owned(),
        name: "Empty City".to_owned(),
        description: "A city nobody lives in.".to_owned(),
    });
    expect_issue(&pack, "cities[1].id", "has no districts");
}

#[test]
fn district_ranges_are_checked() {
    let district = |change: &dyn Fn(&mut DistrictDef)| {
        let mut pack = seed_pack();
        change(&mut pack.districts[0]);
        pack
    };
    expect_issue(
        &district(&|d| d.population = 0),
        "districts[0].population",
        "outside 1..=10000000",
    );
    expect_issue(
        &district(&|d| d.wealth_bps = 10_001),
        "districts[0].wealth_bps",
        "outside 0..=10000",
    );
    expect_issue(
        &district(&|d| d.crime_rate_bps = -1),
        "districts[0].crime_rate_bps",
        "outside 0..=10000",
    );
    expect_issue(
        &district(&|d| d.opportunity_bps = 10_001),
        "districts[0].opportunity_bps",
        "outside 0..=10000",
    );
    expect_issue(
        &district(&|d| d.base_influence_per_day = 100_001),
        "districts[0].base_influence_per_day",
        "outside 0..=100000",
    );
    expect_issue(
        &district(&|d| d.security_bps = 10_001),
        "districts[0].security_bps",
        "outside 0..=10000",
    );
    expect_issue(
        &district(&|d| d.police_precinct = 0),
        "districts[0].police_precinct",
        "outside 1..=1000",
    );
    expect_issue(
        &district(&|d| d.base_output_cents_per_day = -1),
        "districts[0].base_output_cents_per_day",
        "outside 0..=1000000000000",
    );
}

#[test]
fn crime_ranges_are_checked() {
    expect_issue(
        &mutate_crime(|c| c.tier = 0),
        "crimes[0].tier",
        "outside 1..=5",
    );
    expect_issue(
        &mutate_crime(|c| c.tier = 6),
        "crimes[0].tier",
        "outside 1..=5",
    );
    expect_issue(
        &mutate_crime(|c| c.difficulty = 0),
        "crimes[0].difficulty",
        "outside 1..=100",
    );
    expect_issue(
        &mutate_crime(|c| c.difficulty = 101),
        "crimes[0].difficulty",
        "outside 1..=100",
    );
    expect_issue(
        &mutate_crime(|c| c.base_success_bps = 10_001),
        "crimes[0].base_success_bps",
        "outside 0..=10000",
    );
    expect_issue(
        &mutate_crime(|c| c.base_success_bps = -1),
        "crimes[0].base_success_bps",
        "outside 0..=10000",
    );
    expect_issue(
        &mutate_crime(|c| c.energy_cost = 0),
        "crimes[0].energy_cost",
        "outside 1..=1000",
    );
    expect_issue(
        &mutate_crime(|c| c.cash_cost_cents = -1),
        "crimes[0].cash_cost_cents",
        "outside",
    );
    expect_issue(
        &mutate_crime(|c| c.duration_ticks = 0),
        "crimes[0].duration_ticks",
        "outside 1..=525600",
    );
    expect_issue(
        &mutate_crime(|c| c.cooldown_ticks = 525_601),
        "crimes[0].cooldown_ticks",
        "outside 0..=525600",
    );
    expect_issue(
        &mutate_crime(|c| {
            c.min_crew = 4;
            c.max_crew = 2;
        }),
        "crimes[0].min_crew",
        "above max_crew 2",
    );
    expect_issue(
        &mutate_crime(|c| c.max_crew = 21),
        "crimes[0].max_crew",
        "outside 0..=20",
    );
    expect_issue(
        &mutate_crime(|c| c.reward_cash_min_cents = -1),
        "crimes[0].reward_cash_min_cents",
        "outside",
    );
    expect_issue(
        &mutate_crime(|c| {
            c.reward_cash_min_cents = 9_000;
            c.reward_cash_max_cents = 1_000;
        }),
        "crimes[0].reward_cash_max_cents",
        "below min reward 9000",
    );
    expect_issue(
        &mutate_crime(|c| c.reward_xp = 1_000_001),
        "crimes[0].reward_xp",
        "outside 0..=1000000",
    );
    expect_issue(
        &mutate_crime(|c| c.heat_gain = 1_001),
        "crimes[0].heat_gain",
        "outside 0..=1000",
    );
    expect_issue(
        &mutate_crime(|c| c.evidence_points = 101),
        "crimes[0].evidence_points",
        "outside 0..=100",
    );
    expect_issue(
        &mutate_crime(|c| c.arrest_chance_bps = 10_001),
        "crimes[0].arrest_chance_bps",
        "outside 0..=10000",
    );
    expect_issue(
        &mutate_crime(|c| c.district_types = vec![DistrictType::Docks, DistrictType::Docks]),
        "crimes[0].district_types[1]",
        "duplicate district type",
    );
    // Empty district_types means "any district" and is valid.
    expect_no_issue_under(
        &mutate_crime(|c| c.district_types = Vec::new()),
        "crimes[0]",
    );
}

#[test]
fn business_ranges_are_checked() {
    expect_issue(
        &mutate_business(|b| b.purchase_cost_cents = 0),
        "businesses[0].purchase_cost_cents",
        "outside 1..=",
    );
    expect_issue(
        &mutate_business(|b| b.base_revenue_cents = 0),
        "businesses[0].base_revenue_cents",
        "outside 1..=",
    );
    expect_issue(
        &mutate_business(|b| b.base_upkeep_cents = -1),
        "businesses[0].base_upkeep_cents",
        "outside 0..=",
    );
    expect_issue(
        &mutate_business(|b| b.wage_cents_per_staff = -1),
        "businesses[0].wage_cents_per_staff",
        "outside 0..=",
    );
    expect_issue(
        &mutate_business(|b| b.required_staff = 0),
        "businesses[0].required_staff",
        "outside 1..=100",
    );
    expect_issue(
        &mutate_business(|b| b.required_staff = 101),
        "businesses[0].required_staff",
        "outside 1..=100",
    );
    expect_issue(
        &mutate_business(|b| {
            b.required_staff = 5;
            b.max_staff = 4;
        }),
        "businesses[0].max_staff",
        "below required_staff 5",
    );
    expect_issue(
        &mutate_business(|b| b.max_staff = 1_001),
        "businesses[0].max_staff",
        "outside 1..=1000",
    );
    expect_issue(
        &mutate_business(|b| b.heat_per_day = 501),
        "businesses[0].heat_per_day",
        "outside 0..=500",
    );
    expect_issue(
        &mutate_business(|b| b.district_types = vec![DistrictType::Docks, DistrictType::Docks]),
        "businesses[0].district_types[1]",
        "duplicate district type",
    );
}

#[test]
fn property_ranges_are_checked() {
    expect_issue(
        &mutate_property(|p| p.purchase_cost_cents = 0),
        "properties[0].purchase_cost_cents",
        "outside 1..=",
    );
    expect_issue(
        &mutate_property(|p| p.storage_units = 10_001),
        "properties[0].storage_units",
        "outside 0..=10000",
    );
    expect_issue(
        &mutate_property(|p| p.garage_slots = 21),
        "properties[0].garage_slots",
        "outside 0..=20",
    );
    expect_issue(
        &mutate_property(|p| p.crew_bunks = 51),
        "properties[0].crew_bunks",
        "outside 0..=50",
    );
    expect_issue(
        &mutate_property(|p| p.upgrade_tiers = 0),
        "properties[0].upgrade_tiers",
        "outside 1..=5",
    );
    expect_issue(
        &mutate_property(|p| p.upgrade_tiers = 6),
        "properties[0].upgrade_tiers",
        "outside 1..=5",
    );
    expect_issue(
        &mutate_property(|p| p.income_cents_per_day = -1),
        "properties[0].income_cents_per_day",
        "outside 0..=",
    );
    expect_issue(
        &mutate_property(|p| p.district_bonus_bps = 5_001),
        "properties[0].district_bonus_bps",
        "outside -5000..=5000",
    );
    expect_issue(
        &mutate_property(|p| p.police_resistance_bps = 5_001),
        "properties[0].police_resistance_bps",
        "outside 0..=5000",
    );
    expect_issue(
        &mutate_property(|p| p.district_types = vec![DistrictType::Docks, DistrictType::Docks]),
        "properties[0].district_types[1]",
        "duplicate district type",
    );
}

#[test]
fn item_slot_and_range_rules() {
    // Tool requires the Tool slot and cannot be stackable.
    expect_issue(
        &mutate_item(|i| i.slot = None),
        "items[0].slot",
        "Tool items must use slot Tool",
    );
    expect_issue(
        &mutate_item(|i| i.slot = Some(EquipmentSlot::Accessory)),
        "items[0].slot",
        "Tool items must use slot Tool",
    );
    expect_issue(
        &mutate_item(|i| i.stackable = true),
        "items[0].stackable",
        "cannot be stackable",
    );
    // Armor requires the Armor slot.
    let mut pack = seed_pack();
    pack.items[1].slot = Some(EquipmentSlot::Tool);
    expect_issue(&pack, "items[1].slot", "Armor items must use slot Armor");
    // Non-equipment kinds take no slot and may stack.
    let mut pack = seed_pack();
    let mut intel = pack.items[0].clone();
    intel.id = "dock_ledger".to_owned();
    intel.kind = ItemKind::Intel;
    intel.slot = None;
    intel.stackable = true;
    pack.items.push(intel);
    pack.manifest.counts = pack.counts();
    expect_no_issue_under(&pack, "items[2]");

    let mut pack = seed_pack();
    let mut intel = pack.items[0].clone();
    intel.id = "dock_ledger".to_owned();
    intel.kind = ItemKind::Intel;
    intel.slot = Some(EquipmentSlot::Tool);
    intel.stackable = true;
    pack.items.push(intel);
    pack.manifest.counts = pack.counts();
    expect_issue(&pack, "items[2].slot", "must not have a slot");

    // Value and modifier ranges.
    expect_issue(
        &mutate_item(|i| i.value_cents = 0),
        "items[0].value_cents",
        "outside 1..=",
    );
    expect_issue(
        &mutate_item(|i| i.crime_bonus_bps = 5_001),
        "items[0].crime_bonus_bps",
        "outside -5000..=5000",
    );
    expect_issue(
        &mutate_item(|i| i.heat_reduction_bps = -1),
        "items[0].heat_reduction_bps",
        "outside 0..=5000",
    );
}

#[test]
fn vehicle_ranges_are_checked() {
    expect_issue(
        &mutate_vehicle(|v| v.price_cents = 0),
        "vehicles[0].price_cents",
        "outside 1..=",
    );
    expect_issue(
        &mutate_vehicle(|v| v.speed = 0),
        "vehicles[0].speed",
        "outside 1..=100",
    );
    expect_issue(
        &mutate_vehicle(|v| v.cargo = 101),
        "vehicles[0].cargo",
        "outside 1..=100",
    );
    expect_issue(
        &mutate_vehicle(|v| v.armor = 0),
        "vehicles[0].armor",
        "outside 1..=100",
    );
    expect_issue(
        &mutate_vehicle(|v| v.stealth = 101),
        "vehicles[0].stealth",
        "outside 1..=100",
    );
    expect_issue(
        &mutate_vehicle(|v| v.crew_capacity = 0),
        "vehicles[0].crew_capacity",
        "outside 1..=10",
    );
    expect_issue(
        &mutate_vehicle(|v| v.crew_capacity = 11),
        "vehicles[0].crew_capacity",
        "outside 1..=10",
    );
    expect_issue(
        &mutate_vehicle(|v| v.upkeep_cents_per_day = -1),
        "vehicles[0].upkeep_cents_per_day",
        "outside 0..=",
    );
    expect_issue(
        &mutate_vehicle(|v| v.registration_risk_bps = 10_001),
        "vehicles[0].registration_risk_bps",
        "outside 0..=10000",
    );
}

#[test]
fn skill_tree_unlock_rules() {
    expect_issue(
        &mutate_skill(|s| s.max_rank = 0),
        "skills[0].max_rank",
        "outside 1..=5",
    );
    expect_issue(
        &mutate_skill(|s| s.max_rank = 6),
        "skills[0].max_rank",
        "outside 1..=5",
    );
    expect_issue(
        &mutate_skill(|s| s.bonus_bps_per_rank = 0),
        "skills[0].bonus_bps_per_rank",
        "outside 1..=5000",
    );
    expect_issue(
        &mutate_skill(|s| s.bonus_bps_per_rank = 5_001),
        "skills[0].bonus_bps_per_rank",
        "outside 1..=5000",
    );
    // Muscle, Shadow and Money are open at start.
    expect_issue(
        &mutate_skill(|s| s.unlock_rank = CriminalRank::Capo),
        "skills[0].unlock_rank",
        "open at start and must unlock at Civilian",
    );
    // Power opens at Capo, not before.
    let mut pack = seed_pack();
    let mut power = pack.skills[0].clone();
    power.id = "council_whispers".to_owned();
    power.tree = SkillTree::Power;
    power.unlock_rank = CriminalRank::Runner;
    pack.skills.push(power);
    pack.manifest.counts = pack.counts();
    expect_issue(
        &pack,
        "skills[2].unlock_rank",
        "Power skills must unlock at Capo or higher",
    );

    let mut pack = seed_pack();
    let mut power = pack.skills[0].clone();
    power.id = "council_whispers".to_owned();
    power.tree = SkillTree::Power;
    power.unlock_rank = CriminalRank::Capo;
    pack.skills.push(power);
    pack.manifest.counts = pack.counts();
    expect_no_issue_under(&pack, "skills[2]");
}

#[test]
fn achievement_ranges_are_checked() {
    expect_issue(
        &mutate_achievement(|a| a.metric = "Crimes Done".to_owned()),
        "achievements[0].metric",
        "snake_case record counter id",
    );
    expect_issue(
        &mutate_achievement(|a| a.target = 0),
        "achievements[0].target",
        "outside 1..=1000000000",
    );
    expect_issue(
        &mutate_achievement(|a| a.reward_xp = 0),
        "achievements[0].reward_xp",
        "outside 1..=10000000",
    );
    expect_issue(
        &mutate_achievement(|a| a.reward_cents = -1),
        "achievements[0].reward_cents",
        "outside 0..=",
    );
}

#[test]
fn event_ranges_are_checked() {
    expect_issue(
        &mutate_event(|e| e.weight = 0),
        "events[0].weight",
        "outside 1..=1000",
    );
    expect_issue(
        &mutate_event(|e| e.weight = 1_001),
        "events[0].weight",
        "outside 1..=1000",
    );
    expect_issue(
        &mutate_event(|e| e.cooldown_ticks = 525_601),
        "events[0].cooldown_ticks",
        "outside 0..=525600",
    );
    expect_issue(
        &mutate_event(|e| e.duration_ticks = 0),
        "events[0].duration_ticks",
        "outside 1..=525600",
    );
    expect_issue(
        &mutate_event(|e| e.unrest_delta_bps = 10_001),
        "events[0].unrest_delta_bps",
        "outside -10000..=10000",
    );
    expect_issue(
        &mutate_event(|e| e.heat_delta = 101),
        "events[0].heat_delta",
        "outside -100..=100",
    );
    expect_issue(
        &mutate_event(|e| e.cash_delta_bps = 10_001),
        "events[0].cash_delta_bps",
        "outside -10000..=10000",
    );
}

#[test]
fn org_rank_template_rules() {
    // Nine ranks is too few.
    let mut pack = seed_pack();
    pack.org_rank_templates[0].ranks.pop();
    expect_issue(
        &pack,
        "org_rank_templates[0].ranks",
        "needs 10..=20 ranks, got 9",
    );

    // No ranks at all: reports the count and does not panic.
    let mut pack = seed_pack();
    pack.org_rank_templates[0].ranks.clear();
    expect_issue(
        &pack,
        "org_rank_templates[0].ranks",
        "needs 10..=20 ranks, got 0",
    );

    // Duplicate rank id inside the template.
    let mut pack = seed_pack();
    let duplicate = pack.org_rank_templates[0].ranks[0].clone();
    pack.org_rank_templates[0].ranks.push(duplicate);
    expect_issue(
        &pack,
        "org_rank_templates[0].ranks[10].id",
        "duplicate id 'associate'",
    );

    // The Leader rank must carry every permission.
    let mut pack = seed_pack();
    pack.org_rank_templates[0].ranks[9]
        .permissions
        .retain(|permission| *permission != OrgPermission::DeclareWar);
    expect_issue(
        &pack,
        "org_rank_templates[0].ranks[9].permissions",
        "must carry every permission",
    );

    // Duplicate permission inside one rank.
    let mut pack = seed_pack();
    pack.org_rank_templates[0].ranks[0]
        .permissions
        .push(OrgPermission::Invite);
    expect_issue(
        &pack,
        "org_rank_templates[0].ranks[0].permissions[1]",
        "duplicate permission",
    );

    // A rank with an empty name is rejected.
    let mut pack = seed_pack();
    pack.org_rank_templates[0].ranks[2].name = String::new();
    expect_issue(
        &pack,
        "org_rank_templates[0].ranks[2].name",
        "must not be empty",
    );
}

#[test]
fn ai_org_template_rules() {
    let mutate = |change: &dyn Fn(&mut AiOrgTemplateDef)| {
        let mut pack = seed_pack();
        change(&mut pack.ai_org_templates[0]);
        pack
    };
    expect_issue(
        &mutate(&|t| t.preferred_industries.clear()),
        "ai_org_templates[0].preferred_industries",
        "at least one preferred industry",
    );
    expect_issue(
        &mutate(&|t| t.preferred_industries = vec![Industry::Retail, Industry::Retail]),
        "ai_org_templates[0].preferred_industries[1]",
        "duplicate industry",
    );
    expect_issue(
        &mutate(&|t| t.starting_cash_cents = 0),
        "ai_org_templates[0].starting_cash_cents",
        "outside 1..=",
    );
}

#[test]
fn manifest_problems_are_reported_with_paths() {
    // Declared counts disagree with the actual definitions.
    let mut pack = seed_pack();
    pack.manifest.counts.cities = 5;
    expect_issue(
        &pack,
        "manifest.counts.cities",
        "manifest says 5 but the pack has 1",
    );

    // Format version, content version and rules version.
    let mut pack = seed_pack();
    pack.manifest.format_version = 2;
    expect_issue(
        &pack,
        "manifest.format_version",
        "unsupported format version 2",
    );

    let mut pack = seed_pack();
    pack.manifest.content_version = "one".to_owned();
    expect_issue(&pack, "manifest.content_version", "major.minor.patch");

    let mut pack = seed_pack();
    pack.manifest.rules_version = 0;
    expect_issue(&pack, "manifest.rules_version", "1 or higher");

    // An empty definition list is reported, not silently accepted.
    let mut pack = seed_pack();
    pack.crimes.clear();
    pack.manifest.counts.crimes = 0;
    expect_issue(&pack, "crimes", "no crimes definitions");
}

#[test]
fn parse_reports_every_issue_at_once() {
    let mut pack = seed_pack();
    pack.crimes[0].tier = 9;
    pack.businesses[0].purchase_cost_cents = 0;
    let json = serde_json::to_string(&pack).expect("serialize");

    match ContentPack::parse(&json) {
        Err(ContentError::Invalid(issues)) => {
            assert_eq!(issues.len(), 2, "issues: {issues:#?}");
            assert!(issues.iter().any(|issue| issue.path == "crimes[0].tier"));
            assert!(
                issues
                    .iter()
                    .any(|issue| issue.path == "businesses[0].purchase_cost_cents")
            );
            let text = ContentError::Invalid(issues).to_string();
            assert!(text.contains("crimes[0].tier"), "text: {text}");
        }
        other => panic!("expected Invalid, got {other:?}"),
    }
}

#[test]
fn parse_rejects_unknown_fields_and_lists_more_issues() {
    // Unknown field anywhere in the pack is a JSON error (typos never default).
    let mut value = serde_json::to_value(seed_pack()).expect("value");
    value["crimes"][0]["surprise"] = serde_json::json!(true);
    assert!(matches!(
        ContentPack::parse(&value.to_string()),
        Err(ContentError::Json(_))
    ));

    // More than three issues: the message stays short and counts the rest.
    let mut pack = seed_pack();
    pack.crimes[0].tier = 9;
    pack.crimes[0].difficulty = 0;
    pack.crimes[0].heat_gain = 5_000;
    pack.crimes[0].reward_xp = 9_000_000;
    pack.crimes[0].energy_cost = 0;
    let json = serde_json::to_string(&pack).expect("serialize");
    match ContentPack::parse(&json) {
        Err(error @ ContentError::Invalid(_)) => {
            let text = error.to_string();
            assert!(text.contains("and 2 more"), "text: {text}");
        }
        other => panic!("expected Invalid, got {other:?}"),
    }
}

#[test]
fn every_property_class_is_available_in_the_schema() {
    // Sanity check that the schema reuses the me-core class list.
    let ids: Vec<&str> = me_core::ALL_PROPERTY_CLASSES
        .iter()
        .map(|class| class.id())
        .collect();
    assert_eq!(ids.len(), 9);
    let pack = seed_pack();
    let class_of = |id: &str| {
        pack.properties
            .iter()
            .find(|property| property.id == id)
            .map(|property| property.class)
    };
    assert_eq!(class_of("lantern_rentals"), Some(PropertyClass::Apartment));
    assert_eq!(class_of("walkup_apartment"), Some(PropertyClass::Apartment));
    assert_eq!(
        class_of("waterfront_safehouse"),
        Some(PropertyClass::Safehouse)
    );
}

#[test]
fn business_roles_are_validated() {
    let empty = mutate_business(|business| business.roles.clear());
    expect_issue(&empty, "businesses[0].roles", "at least one staff role");

    let duplicate = mutate_business(|business| {
        let role = business.roles[0].clone();
        business.roles[1].id = role.id;
    });
    expect_issue(&duplicate, "businesses[0].roles[1].id", "duplicate role id");

    let zero_effect = mutate_business(|business| business.roles[0].effect_bps = 0);
    expect_issue(
        &zero_effect,
        "businesses[0].roles[0].effect_bps",
        "outside 1..=2500",
    );

    let huge_effect = mutate_business(|business| business.roles[0].effect_bps = 2_501);
    expect_issue(
        &huge_effect,
        "businesses[0].roles[0].effect_bps",
        "outside 1..=2500",
    );

    let zero_cap = mutate_business(|business| business.roles[0].max_staff = 0);
    expect_issue(
        &zero_cap,
        "businesses[0].roles[0].max_staff",
        "outside 1..=100",
    );

    let low_caps = mutate_business(|business| {
        business.max_staff = 10;
        business.roles = vec![BusinessRoleDef {
            id: "front_of_house".to_owned(),
            name: "Front of House".to_owned(),
            description: "Runs the floor and keeps paying customers coming back.".to_owned(),
            wage_cents_per_day: 1_800,
            effect: BusinessRoleEffect::Revenue,
            effect_bps: 500,
            max_staff: 2,
        }];
    });
    expect_issue(
        &low_caps,
        "businesses[0].roles",
        "role caps add up to 2, below max_staff 10",
    );
}
