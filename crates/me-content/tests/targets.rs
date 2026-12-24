//! Content count targets from the GDD and category coverage checks.

use me_content::kinds::*;
use me_content::*;
use me_core::ALL_PROPERTY_CLASSES;

#[test]
fn brief_targets_match_the_gdd_table() {
    let table: Vec<(&str, u32, u32)> = BRIEF_TARGETS
        .iter()
        .map(|target| (target.name, target.minimum, target.planned))
        .collect();
    assert_eq!(
        table,
        vec![
            ("cities", 5, 5),
            ("districts", 50, 52),
            ("crimes", 100, 110),
            ("businesses", 30, 32),
            ("properties", 50, 54),
            ("items", 100, 110),
            ("vehicles", 40, 44),
            ("skills", 20, 24),
            ("achievements", 50, 56),
            ("events", 100, 120),
        ]
    );
    assert_eq!(CATEGORY_TARGETS.len(), 3);
}

#[test]
fn seed_pack_misses_every_count_target_except_businesses() {
    let pack = seed_pack();
    let misses = check_targets(&pack.counts());
    // Phase 8 authors 32 businesses, so that target is met; 9 still miss.
    assert_eq!(misses.len(), BRIEF_TARGETS.len() - 1);
    assert!(misses.iter().all(|miss| miss.name != "businesses"));
    assert_eq!(pack.counts().businesses, 32);

    // Every miss names its field and shows actual, minimum and planned.
    let cities = misses
        .iter()
        .find(|miss| miss.name == "cities")
        .expect("cities miss");
    assert_eq!(cities.actual, 1);
    assert_eq!(cities.minimum, 5);
    assert_eq!(cities.planned, 5);
    assert_eq!(cities.to_string(), "cities: 1 of at least 5 (planned 5)");

    for target in BRIEF_TARGETS {
        let actual = pack
            .counts()
            .as_pairs()
            .iter()
            .find(|(n, _)| *n == target.name)
            .unwrap()
            .1;
        if target.name == "businesses" {
            assert!(actual >= target.minimum);
            continue;
        }
        let miss = misses
            .iter()
            .find(|miss| miss.name == target.name)
            .unwrap_or_else(|| panic!("missing target '{}'", target.name));
        assert_eq!(miss.actual, actual);
        assert_eq!(miss.minimum, target.minimum);
        assert!(miss.actual < miss.minimum);
    }
    assert!(!meets_brief_targets(&pack.counts()));
}

#[test]
fn planned_full_counts_pass_every_target() {
    let counts = ContentCounts::planned_full();
    assert_eq!(counts.cities, 5);
    assert_eq!(counts.districts, 52);
    assert_eq!(counts.crimes, 110);
    assert_eq!(counts.events, 120);
    assert!(check_targets(&counts).is_empty());
    assert!(meets_brief_targets(&counts));
}

#[test]
fn exact_minimum_counts_pass_and_above_pass() {
    let mut counts = ContentCounts::default();
    for target in BRIEF_TARGETS {
        counts.set(target.name, target.minimum);
    }
    assert!(check_targets(&counts).is_empty());

    let mut counts = ContentCounts::planned_full();
    counts.crimes = 500;
    counts.cities = 99;
    assert!(check_targets(&counts).is_empty());
}

#[test]
fn one_below_any_target_fails_with_exactly_one_miss() {
    for target in BRIEF_TARGETS {
        let mut counts = ContentCounts::planned_full();
        counts.set(target.name, target.minimum - 1);
        let misses = check_targets(&counts);
        assert_eq!(misses.len(), 1, "target '{}': {misses:?}", target.name);
        assert_eq!(misses[0].name, target.name);
        assert_eq!(misses[0].actual, target.minimum - 1);
        assert_eq!(misses[0].minimum, target.minimum);
        assert_eq!(misses[0].planned, target.planned);
        assert!(!meets_brief_targets(&counts));
    }
}

#[test]
fn zero_counts_fail_every_target() {
    let misses = check_targets(&ContentCounts::default());
    assert_eq!(misses.len(), BRIEF_TARGETS.len());
    assert!(misses.iter().all(|miss| miss.actual == 0));
}

#[test]
fn category_gaps_name_every_missing_category() {
    let pack = seed_pack();
    // The seed pack now covers all 10 crime categories, 8 industries and
    // 9 property classes, so a full pack has no gaps.
    let gaps = category_gaps(&pack);
    assert!(gaps.is_empty(), "gaps: {gaps:#?}");

    // Thin the pack to Street Crime only and check every missing category is named.
    let mut thin = pack;
    thin.crimes
        .retain(|crime| crime.category == CrimeCategory::StreetCrime);
    let gaps = category_gaps(&thin);
    assert_eq!(gaps.len(), CrimeCategory::ALL.len() - 1, "gaps: {gaps:#?}");
    assert_eq!(
        gaps.iter()
            .filter(|gap| gap.starts_with("crime category"))
            .count(),
        CrimeCategory::ALL.len() - 1
    );
    assert_eq!(
        gaps.iter()
            .filter(|gap| gap.starts_with("industry"))
            .count(),
        0
    );
    assert_eq!(
        gaps.iter()
            .filter(|gap| gap.starts_with("property class"))
            .count(),
        0
    );
    assert!(gaps.contains(&"crime category Burglary has no crimes".to_owned()));
    assert!(!gaps.contains(&"crime category Street Crime has no crimes".to_owned()));
}

#[test]
fn a_pack_with_full_category_coverage_has_no_gaps() {
    let mut pack = seed_pack();

    // One crime per missing category.
    for category in CrimeCategory::ALL {
        if !pack.crimes.iter().any(|crime| crime.category == category) {
            let mut crime = pack.crimes[0].clone();
            crime.id = format!("fixture_{}", crime_id_suffix(category));
            crime.category = category;
            pack.crimes.push(crime);
        }
    }
    // One business per missing industry.
    for industry in Industry::ALL {
        if !pack
            .businesses
            .iter()
            .any(|business| business.industry == industry)
        {
            let mut business = pack.businesses[0].clone();
            business.id = format!("fixture_{}", industry_id_suffix(industry));
            business.industry = industry;
            pack.businesses.push(business);
        }
    }
    // One property per missing class.
    for class in ALL_PROPERTY_CLASSES {
        if !pack
            .properties
            .iter()
            .any(|property| property.class == class)
        {
            let mut property = pack.properties[0].clone();
            property.id = format!("fixture_{}", class.id());
            property.class = class;
            pack.properties.push(property);
        }
    }
    pack.manifest.counts = pack.counts();

    assert!(
        validate_pack(&pack).is_empty(),
        "{:#?}",
        validate_pack(&pack)
    );
    assert!(
        category_gaps(&pack).is_empty(),
        "{:#?}",
        category_gaps(&pack)
    );
}

#[test]
fn check_brief_combines_counts_and_coverage() {
    let pack = seed_pack();
    let problems = check_brief(&pack);
    // 9 count misses (businesses is met); the seed pack now covers every category.
    assert_eq!(problems.len(), BRIEF_TARGETS.len() - 1);
    assert!(problems[0].starts_with("cities: 1 of at least 5"));
    let crimes = pack.counts().crimes;
    assert!(
        problems
            .iter()
            .any(|line| line.starts_with(&format!("crimes: {crimes} of at least 100")))
    );
    assert!(
        !problems
            .iter()
            .any(|line| line.starts_with("crime category"))
    );
    assert!(!meets_brief_targets(&pack.counts()));
}

fn crime_id_suffix(category: CrimeCategory) -> &'static str {
    match category {
        CrimeCategory::StreetCrime => "street_crime",
        CrimeCategory::Theft => "theft",
        CrimeCategory::Burglary => "burglary",
        CrimeCategory::Smuggling => "smuggling",
        CrimeCategory::Fraud => "fraud",
        CrimeCategory::Extortion => "extortion",
        CrimeCategory::Organized => "organized",
        CrimeCategory::HighRiskContract => "high_risk_contract",
        CrimeCategory::Intelligence => "intelligence",
        CrimeCategory::CorporateCrime => "corporate_crime",
    }
}

fn industry_id_suffix(industry: Industry) -> &'static str {
    match industry {
        Industry::Hospitality => "hospitality",
        Industry::Nightlife => "nightlife",
        Industry::Gambling => "gambling",
        Industry::Logistics => "logistics",
        Industry::Construction => "construction",
        Industry::Retail => "retail",
        Industry::Protection => "protection",
        Industry::Contraband => "contraband",
    }
}
