//! Phase 8 content catalogue lint and reachability checks.

use me_content::catalogue::{catalogue_lint, industry_band};
use me_content::kinds::*;
use me_content::seed_pack;
use me_core::{ALL_PROPERTY_CLASSES, ALL_RANKS, CriminalRank};

#[test]
fn catalogue_lint_passes_the_authored_pack() {
    let pack = seed_pack();
    let issues = catalogue_lint(&pack);
    assert!(issues.is_empty(), "lint issues: {issues:#?}");

    // The authored pack covers all 8 industries and all 12 district types.
    assert_eq!(pack.businesses.len(), 32);
    for industry in Industry::ALL {
        assert_eq!(
            pack.businesses
                .iter()
                .filter(|business| business.industry == industry)
                .count(),
            4,
            "{industry:?}"
        );
    }
    for district_type in DistrictType::ALL {
        assert!(
            pack.districts
                .iter()
                .any(|district| district.district_type == district_type),
            "{district_type:?}"
        );
    }
    assert!(pack.properties.len() >= 10);
    assert_eq!(
        pack.properties
            .iter()
            .filter(|p| p.class == me_core::PropertyClass::Safehouse)
            .count(),
        2
    );
    assert!(
        pack.properties
            .iter()
            .filter(|p| p.income_cents_per_day > 0)
            .count()
            >= 3
    );
}

#[test]
fn catalogue_lint_fails_a_bad_entry() {
    // Duplicate id.
    let mut duplicate = seed_pack();
    duplicate.businesses[1].id = duplicate.businesses[0].id.clone();
    assert!(
        catalogue_lint(&duplicate)
            .iter()
            .any(|issue| issue.contains("duplicate id"))
    );

    // Role cap below max_staff.
    let mut bad_roles = seed_pack();
    bad_roles.businesses[0].roles[0].max_staff = 1;
    assert!(
        catalogue_lint(&bad_roles)
            .iter()
            .any(|issue| issue.contains("role caps"))
    );

    // Missing upgrade tier.
    let mut bad_upgrade = seed_pack();
    bad_upgrade.businesses[0].upgrade_tiers.pop();
    assert!(
        catalogue_lint(&bad_upgrade)
            .iter()
            .any(|issue| issue.contains("expected 3 upgrade tiers"))
    );

    // Price outside the industry band.
    let mut bad_price = seed_pack();
    let industry = bad_price.businesses[0].industry;
    bad_price.businesses[0].purchase_cost_cents = industry_band(industry).min_purchase_cents - 1;
    assert!(
        catalogue_lint(&bad_price)
            .iter()
            .any(|issue| issue.contains("purchase") && issue.contains("band"))
    );

    // Revenue outside the industry band.
    let mut bad_income = seed_pack();
    bad_income.businesses[0].base_revenue_cents = industry_band(industry).max_revenue_cents + 1;
    assert!(
        catalogue_lint(&bad_income)
            .iter()
            .any(|issue| issue.contains("revenue") && issue.contains("band"))
    );

    // Business that has no matching district type in the pack.
    let mut unbuyable = seed_pack();
    unbuyable.businesses[0].district_types = vec![DistrictType::Campus];
    for district in &mut unbuyable.districts {
        if district.district_type == DistrictType::Campus {
            district.district_type = DistrictType::Parklands;
        }
    }
    assert!(
        catalogue_lint(&unbuyable)
            .iter()
            .any(|issue| issue.contains("no district"))
    );

    // Broken district: unknown neighbor, missing type and bad share.
    let mut bad_district = seed_pack();
    bad_district.districts[0].adjacent = vec!["nowhere".to_owned()];
    bad_district.districts[0].city_share_bps = 500;
    let issues = catalogue_lint(&bad_district);
    assert!(
        issues
            .iter()
            .any(|issue| issue.contains("unknown adjacent"))
    );
    assert!(issues.iter().any(|issue| issue.contains("city shares")));

    // No district of one district type.
    let mut missing_type = seed_pack();
    for district in &mut missing_type.districts {
        if district.district_type == DistrictType::Airport {
            district.district_type = DistrictType::Docks;
        }
    }
    assert!(
        catalogue_lint(&missing_type)
            .iter()
            .any(|issue| issue.contains("no district of type Airport"))
    );
}

#[test]
fn every_business_role_upgrade_and_district_is_reachable_at_some_rank() {
    let pack = seed_pack();

    // Every rank from Associate to Don is represented by at least one unlock.
    for rank in ALL_RANKS {
        if rank == CriminalRank::Civilian {
            continue;
        }
        assert!(
            pack.businesses.iter().any(|b| b.min_rank == rank),
            "no business unlocks at {rank:?}"
        );
    }

    // Every business can be bought at Don: the top rank is at least min_rank,
    // there is a valid district, and the three upgrade tiers are usable.
    let top = CriminalRank::Don;
    for business in &pack.businesses {
        assert!(top.at_least(business.min_rank), "{}", business.id);
        assert!(business.required_staff >= 1);
        assert!(business.required_staff <= business.max_staff);
        assert_eq!(business.upgrade_tiers.len(), 3, "{}", business.id);
        let mut last_bps = 10_000;
        for (index, upgrade) in business.upgrade_tiers.iter().enumerate() {
            assert!(upgrade.cost_cents > 0, "{} tier {}", business.id, index + 1);
            assert!(
                upgrade.revenue_bps > last_bps,
                "{} tier {}",
                business.id,
                index + 1
            );
            last_bps = upgrade.revenue_bps;
        }
        assert!(
            business.roles.len() >= 3 && business.roles.len() <= 4,
            "{}",
            business.id
        );
        for role in &business.roles {
            assert!(role.max_staff >= 1, "{}.{}", business.id, role.id);
            assert!(role.effect_bps >= 1);
            assert!(role.wage_cents_per_day > 0);
            assert!(
                pack.districts.iter().any(|d| {
                    business.district_types.is_empty()
                        || business.district_types.contains(&d.district_type)
                }),
                "{} role {} has no district",
                business.id,
                role.id
            );
        }
    }

    // Every district is usable by at least one business and at least one
    // property, has a positive claim cost and a real share of the city.
    for district in &pack.districts {
        assert!(district.claim_cost_cents > 0, "{}", district.id);
        assert!(district.city_share_bps > 0, "{}", district.id);
        assert!(
            pack.businesses.iter().any(|business| {
                business.district_types.is_empty()
                    || business.district_types.contains(&district.district_type)
            }),
            "{} has no business",
            district.id
        );
        assert!(
            pack.properties.iter().any(|property| {
                property.district_types.is_empty()
                    || property.district_types.contains(&district.district_type)
            }),
            "{} has no property",
            district.id
        );
    }

    // Every property class is reachable on the market.
    for class in ALL_PROPERTY_CLASSES {
        assert!(
            pack.properties
                .iter()
                .any(|property| property.class == class),
            "{class:?}"
        );
    }
}
