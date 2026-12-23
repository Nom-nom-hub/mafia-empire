//! Whole-pack validation. Every problem is reported with a path, so a content
//! author can find the exact field. Validation collects all issues; it does
//! not stop at the first one.

use std::collections::{BTreeMap, BTreeSet};

use me_core::CriminalRank;

use crate::kinds::*;
use crate::{CONTENT_FORMAT_VERSION, ContentCounts, ContentIssue};

const MAX_ID_CHARS: usize = 64;
const MAX_NAME_CHARS: usize = 80;
const MAX_DESCRIPTION_CHARS: usize = 600;
/// Longest accepted duration or cooldown: one world year of ticks.
const MAX_DURATION_TICKS: i64 = 525_600;
/// Upper bound for a daily cash amount in content: $10 billion.
const MAX_DAILY_CENTS: i64 = 1_000_000_000_000;

/// Validate a full content pack. An empty result means the pack is valid.
pub fn validate_pack(pack: &ContentPack) -> Vec<ContentIssue> {
    let mut issues = Vec::new();
    validate_manifest(pack, &mut issues);

    let city_ids = check_ids(
        "cities",
        pack.cities
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.id.as_str())),
        &mut issues,
    );
    for (index, city) in pack.cities.iter().enumerate() {
        let base = format!("cities[{index}]");
        check_text(&base, "name", &city.name, MAX_NAME_CHARS, &mut issues);
        check_description(&base, &city.description, &mut issues);
    }

    let district_ids = check_ids(
        "districts",
        pack.districts
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.id.as_str())),
        &mut issues,
    );
    for (index, district) in pack.districts.iter().enumerate() {
        validate_district(
            &format!("districts[{index}]"),
            district,
            &city_ids,
            &district_ids,
            &pack.districts,
            &mut issues,
        );
    }
    // Every city must have at least one district.
    let used_cities: BTreeSet<&str> = pack
        .districts
        .iter()
        .map(|district| district.city_id.as_str())
        .collect();
    for (index, city) in pack.cities.iter().enumerate() {
        if is_valid_id(&city.id) && !used_cities.contains(city.id.as_str()) {
            issues.push(ContentIssue::new(
                format!("cities[{index}].id"),
                format!("city '{}' has no districts", city.id),
            ));
        }
    }

    let skill_ids = check_ids(
        "skills",
        pack.skills
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.id.as_str())),
        &mut issues,
    );

    check_ids(
        "crimes",
        pack.crimes
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.id.as_str())),
        &mut issues,
    );
    for (index, crime) in pack.crimes.iter().enumerate() {
        validate_crime(&format!("crimes[{index}]"), crime, &skill_ids, &mut issues);
    }

    check_ids(
        "businesses",
        pack.businesses
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.id.as_str())),
        &mut issues,
    );
    for (index, business) in pack.businesses.iter().enumerate() {
        validate_business(&format!("businesses[{index}]"), business, &mut issues);
    }

    check_ids(
        "properties",
        pack.properties
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.id.as_str())),
        &mut issues,
    );
    for (index, property) in pack.properties.iter().enumerate() {
        validate_property(&format!("properties[{index}]"), property, &mut issues);
    }

    check_ids(
        "items",
        pack.items
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.id.as_str())),
        &mut issues,
    );
    for (index, item) in pack.items.iter().enumerate() {
        validate_item(&format!("items[{index}]"), item, &mut issues);
    }

    check_ids(
        "vehicles",
        pack.vehicles
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.id.as_str())),
        &mut issues,
    );
    for (index, vehicle) in pack.vehicles.iter().enumerate() {
        validate_vehicle(&format!("vehicles[{index}]"), vehicle, &mut issues);
    }

    for (index, skill) in pack.skills.iter().enumerate() {
        validate_skill(&format!("skills[{index}]"), skill, &mut issues);
    }

    check_ids(
        "achievements",
        pack.achievements
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.id.as_str())),
        &mut issues,
    );
    for (index, achievement) in pack.achievements.iter().enumerate() {
        validate_achievement(&format!("achievements[{index}]"), achievement, &mut issues);
    }

    check_ids(
        "events",
        pack.events
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.id.as_str())),
        &mut issues,
    );
    for (index, event) in pack.events.iter().enumerate() {
        validate_event(&format!("events[{index}]"), event, &mut issues);
    }

    check_ids(
        "org_rank_templates",
        pack.org_rank_templates
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.id.as_str())),
        &mut issues,
    );
    for (index, template) in pack.org_rank_templates.iter().enumerate() {
        validate_org_rank_template(
            &format!("org_rank_templates[{index}]"),
            template,
            &mut issues,
        );
    }

    check_ids(
        "ai_org_templates",
        pack.ai_org_templates
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.id.as_str())),
        &mut issues,
    );
    for (index, template) in pack.ai_org_templates.iter().enumerate() {
        validate_ai_org_template(
            &format!("ai_org_templates[{index}]"),
            template,
            &city_ids,
            &mut issues,
        );
    }

    issues
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

/// True for a non-empty id of up to 64 characters: lowercase a-z, 0-9, `_`.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.chars().count() <= MAX_ID_CHARS
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn is_semver_triplet(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

/// Check ids for format and uniqueness. Returns the set of valid ids.
fn check_ids<'a>(
    kind: &str,
    items: impl Iterator<Item = (usize, &'a str)>,
    issues: &mut Vec<ContentIssue>,
) -> BTreeSet<String> {
    let mut position: BTreeMap<&str, usize> = BTreeMap::new();
    let mut valid = BTreeSet::new();
    for (index, id) in items {
        if !is_valid_id(id) {
            issues.push(ContentIssue::new(
                format!("{kind}[{index}].id"),
                format!(
                    "id '{id}' must be 1..={MAX_ID_CHARS} characters of lowercase a-z, 0-9 and underscore"
                ),
            ));
        } else if let Some(first) = position.get(id) {
            issues.push(ContentIssue::new(
                format!("{kind}[{index}].id"),
                format!("duplicate id '{id}' (already used at {kind}[{first}])"),
            ));
        } else {
            position.insert(id, index);
            valid.insert(id.to_owned());
        }
    }
    valid
}

fn check_text(
    base: &str,
    field: &str,
    value: &str,
    max_chars: usize,
    issues: &mut Vec<ContentIssue>,
) {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        issues.push(ContentIssue::new(
            format!("{base}.{field}"),
            "must not be empty",
        ));
    } else if value.chars().count() > max_chars {
        issues.push(ContentIssue::new(
            format!("{base}.{field}"),
            format!("must be at most {max_chars} characters"),
        ));
    }
}

fn check_description(base: &str, value: &str, issues: &mut Vec<ContentIssue>) {
    check_text(base, "description", value, MAX_DESCRIPTION_CHARS, issues);
}

fn check_range(path: String, value: i64, min: i64, max: i64, issues: &mut Vec<ContentIssue>) {
    if !(min..=max).contains(&value) {
        issues.push(ContentIssue::new(
            path,
            format!("value {value} is outside {min}..={max}"),
        ));
    }
}

fn check_unique_values<T: PartialEq + std::fmt::Debug>(
    path: &str,
    values: &[T],
    what: &str,
    issues: &mut Vec<ContentIssue>,
) {
    for (index, value) in values.iter().enumerate() {
        if values[..index].contains(value) {
            issues.push(ContentIssue::new(
                format!("{path}[{index}]"),
                format!("duplicate {what} {value:?}"),
            ));
        }
    }
}

// ---------------------------------------------------------------------------
// Manifest
// ---------------------------------------------------------------------------

fn validate_manifest(pack: &ContentPack, issues: &mut Vec<ContentIssue>) {
    let manifest = &pack.manifest;
    if manifest.format_version != CONTENT_FORMAT_VERSION {
        issues.push(ContentIssue::new(
            "manifest.format_version",
            format!(
                "unsupported format version {}; this build supports {CONTENT_FORMAT_VERSION}",
                manifest.format_version
            ),
        ));
    }
    if !is_semver_triplet(&manifest.content_version) {
        issues.push(ContentIssue::new(
            "manifest.content_version",
            format!(
                "content_version must be major.minor.patch with numbers only, got '{}'",
                manifest.content_version
            ),
        ));
    }
    if manifest.rules_version == 0 {
        issues.push(ContentIssue::new(
            "manifest.rules_version",
            "rules_version must be 1 or higher",
        ));
    }
    let declared = manifest.counts.as_pairs();
    let actual = ContentCounts::of(pack).as_pairs();
    for ((name, declared), (_, real)) in declared.into_iter().zip(actual) {
        if declared != real {
            issues.push(ContentIssue::new(
                format!("manifest.counts.{name}"),
                format!("manifest says {declared} but the pack has {real}"),
            ));
        }
        if real == 0 {
            issues.push(ContentIssue::new(
                name,
                format!("the pack has no {name} definitions"),
            ));
        }
    }
}

// ---------------------------------------------------------------------------
// Per-kind validators
// ---------------------------------------------------------------------------

fn validate_district(
    base: &str,
    district: &DistrictDef,
    city_ids: &BTreeSet<String>,
    district_ids: &BTreeSet<String>,
    districts: &[DistrictDef],
    issues: &mut Vec<ContentIssue>,
) {
    check_text(base, "name", &district.name, MAX_NAME_CHARS, issues);
    check_description(base, &district.description, issues);
    if !city_ids.contains(&district.city_id) {
        issues.push(ContentIssue::new(
            format!("{base}.city_id"),
            format!("unknown city '{}'", district.city_id),
        ));
    }
    check_range(
        format!("{base}.population"),
        i64::from(district.population),
        1,
        10_000_000,
        issues,
    );
    check_range(
        format!("{base}.wealth_bps"),
        i64::from(district.wealth_bps),
        0,
        10_000,
        issues,
    );
    check_range(
        format!("{base}.crime_rate_bps"),
        i64::from(district.crime_rate_bps),
        0,
        10_000,
        issues,
    );
    check_range(
        format!("{base}.opportunity_bps"),
        i64::from(district.opportunity_bps),
        0,
        10_000,
        issues,
    );
    check_range(
        format!("{base}.base_influence_per_day"),
        i64::from(district.base_influence_per_day),
        0,
        100_000,
        issues,
    );
    check_range(
        format!("{base}.security_bps"),
        i64::from(district.security_bps),
        0,
        10_000,
        issues,
    );
    check_range(
        format!("{base}.police_precinct"),
        i64::from(district.police_precinct),
        1,
        1_000,
        issues,
    );
    check_range(
        format!("{base}.base_output_cents_per_day"),
        district.base_output_cents_per_day,
        0,
        MAX_DAILY_CENTS,
        issues,
    );
    check_range(
        format!("{base}.claim_cost_cents"),
        district.claim_cost_cents,
        1,
        MAX_DAILY_CENTS,
        issues,
    );
    check_range(
        format!("{base}.city_share_bps"),
        i64::from(district.city_share_bps),
        1,
        10_000,
        issues,
    );
    check_unique_values(
        &format!("{base}.adjacent"),
        &district.adjacent,
        "adjacent district",
        issues,
    );
    for (index, neighbor_id) in district.adjacent.iter().enumerate() {
        let path = format!("{base}.adjacent[{index}]");
        if neighbor_id == &district.id {
            issues.push(ContentIssue::new(path, "a district cannot border itself"));
        } else if !district_ids.contains(neighbor_id) {
            issues.push(ContentIssue::new(
                path,
                format!("unknown district '{neighbor_id}'"),
            ));
        } else if let Some(neighbor) = districts.iter().find(|d| &d.id == neighbor_id)
            && neighbor.city_id != district.city_id
        {
            issues.push(ContentIssue::new(
                path,
                format!(
                    "adjacent district '{neighbor_id}' is in a different city ('{}')",
                    neighbor.city_id
                ),
            ));
        }
    }
}

fn validate_crime(
    base: &str,
    crime: &CrimeDef,
    skill_ids: &BTreeSet<String>,
    issues: &mut Vec<ContentIssue>,
) {
    check_text(base, "name", &crime.name, MAX_NAME_CHARS, issues);
    check_description(base, &crime.description, issues);
    check_range(format!("{base}.tier"), i64::from(crime.tier), 1, 5, issues);
    check_range(
        format!("{base}.difficulty"),
        i64::from(crime.difficulty),
        1,
        100,
        issues,
    );
    check_range(
        format!("{base}.base_success_bps"),
        i64::from(crime.base_success_bps),
        0,
        10_000,
        issues,
    );
    check_range(
        format!("{base}.energy_cost"),
        i64::from(crime.energy_cost),
        1,
        1_000,
        issues,
    );
    check_range(
        format!("{base}.cash_cost_cents"),
        crime.cash_cost_cents,
        0,
        MAX_DAILY_CENTS,
        issues,
    );
    check_range(
        format!("{base}.duration_ticks"),
        i64::from(crime.duration_ticks),
        1,
        MAX_DURATION_TICKS,
        issues,
    );
    check_range(
        format!("{base}.cooldown_ticks"),
        i64::from(crime.cooldown_ticks),
        0,
        MAX_DURATION_TICKS,
        issues,
    );
    check_range(
        format!("{base}.min_crew"),
        i64::from(crime.min_crew),
        0,
        20,
        issues,
    );
    check_range(
        format!("{base}.max_crew"),
        i64::from(crime.max_crew),
        0,
        20,
        issues,
    );
    if crime.min_crew > crime.max_crew {
        issues.push(ContentIssue::new(
            format!("{base}.min_crew"),
            format!(
                "min_crew {} is above max_crew {}",
                crime.min_crew, crime.max_crew
            ),
        ));
    }
    check_range(
        format!("{base}.reward_cash_min_cents"),
        crime.reward_cash_min_cents,
        0,
        MAX_DAILY_CENTS,
        issues,
    );
    check_range(
        format!("{base}.reward_cash_max_cents"),
        crime.reward_cash_max_cents,
        0,
        MAX_DAILY_CENTS,
        issues,
    );
    if crime.reward_cash_max_cents < crime.reward_cash_min_cents {
        issues.push(ContentIssue::new(
            format!("{base}.reward_cash_max_cents"),
            format!(
                "max reward {} is below min reward {}",
                crime.reward_cash_max_cents, crime.reward_cash_min_cents
            ),
        ));
    }
    check_range(
        format!("{base}.reward_xp"),
        i64::from(crime.reward_xp),
        0,
        1_000_000,
        issues,
    );
    check_range(
        format!("{base}.heat_gain"),
        i64::from(crime.heat_gain),
        0,
        1_000,
        issues,
    );
    check_range(
        format!("{base}.evidence_points"),
        i64::from(crime.evidence_points),
        0,
        100,
        issues,
    );
    check_range(
        format!("{base}.arrest_chance_bps"),
        i64::from(crime.arrest_chance_bps),
        0,
        10_000,
        issues,
    );
    check_unique_values(
        &format!("{base}.district_types"),
        &crime.district_types,
        "district type",
        issues,
    );
    if let Some(skill_id) = &crime.required_skill
        && !skill_ids.contains(skill_id)
    {
        issues.push(ContentIssue::new(
            format!("{base}.required_skill"),
            format!("unknown skill '{skill_id}'"),
        ));
    }
}

fn validate_business(base: &str, business: &BusinessDef, issues: &mut Vec<ContentIssue>) {
    check_text(base, "name", &business.name, MAX_NAME_CHARS, issues);
    check_description(base, &business.description, issues);
    check_range(
        format!("{base}.purchase_cost_cents"),
        business.purchase_cost_cents,
        1,
        MAX_DAILY_CENTS,
        issues,
    );
    check_range(
        format!("{base}.base_revenue_cents"),
        business.base_revenue_cents,
        1,
        MAX_DAILY_CENTS,
        issues,
    );
    check_range(
        format!("{base}.base_upkeep_cents"),
        business.base_upkeep_cents,
        0,
        MAX_DAILY_CENTS,
        issues,
    );
    check_range(
        format!("{base}.wage_cents_per_staff"),
        business.wage_cents_per_staff,
        0,
        MAX_DAILY_CENTS,
        issues,
    );
    check_range(
        format!("{base}.required_staff"),
        i64::from(business.required_staff),
        1,
        100,
        issues,
    );
    check_range(
        format!("{base}.max_staff"),
        i64::from(business.max_staff),
        1,
        1_000,
        issues,
    );
    if business.max_staff < business.required_staff {
        issues.push(ContentIssue::new(
            format!("{base}.max_staff"),
            format!(
                "max_staff {} is below required_staff {}",
                business.max_staff, business.required_staff
            ),
        ));
    }
    if business.roles.is_empty() {
        issues.push(ContentIssue::new(
            format!("{base}.roles"),
            "business must define at least one staff role",
        ));
    }
    let mut seen_roles: Vec<&str> = Vec::new();
    let mut role_cap_total: u32 = 0;
    for (index, role) in business.roles.iter().enumerate() {
        let role_base = format!("{base}.roles[{index}]");
        if seen_roles.contains(&role.id.as_str()) {
            issues.push(ContentIssue::new(
                format!("{role_base}.id"),
                format!("duplicate role id '{}'", role.id),
            ));
        }
        seen_roles.push(role.id.as_str());
        check_text(&role_base, "name", &role.name, MAX_NAME_CHARS, issues);
        check_description(&role_base, &role.description, issues);
        check_range(
            format!("{role_base}.wage_cents_per_day"),
            role.wage_cents_per_day,
            0,
            MAX_DAILY_CENTS,
            issues,
        );
        check_range(
            format!("{role_base}.effect_bps"),
            i64::from(role.effect_bps),
            1,
            2_500,
            issues,
        );
        check_range(
            format!("{role_base}.max_staff"),
            i64::from(role.max_staff),
            1,
            100,
            issues,
        );
        role_cap_total = role_cap_total.saturating_add(role.max_staff);
    }
    if !business.roles.is_empty() && role_cap_total < business.max_staff {
        issues.push(ContentIssue::new(
            format!("{base}.roles"),
            format!(
                "role caps add up to {role_cap_total}, below max_staff {}",
                business.max_staff
            ),
        ));
    }
    if business.upgrade_tiers.len() != 3 {
        issues.push(ContentIssue::new(
            format!("{base}.upgrade_tiers"),
            format!(
                "business must define exactly 3 upgrade tiers, got {}",
                business.upgrade_tiers.len()
            ),
        ));
    }
    let mut last_revenue_bps = 10_000;
    for (index, tier) in business.upgrade_tiers.iter().enumerate() {
        let tier_base = format!("{base}.upgrade_tiers[{index}]");
        check_range(
            format!("{tier_base}.cost_cents"),
            tier.cost_cents,
            1,
            MAX_DAILY_CENTS,
            issues,
        );
        check_range(
            format!("{tier_base}.revenue_bps"),
            i64::from(tier.revenue_bps),
            i64::from(last_revenue_bps) + 1,
            30_000,
            issues,
        );
        if tier.revenue_bps > last_revenue_bps {
            last_revenue_bps = tier.revenue_bps;
        }
    }
    check_range(
        format!("{base}.heat_per_day"),
        i64::from(business.heat_per_day),
        0,
        500,
        issues,
    );
    check_unique_values(
        &format!("{base}.district_types"),
        &business.district_types,
        "district type",
        issues,
    );
}

fn validate_property(base: &str, property: &PropertyDef, issues: &mut Vec<ContentIssue>) {
    check_text(base, "name", &property.name, MAX_NAME_CHARS, issues);
    check_description(base, &property.description, issues);
    check_range(
        format!("{base}.purchase_cost_cents"),
        property.purchase_cost_cents,
        1,
        MAX_DAILY_CENTS,
        issues,
    );
    check_range(
        format!("{base}.storage_units"),
        i64::from(property.storage_units),
        0,
        10_000,
        issues,
    );
    check_range(
        format!("{base}.garage_slots"),
        i64::from(property.garage_slots),
        0,
        20,
        issues,
    );
    check_range(
        format!("{base}.crew_bunks"),
        i64::from(property.crew_bunks),
        0,
        50,
        issues,
    );
    check_range(
        format!("{base}.upgrade_tiers"),
        i64::from(property.upgrade_tiers),
        1,
        5,
        issues,
    );
    check_range(
        format!("{base}.income_cents_per_day"),
        property.income_cents_per_day,
        0,
        MAX_DAILY_CENTS,
        issues,
    );
    check_range(
        format!("{base}.district_bonus_bps"),
        i64::from(property.district_bonus_bps),
        -5_000,
        5_000,
        issues,
    );
    check_range(
        format!("{base}.police_resistance_bps"),
        i64::from(property.police_resistance_bps),
        0,
        5_000,
        issues,
    );
    check_unique_values(
        &format!("{base}.district_types"),
        &property.district_types,
        "district type",
        issues,
    );
}

fn validate_item(base: &str, item: &ItemDef, issues: &mut Vec<ContentIssue>) {
    check_text(base, "name", &item.name, MAX_NAME_CHARS, issues);
    check_description(base, &item.description, issues);
    let required_slot = match item.kind {
        ItemKind::Weapon => Some(EquipmentSlot::Weapon),
        ItemKind::Armor => Some(EquipmentSlot::Armor),
        ItemKind::Tool => Some(EquipmentSlot::Tool),
        ItemKind::Clothing => Some(EquipmentSlot::Accessory),
        ItemKind::Intel
        | ItemKind::Blueprint
        | ItemKind::Contact
        | ItemKind::Consumable
        | ItemKind::Luxury
        | ItemKind::Contraband => None,
    };
    if item.slot != required_slot {
        let message = match required_slot {
            Some(slot) => format!("{:?} items must use slot {slot:?}", item.kind),
            None => format!("{:?} items must not have a slot", item.kind),
        };
        issues.push(ContentIssue::new(format!("{base}.slot"), message));
    }
    if item.stackable && required_slot.is_some() {
        issues.push(ContentIssue::new(
            format!("{base}.stackable"),
            "equipped item kinds cannot be stackable",
        ));
    }
    check_range(
        format!("{base}.value_cents"),
        item.value_cents,
        1,
        MAX_DAILY_CENTS,
        issues,
    );
    check_range(
        format!("{base}.crime_bonus_bps"),
        i64::from(item.crime_bonus_bps),
        -5_000,
        5_000,
        issues,
    );
    check_range(
        format!("{base}.heat_reduction_bps"),
        i64::from(item.heat_reduction_bps),
        0,
        5_000,
        issues,
    );
}

fn validate_vehicle(base: &str, vehicle: &VehicleDef, issues: &mut Vec<ContentIssue>) {
    check_text(base, "name", &vehicle.name, MAX_NAME_CHARS, issues);
    check_description(base, &vehicle.description, issues);
    check_range(
        format!("{base}.price_cents"),
        vehicle.price_cents,
        1,
        MAX_DAILY_CENTS,
        issues,
    );
    for (field, value) in [
        ("speed", vehicle.speed),
        ("cargo", vehicle.cargo),
        ("armor", vehicle.armor),
        ("stealth", vehicle.stealth),
    ] {
        check_range(format!("{base}.{field}"), i64::from(value), 1, 100, issues);
    }
    check_range(
        format!("{base}.crew_capacity"),
        i64::from(vehicle.crew_capacity),
        1,
        10,
        issues,
    );
    check_range(
        format!("{base}.upkeep_cents_per_day"),
        vehicle.upkeep_cents_per_day,
        0,
        MAX_DAILY_CENTS,
        issues,
    );
    check_range(
        format!("{base}.registration_risk_bps"),
        i64::from(vehicle.registration_risk_bps),
        0,
        10_000,
        issues,
    );
}

fn validate_skill(base: &str, skill: &SkillDef, issues: &mut Vec<ContentIssue>) {
    check_text(base, "name", &skill.name, MAX_NAME_CHARS, issues);
    check_description(base, &skill.description, issues);
    check_range(
        format!("{base}.max_rank"),
        i64::from(skill.max_rank),
        1,
        5,
        issues,
    );
    check_range(
        format!("{base}.bonus_bps_per_rank"),
        i64::from(skill.bonus_bps_per_rank),
        1,
        5_000,
        issues,
    );
    // Three trees are open at start; the Power tree opens at Capo.
    match skill.tree {
        SkillTree::Power => {
            if !skill.unlock_rank.at_least(CriminalRank::Capo) {
                issues.push(ContentIssue::new(
                    format!("{base}.unlock_rank"),
                    "Power skills must unlock at Capo or higher",
                ));
            }
        }
        SkillTree::Muscle | SkillTree::Shadow | SkillTree::Money => {
            if skill.unlock_rank != CriminalRank::Civilian {
                issues.push(ContentIssue::new(
                    format!("{base}.unlock_rank"),
                    format!(
                        "{:?} skills are open at start and must unlock at Civilian",
                        skill.tree
                    ),
                ));
            }
        }
    }
}

fn validate_achievement(base: &str, achievement: &AchievementDef, issues: &mut Vec<ContentIssue>) {
    check_text(base, "name", &achievement.name, MAX_NAME_CHARS, issues);
    check_description(base, &achievement.description, issues);
    if !is_valid_id(&achievement.metric) {
        issues.push(ContentIssue::new(
            format!("{base}.metric"),
            format!(
                "metric '{}' must be a snake_case record counter id",
                achievement.metric
            ),
        ));
    }
    check_range(
        format!("{base}.target"),
        i64::try_from(achievement.target).unwrap_or(i64::MAX),
        1,
        1_000_000_000,
        issues,
    );
    check_range(
        format!("{base}.reward_xp"),
        i64::try_from(achievement.reward_xp).unwrap_or(i64::MAX),
        1,
        10_000_000,
        issues,
    );
    check_range(
        format!("{base}.reward_cents"),
        achievement.reward_cents,
        0,
        MAX_DAILY_CENTS,
        issues,
    );
}

fn validate_event(base: &str, event: &EventDef, issues: &mut Vec<ContentIssue>) {
    check_text(base, "name", &event.name, MAX_NAME_CHARS, issues);
    check_description(base, &event.description, issues);
    check_range(
        format!("{base}.weight"),
        i64::from(event.weight),
        1,
        1_000,
        issues,
    );
    check_range(
        format!("{base}.cooldown_ticks"),
        i64::from(event.cooldown_ticks),
        0,
        MAX_DURATION_TICKS,
        issues,
    );
    check_range(
        format!("{base}.duration_ticks"),
        i64::from(event.duration_ticks),
        1,
        MAX_DURATION_TICKS,
        issues,
    );
    check_range(
        format!("{base}.unrest_delta_bps"),
        i64::from(event.unrest_delta_bps),
        -10_000,
        10_000,
        issues,
    );
    check_range(
        format!("{base}.heat_delta"),
        i64::from(event.heat_delta),
        -100,
        100,
        issues,
    );
    check_range(
        format!("{base}.cash_delta_bps"),
        i64::from(event.cash_delta_bps),
        -10_000,
        10_000,
        issues,
    );
}

fn validate_org_rank_template(
    base: &str,
    template: &OrgRankTemplateDef,
    issues: &mut Vec<ContentIssue>,
) {
    check_text(base, "name", &template.name, MAX_NAME_CHARS, issues);
    check_description(base, &template.description, issues);
    let rank_count = template.ranks.len();
    if !(10..=20).contains(&rank_count) {
        issues.push(ContentIssue::new(
            format!("{base}.ranks"),
            format!("an organization rank template needs 10..=20 ranks, got {rank_count}"),
        ));
    }
    let kind = format!("{base}.ranks");
    check_ids(
        &kind,
        template
            .ranks
            .iter()
            .enumerate()
            .map(|(i, rank)| (i, rank.id.as_str())),
        issues,
    );
    for (index, rank) in template.ranks.iter().enumerate() {
        let rank_base = format!("{base}.ranks[{index}]");
        check_text(&rank_base, "name", &rank.name, MAX_NAME_CHARS, issues);
        check_unique_values(
            &format!("{rank_base}.permissions"),
            &rank.permissions,
            "permission",
            issues,
        );
    }
    // The last rank is the fixed Leader rank and carries every permission.
    if let Some(leader) = template.ranks.last() {
        let missing: Vec<OrgPermission> = OrgPermission::ALL
            .into_iter()
            .filter(|permission| !leader.permissions.contains(permission))
            .collect();
        if !missing.is_empty() {
            issues.push(ContentIssue::new(
                format!("{base}.ranks[{}].permissions", rank_count - 1),
                format!("the last rank is the Leader and must carry every permission; missing {missing:?}"),
            ));
        }
    }
}

fn validate_ai_org_template(
    base: &str,
    template: &AiOrgTemplateDef,
    city_ids: &BTreeSet<String>,
    issues: &mut Vec<ContentIssue>,
) {
    check_text(base, "name", &template.name, MAX_NAME_CHARS, issues);
    check_description(base, &template.description, issues);
    if !city_ids.contains(&template.home_city) {
        issues.push(ContentIssue::new(
            format!("{base}.home_city"),
            format!("unknown city '{}'", template.home_city),
        ));
    }
    let color = &template.crest_color;
    if color.len() != 7
        || !color.starts_with('#')
        || !color[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        issues.push(ContentIssue::new(
            format!("{base}.crest_color"),
            "crest colour must be a hex colour like #b22234",
        ));
    }
    check_range(
        format!("{base}.starting_cash_cents"),
        template.starting_cash_cents,
        1,
        MAX_DAILY_CENTS,
        issues,
    );
    if template.preferred_industries.is_empty() {
        issues.push(ContentIssue::new(
            format!("{base}.preferred_industries"),
            "at least one preferred industry is required",
        ));
    }
    check_unique_values(
        &format!("{base}.preferred_industries"),
        &template.preferred_industries,
        "industry",
        issues,
    );
}
