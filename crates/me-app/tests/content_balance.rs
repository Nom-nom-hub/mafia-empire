//! Phase 8 balance report. Run with `-- --nocapture` to print the numbers.

use me_app::{
    BusinessesScreen, CreateWorldRequest, DashboardState, PropertiesScreen, create_solo_world,
    get_businesses_screen, get_properties_screen,
};
use me_content::seed_pack;
use me_core::CriminalRank;

fn request() -> CreateWorldRequest {
    CreateWorldRequest {
        player_name: "Alex".to_owned(),
        character_name: "Vito Moretti".to_owned(),
        background: "street_kid".to_owned(),
        portrait_id: "boss".to_owned(),
        attributes: [
            ("strength", 6),
            ("agility", 6),
            ("endurance", 5),
            ("intellect", 5),
            ("cunning", 5),
            ("charisma", 5),
            ("connections", 4),
            ("nerve", 5),
            ("streetwise", 4),
        ]
        .iter()
        .map(|(id, value)| me_app::AttributeValue {
            attribute: (*id).to_owned(),
            value: *value,
        })
        .collect(),
    }
}

#[test]
fn balance_report_for_the_authored_pack() {
    let dir = tempfile::tempdir().expect("temp dir");
    let state = create_solo_world(dir.path(), &request()).expect("create world");
    let DashboardState::Ready { dashboard, .. } = state else {
        panic!("ready dashboard");
    };
    println!("starting_cash_cents={}", dashboard.resources.cash_cents);
    println!("starting_cash={}", dashboard.resources.cash_display);

    let BusinessesScreen::Ready {
        market,
        market_summary,
        ..
    } = get_businesses_screen(dir.path()).expect("businesses")
    else {
        panic!("ready businesses");
    };
    println!("business_market: {market_summary}");

    let pack = seed_pack();
    for listing in &market {
        let def = pack
            .businesses
            .iter()
            .find(|def| def.id == listing.def_id)
            .expect("business def");
        let payback_days = if listing.income_per_day_cents > 0 {
            (listing.price_cents as f64 / listing.income_per_day_cents as f64).ceil() as i64
        } else {
            0
        };
        println!(
            "biz|{:?}|{}|rank={:?}|price=${:.2}|net/day=${:.2}|payback_days={payback_days}|roles={}",
            def.industry,
            listing.name,
            def.min_rank,
            listing.price_cents as f64 / 100.0,
            listing.income_per_day_cents as f64 / 100.0,
            def.roles.len()
        );
    }

    // Income curve: the best full-staff net/day open at each rank, using the
    // market listing figure at the home district opportunity.
    let ranks = [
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
    for rank in ranks {
        let best = pack
            .businesses
            .iter()
            .filter(|def| rank.at_least(def.min_rank))
            .filter_map(|def| {
                market
                    .iter()
                    .find(|listing| listing.def_id == def.id)
                    .map(|listing| (def, listing))
            })
            .max_by_key(|(_, listing)| listing.income_per_day_cents)
            .expect("an open business");
        let cheapest = pack
            .businesses
            .iter()
            .filter(|def| rank.at_least(def.min_rank))
            .min_by_key(|def| def.purchase_cost_cents)
            .expect("a cheap business");
        println!(
            "rank|{:?}|best={}@${:.2}/day|cheapest={}@${:.2}",
            rank,
            best.0.name,
            best.1.income_per_day_cents as f64 / 100.0,
            cheapest.name,
            cheapest.purchase_cost_cents as f64 / 100.0
        );
    }

    let PropertiesScreen::Ready {
        market: properties,
        market_summary: property_summary,
        ..
    } = get_properties_screen(dir.path()).expect("properties")
    else {
        panic!("ready properties");
    };
    println!("property_market: {property_summary}");
    for listing in &properties {
        let def = pack
            .properties
            .iter()
            .find(|def| def.id == listing.def_id)
            .expect("property def");
        println!(
            "property|{:?}|{}|rank={:?}|price=${:.2}|income/day=${:.2}|available={}",
            def.class,
            listing.name,
            def.min_rank,
            listing.price_cents as f64 / 100.0,
            listing.income_per_day_cents as f64 / 100.0,
            listing.available
        );
    }
}
