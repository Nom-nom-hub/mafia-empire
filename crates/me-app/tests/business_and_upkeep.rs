//! Integration tests for the content pack, business ownership (buy, role
//! staffing, upgrade, sell, close), property buy/sell/lease, daily helper
//! wages and business payroll, helper and role dismiss/leaving, and payload
//! version 6 upgrading v2 to v5 saves.

use std::path::Path;

use me_app::{
    BusinessIdRequest, BusinessesScreen, BuyBusinessRequest, CollectIncomeRequest,
    CreateWorldRequest, DashboardState, DismissHelperRequest, HireHelperRequest, PropertiesScreen,
    PropertyActionRequest, StaffBusinessRequest, UpgradeBusinessRequest, WorldSave, advance_world,
    buy_business, buy_property, close_business, collect_income, create_solo_world, dismiss_helper,
    end_property_lease, get_businesses_screen, get_dashboard, get_properties_screen, hire_helper,
    lease_property, load_world, persist_world, sell_business, sell_property, staff_business,
    upgrade_business, world_path,
};
use me_content::seed_pack;
use me_core::time::{TICK_MS, TICKS_PER_DAY};
use me_core::{AccountId, MoneyCents, hash_bytes, hash_canonical};
use me_store::{SAVE_FORMAT_VERSION, SAVE_MAGIC, SaveEnvelope, WorldStore};

fn valid_request() -> CreateWorldRequest {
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

fn new_world(dir: &Path) {
    let state = create_solo_world(dir, &valid_request()).expect("create world");
    assert!(matches!(state, DashboardState::Ready { .. }));
}

fn pin_clock(dir: &Path, tick: u64, setup: impl FnOnce(&mut WorldSave)) -> WorldSave {
    let mut loaded = load_world(dir).expect("load").expect("world exists");
    let mut save = loaded.save;
    save.tick = tick;
    save.now_ms = tick * TICK_MS;
    save.max_seen_ms = tick * TICK_MS;
    setup(&mut save);
    persist_world(&mut loaded.store, &mut save, dir).expect("persist pinned world");
    save
}

fn wallet(dir: &Path) -> i64 {
    balance(dir, "wallet:char-1")
}

fn balance(dir: &Path, account: &str) -> i64 {
    let save = load_world(dir).expect("load").expect("world").save;
    save.ledger
        .balance(&AccountId::from(account))
        .expect("account")
        .cents()
}

fn assert_ledger_balanced(dir: &Path) {
    let save = load_world(dir).expect("load").expect("world").save;
    assert_eq!(save.ledger.total_balance_cents(), 0, "ledger total is zero");
}

fn near_midnight(dir: &Path) -> u64 {
    let created = load_world(dir).expect("load").expect("world").save.tick;
    let midnight_base = (created / TICKS_PER_DAY) * TICKS_PER_DAY;
    midnight_base + TICKS_PER_DAY - 2
}

#[test]
fn fresh_world_market_opens_property_and_business_choices() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());

    // Twelve districts: home, five rival starters and six unclaimed districts cover every type.
    let DashboardState::Ready { dashboard, .. } = get_dashboard(dir.path()).expect("dashboard")
    else {
        panic!("expected ready dashboard");
    };
    assert_eq!(dashboard.territory.total_districts, 12);
    let names: Vec<&str> = dashboard
        .territory
        .districts
        .iter()
        .map(|d| d.name.as_str())
        .collect();
    assert!(names.contains(&"Maple Heights"), "{names:?}");
    assert!(names.contains(&"Cedar Grove"), "{names:?}");
    let unclaimed = dashboard
        .territory
        .districts
        .iter()
        .filter(|d| d.controller_name == "Unclaimed")
        .count();
    assert_eq!(unclaimed, 6);

    // Property market: 5 of 12 open in a fresh world; the cheapest costs $9,000.
    let PropertiesScreen::Ready { market, owned, .. } =
        get_properties_screen(dir.path()).expect("properties screen")
    else {
        panic!("expected ready properties");
    };
    assert!(owned.is_empty());
    assert_eq!(market.len(), 12);
    let open: Vec<&str> = market
        .iter()
        .filter(|listing| listing.available)
        .map(|listing| listing.def_id.as_str())
        .collect();
    assert_eq!(open.len(), 5, "{open:?}");
    for id in [
        "lantern_rentals",
        "walkup_apartment",
        "maple_heights_duplex",
        "old_town_lockup",
        "cedar_grove_house",
    ] {
        assert!(open.contains(&id), "{id} is open: {open:?}");
    }
    let safehouse = market
        .iter()
        .find(|listing| listing.def_id == "waterfront_safehouse")
        .expect("waterfront safehouse");
    assert!(!safehouse.available);
    assert_eq!(
        safehouse.unavailable_reason.as_deref(),
        Some(
            "Rank: needs Runner — earn XP from jobs on the Start a Job screen (you are Associate)"
        )
    );

    // Business market: the new laundromat is open; the two big fronts show
    // the same rank and cost words as the job screen.
    let BusinessesScreen::Ready {
        market: businesses,
        market_summary,
        ..
    } = get_businesses_screen(dir.path()).expect("businesses screen")
    else {
        panic!("expected ready businesses");
    };
    assert_eq!(businesses.len(), seed_pack().businesses.len());
    assert!(
        market_summary.contains("4 of 32 businesses are open"),
        "{market_summary}"
    );
    let laundromat = businesses
        .iter()
        .find(|listing| listing.def_id == "sunset_laundromat")
        .expect("laundromat");
    assert!(laundromat.available, "{:?}", laundromat.unavailable_reason);
    assert_eq!(laundromat.price_cents, 800_000);
    // Lantern Quarter demand 8,200 bps, 2 Front of House (+10% revenue):
    // gross 24,600 * 1.10 = 27,060 - upkeep 5,000 - wages 1,000 = 21,060.
    assert_eq!(laundromat.income_per_day_cents, 21_060);
    assert_eq!(
        laundromat.income_per_day_display,
        "$210.60/day at full staff"
    );
    assert_eq!(
        laundromat.staff_note,
        "Needs 2 staff · max 6 · opens with 0 staff"
    );

    let bar = businesses
        .iter()
        .find(|listing| listing.def_id == "corner_bar")
        .expect("corner bar");
    assert!(!bar.available);
    let reason = bar.unavailable_reason.as_deref().unwrap_or("");
    assert!(
        reason.starts_with(
            "Rank: needs Enforcer — earn XP from jobs on the Start a Job screen (you are Associate)"
        ),
        "{reason}"
    );
    let chop = businesses
        .iter()
        .find(|listing| listing.def_id == "chop_shop")
        .expect("chop shop");
    assert!(!chop.available);
    assert_eq!(
        chop.unavailable_reason.as_deref(),
        Some(
            "Rank: needs Runner — earn XP from jobs on the Start a Job screen (you are Associate)"
        )
    );
}

#[test]
fn buy_business_staff_and_upgrade_post_through_ledger_and_pay_daily_income() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let t0 = near_midnight(dir.path());
    pin_clock(dir.path(), t0, |_| {});

    // Buy the Sunset Laundromat for $8,000: wallet -> city account.
    let city_before = balance(dir.path(), "city:vesper_bay");
    let bought = buy_business(
        dir.path(),
        &BuyBusinessRequest {
            business_def_id: "sunset_laundromat".to_owned(),
            district_id: Some("lantern_quarter".to_owned()),
        },
    )
    .expect("buy business");
    assert_eq!(bought.notice.action, "buy");
    assert_eq!(bought.notice.business_id, "biz-1");
    assert_eq!(
        bought.notice.ledger_tx_id.as_deref(),
        Some("business-1-buy")
    );
    assert_eq!(
        bought.notice.ledger_memo.as_deref(),
        Some("Business purchase: Sunset Laundromat")
    );
    assert_eq!(bought.notice.amount_display.as_deref(), Some("$8,000.00"));
    assert_eq!(bought.notice.state_hash.len(), 64);
    assert_eq!(wallet(dir.path()), 2_500_000 - 800_000);
    assert_eq!(
        balance(dir.path(), "city:vesper_bay"),
        city_before + 800_000
    );
    assert_ledger_balanced(dir.path());

    let BusinessesScreen::Ready {
        dashboard,
        businesses,
        market,
        ..
    } = get_businesses_screen(dir.path()).expect("businesses screen")
    else {
        panic!("expected ready businesses");
    };
    assert_eq!(dashboard.counts.businesses, 3);
    let listing = market
        .iter()
        .find(|listing| listing.def_id == "sunset_laundromat")
        .expect("laundromat listing");
    assert_eq!(listing.owned_count, 1);
    assert!(
        listing.available,
        "a second laundromat is still open to buy"
    );
    let shop = businesses
        .iter()
        .find(|business| business.id == "biz-1")
        .expect("new business");
    assert_eq!(shop.name, "Sunset Laundromat");
    assert_eq!(shop.staff, 0);
    assert_eq!(shop.required_staff, 2);
    assert_eq!(shop.max_staff, 6);
    assert_eq!(shop.staff_display, "0 of 6 staff");
    assert!(shop.understaffed);
    assert_eq!(shop.status_label, "Understaffed");
    assert_eq!(shop.income_per_day_display, "No income");
    assert!(shop.status_detail.contains("No staff hired yet"));
    assert_eq!(shop.roles.len(), 3);
    assert_eq!(shop.roles[0].name, "Front of House");
    assert_eq!(shop.roles[0].staff, 0);
    assert_eq!(shop.roles[0].max_staff, 4);
    assert_eq!(shop.roles[0].wage_cents_per_day, 500);
    assert_eq!(shop.roles[0].effect_display, "+5% revenue per hire");
    assert_eq!(shop.roles[0].signing_fee_cents, 2_500);
    assert_eq!(shop.roles[0].hire_label, "Hire Front of House");
    assert!(shop.roles[0].can_hire);
    assert_eq!(shop.roles[0].blocked_reason, None);
    assert_eq!(shop.roles[1].name, "Driver");
    assert_eq!(shop.roles[1].wage_cents_per_day, 600);
    assert_eq!(shop.roles[1].effect_display, "-8% upkeep per hire");
    assert_eq!(shop.roles[1].max_staff, 2);
    assert_eq!(shop.roles[2].name, "Attendant");
    assert_eq!(shop.roles[2].wage_cents_per_day, 400);
    assert_eq!(shop.roles[2].effect_display, "+3% revenue per hire");
    assert_eq!(shop.next_tier, Some(1));
    assert_eq!(shop.upgrade_cost_cents, Some(200_000));
    assert_eq!(shop.upgrade_label, "Upgrade to Tier 1");
    assert_eq!(shop.upgrade_blocked_reason, None);
    assert_eq!(shop.tier_multiplier_display, "Tier 0 · x1.00 output");
    assert_eq!(shop.sale_value_cents, 600_000);
    assert_eq!(shop.sale_value_display, "$6,000.00");
    assert!(shop.can_sell);
    assert!(shop.can_close);

    // The two starter businesses show named roles and role caps.
    let bar = businesses
        .iter()
        .find(|business| business.id == "biz-corner-bar")
        .expect("bar");
    assert_eq!(bar.staff_display, "4 of 10 staff");
    assert_eq!(bar.staff, 4);
    assert_eq!(bar.roles.len(), 3);
    assert_eq!(bar.roles[0].name, "Front of House");
    assert_eq!(bar.roles[0].staff, 4);
    assert!(!bar.roles[0].can_hire);
    assert_eq!(
        bar.roles[0].blocked_reason.as_deref(),
        Some("This role is full (4 of 4).")
    );
    assert!(bar.roles[1].can_hire, "Muscle role is open");
    assert_eq!(bar.roles[1].signing_fee_cents, 11_000);
    assert!(bar.roles[2].can_hire, "Driver role is open");
    assert_eq!(bar.upgrade_cost_cents, Some(1_250_000));
    assert_eq!(bar.upgrade_blocked_reason, None);
    // Corner Bar: 120,000 * 0.82 = 98,400 base; 4 Front of House +20% revenue =
    // 118,080; minus upkeep 30,000 and wages 7,200 = 80,880.
    assert_eq!(bar.income_per_day_cents, 80_880);
    assert_eq!(bar.income_per_day_display, "$808.80/day");
    assert_eq!(bar.payroll_display, "$72.00/day wages");
    assert_eq!(bar.status_label, "Active");
    assert!(
        bar.status_detail
            .starts_with("Fully staffed for full output: 4 of 10 staff, with 4 needed"),
        "unexpected status detail: {}",
        bar.status_detail
    );

    // Hire one Front of House: $25 signing fee (5 x $5 wage) leaves the wallet.
    let staffed = staff_business(
        dir.path(),
        &StaffBusinessRequest {
            business_id: "biz-1".to_owned(),
            role_id: "front_of_house".to_owned(),
        },
    )
    .expect("hire first staff");
    assert_eq!(staffed.notice.action, "staff");
    assert_eq!(
        staffed.notice.ledger_tx_id.as_deref(),
        Some("business-biz-1-staff-front_of_house-1")
    );
    assert_eq!(staffed.notice.amount_display.as_deref(), Some("$25.00"));
    assert_eq!(wallet(dir.path()), 1_700_000 - 2_500);
    assert_ledger_balanced(dir.path());
    let BusinessesScreen::Ready { businesses, .. } = &staffed.screen else {
        panic!("expected ready screen");
    };
    let shop = businesses
        .iter()
        .find(|business| business.id == "biz-1")
        .expect("new business");
    assert_eq!(shop.staff_display, "1 of 6 staff");
    assert!(shop.understaffed);
    // Half staff: 30,000 * 0.82 * 0.5 = 12,300 base; +5% revenue = 12,915;
    // minus upkeep 5,000 and wages 500 = 7,415.
    assert_eq!(shop.income_per_day_cents, 7_415);
    assert_eq!(shop.income_per_day_display, "$74.15/day");
    assert_eq!(shop.payroll_display, "$5.00/day wages");
    assert_eq!(shop.roles[0].staff, 1);
    assert!(
        shop.status_detail.contains("50% of full"),
        "{}",
        shop.status_detail
    );

    // Hire a second Front of House: the business meets required staff and
    // starts earning full output with the role revenue bonus.
    let staffed = staff_business(
        dir.path(),
        &StaffBusinessRequest {
            business_id: "biz-1".to_owned(),
            role_id: "front_of_house".to_owned(),
        },
    )
    .expect("hire second staff");
    assert_eq!(
        staffed.notice.ledger_tx_id.as_deref(),
        Some("business-biz-1-staff-front_of_house-2")
    );
    assert_eq!(wallet(dir.path()), 1_700_000 - 5_000);
    let BusinessesScreen::Ready { businesses, .. } = &staffed.screen else {
        panic!("expected ready screen");
    };
    let shop = businesses
        .iter()
        .find(|business| business.id == "biz-1")
        .expect("new business");
    assert_eq!(shop.staff_display, "2 of 6 staff");
    assert!(!shop.understaffed);
    assert_eq!(shop.status_label, "Active");
    // Full: 30,000 * 0.82 = 24,600 base; +10% revenue = 27,060;
    // minus upkeep 5,000 and wages 1,000 = 21,060.
    assert_eq!(shop.income_per_day_cents, 21_060);
    assert_eq!(shop.income_per_day_display, "$210.60/day");
    assert_eq!(shop.payroll_display, "$10.00/day wages");
    assert!(shop.roles[0].can_hire, "Front of House still has 2 slots");
    assert!(shop.roles[1].can_hire, "Driver has 2 slots");

    // Hire to max_staff: 2 more Front of House and 2 Drivers. The total cap
    // (6) is enforced, not just required staff (2).
    for role in ["front_of_house", "front_of_house", "driver", "driver"] {
        staff_business(
            dir.path(),
            &StaffBusinessRequest {
                business_id: "biz-1".to_owned(),
                role_id: role.to_owned(),
            },
        )
        .unwrap_or_else(|error| panic!("hire {role}: {error}"));
    }
    // Fees: 2 Front ($25 each) + 2 Driver ($30 each) = $110 on top of $50.
    assert_eq!(wallet(dir.path()), 1_700_000 - 16_000);
    let BusinessesScreen::Ready { businesses, .. } =
        get_businesses_screen(dir.path()).expect("businesses screen")
    else {
        panic!("expected ready businesses");
    };
    let shop = businesses
        .iter()
        .find(|business| business.id == "biz-1")
        .expect("new business");
    assert_eq!(shop.staff_display, "6 of 6 staff");
    assert!(shop.can_upgrade);
    assert!(shop.roles.iter().all(|role| !role.can_hire));
    assert!(
        shop.roles
            .iter()
            .all(|role| role.blocked_reason.as_deref() == Some("At max staff (6 of 6).")),
        "{:?}",
        shop.roles
    );
    // 4 Front (+20% revenue) + 2 Driver (-16% upkeep, floor at 70%):
    // 24,600 * 1.20 = 29,520; upkeep 5,000 * 0.84 = 4,200; posted 25,320;
    // wages 4*500 + 2*600 = 3,200; net 22,120.
    assert_eq!(shop.income_per_day_cents, 22_120);
    assert_eq!(shop.income_per_day_display, "$221.20/day");
    assert_eq!(shop.payroll_display, "$32.00/day wages");

    // A seventh staff member is refused at max_staff with plain words and no ledger move.
    let refused = staff_business(
        dir.path(),
        &StaffBusinessRequest {
            business_id: "biz-1".to_owned(),
            role_id: "front_of_house".to_owned(),
        },
    )
    .expect_err("already at max staff");
    assert!(
        refused.to_string().contains("at max staff (6 of 6)"),
        "{refused}"
    );
    assert_eq!(wallet(dir.path()), 1_700_000 - 16_000);

    // Upgrade to Tier 1 for $2,000: work goes from x1.00 to x1.25.
    let upgraded = upgrade_business(
        dir.path(),
        &UpgradeBusinessRequest {
            business_id: "biz-1".to_owned(),
        },
    )
    .expect("upgrade");
    assert_eq!(upgraded.notice.action, "upgrade");
    assert_eq!(
        upgraded.notice.ledger_tx_id.as_deref(),
        Some("business-biz-1-upgrade-1")
    );
    assert_eq!(upgraded.notice.amount_display.as_deref(), Some("$2,000.00"));
    assert_eq!(wallet(dir.path()), 1_700_000 - 16_000 - 200_000);
    assert_ledger_balanced(dir.path());
    let BusinessesScreen::Ready {
        businesses,
        dashboard,
        ..
    } = &upgraded.screen
    else {
        panic!("expected ready screen");
    };
    let shop = businesses
        .iter()
        .find(|business| business.id == "biz-1")
        .expect("new business");
    assert_eq!(shop.tier, 1);
    // Tier 1: 30,000 * 0.82 * 1.25 = 30,750 base; +20% revenue = 36,900;
    // upkeep 4,200; posted 32,700; wages 3,200; net 29,500.
    assert_eq!(shop.income_per_day_cents, 29_500);
    assert_eq!(shop.income_per_day_display, "$295.00/day");
    assert_eq!(shop.tier_multiplier_display, "Tier 1 · x1.25 output");
    assert_eq!(shop.next_tier, Some(2));
    assert_eq!(shop.upgrade_cost_cents, Some(400_000));
    assert_eq!(shop.sale_value_cents, 750_000);
    assert_eq!(shop.sale_value_display, "$7,500.00");
    let dash_biz = dashboard
        .businesses
        .iter()
        .find(|business| business.id == "biz-1")
        .expect("dashboard business");
    assert_eq!(dash_biz.income_per_day_cents, 29_500);
    assert!(dash_biz.active);

    // Midnight: income goes to holding before payroll; payroll leaves the
    // wallet (personal businesses) and treasury (crew business) through the ledger.
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    let midnight = t0 + 2;
    let info = advance_world(&loaded.store, &mut loaded.save, midnight * TICK_MS)
        .expect("advance past midnight");
    // Posted: laundromat 32,700 + bar 88,080 + chop shop 196,000 = 316,780.
    assert_eq!(info.income_posted_cents, 316_780);
    // Payroll: bar 7,200 + laundromat 3,200 from wallet; chop shop 6,000 from treasury.
    assert_eq!(info.payroll_paid_cents, 16_400);
    assert_eq!(info.roles_departed, 0);
    assert_eq!(info.wages_paid_cents, 0, "no helpers hired yet");
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist");
    assert_eq!(wallet(dir.path()), 1_484_000 - 10_400);
    assert_eq!(
        loaded
            .save
            .ledger
            .balance(&AccountId::from("biz-1:pending"))
            .expect("pending")
            .cents(),
        32_700
    );
    let before = wallet(dir.path());
    let collected = collect_income(
        dir.path(),
        &CollectIncomeRequest {
            target_kind: "business".to_owned(),
            target_id: "biz-1".to_owned(),
        },
    )
    .expect("collect");
    assert_eq!(collected.notice.collected_cents, 32_700);
    assert_eq!(collected.notice.title, "Collected $327.00");
    assert_eq!(wallet(dir.path()), before + 32_700);
    assert_ledger_balanced(dir.path());

    // Drain the wallet to $5,000 so it is short for both the $12,500 bar
    // upgrade and a second $8,000 laundromat.
    let tick_now = load_world(dir.path())
        .expect("load")
        .expect("world")
        .save
        .tick;
    pin_clock(dir.path(), tick_now, |save| {
        let wallet = AccountId::from("wallet:char-1");
        let have = save.ledger.balance(&wallet).expect("wallet").cents();
        save.ledger
            .transfer(
                "drain-phase7",
                "drain-phase7-key",
                "wallet:char-1",
                "source:sink",
                MoneyCents::from_cents(have - 500_000),
            )
            .expect("drain");
    });
    let cash_now = wallet(dir.path());
    assert_eq!(cash_now, 500_000, "wallet is short: {cash_now}");

    // A short wallet blocks with the shared cost wording, not a silent failure.
    let poor = upgrade_business(
        dir.path(),
        &UpgradeBusinessRequest {
            business_id: "biz-corner-bar".to_owned(),
        },
    )
    .expect_err("not enough cash for the bar upgrade");
    let text = poor.to_string();
    assert!(text.contains("$12,500.00 — you have"), "{text}");
    assert!(text.contains("Collect income or do jobs first"), "{text}");
    let poor = buy_business(
        dir.path(),
        &BuyBusinessRequest {
            business_def_id: "sunset_laundromat".to_owned(),
            district_id: None,
        },
    )
    .expect_err("not enough cash for a second business");
    let text = poor.to_string();
    assert!(text.contains("Price: $8,000.00 — you have"), "{text}");
    assert!(text.contains("Collect income or do jobs first"), "{text}");
    assert_ledger_balanced(dir.path());
}

#[test]
fn helper_wages_are_charged_daily_and_dismiss_stops_them() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    hire_helper(
        dir.path(),
        &HireHelperRequest {
            helper_def_id: "lookout".to_owned(),
        },
    )
    .expect("hire lookout");
    assert_eq!(wallet(dir.path()), 2_500_000 - 120_000);

    let t0 = near_midnight(dir.path());
    pin_clock(dir.path(), t0, |_| {});
    let crew = me_app::get_crew_screen(dir.path()).expect("crew screen");
    let me_app::CrewScreen::Ready {
        crew, dashboard, ..
    } = crew
    else {
        panic!("expected ready crew");
    };
    assert_eq!(crew.daily_wages_cents, 4_500);
    assert_eq!(crew.daily_wages_display, "$45.00/day");
    assert_eq!(crew.helpers[0].wage_cents_per_day, 4_500);
    assert_eq!(crew.helpers[0].wage_display, "$45.00/day");
    assert_eq!(crew.recruit[0].wage_display, "$60.00/day wage");
    assert_eq!(crew.recruit[1].wage_display, "$45.00/day wage");
    assert_eq!(dashboard.organization.as_ref().unwrap().member_count, 2);

    // Midnight: the day wage leaves the wallet to the sink through the ledger.
    let before = wallet(dir.path());
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    let midnight = t0 + 2;
    let info = advance_world(&loaded.store, &mut loaded.save, midnight * TICK_MS)
        .expect("advance past midnight");
    assert_eq!(info.wages_paid_cents, 4_500);
    assert_eq!(info.helpers_departed, 0);
    // Business payroll also leaves the wallet at midnight: Corner Bar 4 Front of House = $72.
    assert_eq!(info.payroll_paid_cents, 7_200 + 6_000);
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist");
    assert_eq!(wallet(dir.path()), before - 4_500 - 7_200);
    assert_eq!(loaded.save.helpers.len(), 1);
    assert!(
        loaded
            .save
            .activity
            .iter()
            .any(|a| a.title == "Helper wages paid")
    );
    assert_ledger_balanced(dir.path());
    // Daily income still posts for the two starter businesses.
    assert!(info.income_posted_cents > 0);

    // Dismiss: the helper leaves, the crew member list shrinks, the wage stops.
    let t1 = (midnight / TICKS_PER_DAY) * TICKS_PER_DAY + TICKS_PER_DAY - 2;
    pin_clock(dir.path(), t1, |_| {});
    let dismissed = dismiss_helper(
        dir.path(),
        &DismissHelperRequest {
            helper_id: "helper-1".to_owned(),
        },
    )
    .expect("dismiss");
    assert_eq!(dismissed.notice.action, "dismiss");
    assert_eq!(dismissed.notice.ledger_tx_id, None);
    assert!(
        dismissed.notice.title.contains("Dismissed"),
        "{}",
        dismissed.notice.title
    );
    assert!(
        dismissed.notice.message.contains("$45.00/day"),
        "{}",
        dismissed.notice.message
    );
    let me_app::CrewScreen::Ready {
        crew, dashboard, ..
    } = dismissed.screen
    else {
        panic!("expected ready crew");
    };
    assert!(crew.helpers.is_empty());
    assert_eq!(crew.daily_wages_cents, 0);
    assert_eq!(crew.daily_wages_display, "$0.00/day");
    assert_eq!(dashboard.organization.as_ref().unwrap().member_count, 1);

    let wallet_before_next_day = wallet(dir.path());
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    let info = advance_world(&loaded.store, &mut loaded.save, (t1 + 2) * TICK_MS)
        .expect("advance past the next midnight");
    assert_eq!(info.wages_paid_cents, 0, "no helper, no wage");
    assert_eq!(info.helpers_departed, 0);
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist");
    // Only the Corner Bar payroll leaves the wallet now.
    assert_eq!(wallet(dir.path()), wallet_before_next_day - 7_200);
    assert_ledger_balanced(dir.path());
}

#[test]
fn helper_leaves_when_the_daily_wage_cannot_be_paid() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    hire_helper(
        dir.path(),
        &HireHelperRequest {
            helper_def_id: "muscle".to_owned(),
        },
    )
    .expect("hire muscle");
    let t0 = near_midnight(dir.path());
    pin_clock(dir.path(), t0, |save| {
        // Drain the wallet down to $0.50 with a balanced ledger transfer.
        let wallet = AccountId::from("wallet:char-1");
        let have = save.ledger.balance(&wallet).expect("wallet").cents();
        save.ledger
            .transfer(
                "drain-wallet",
                "drain-wallet-key",
                "wallet:char-1",
                "source:sink",
                MoneyCents::from_cents(have - 50),
            )
            .expect("drain");
    });
    assert_eq!(wallet(dir.path()), 50);

    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    let info = advance_world(&loaded.store, &mut loaded.save, (t0 + 2) * TICK_MS)
        .expect("advance past midnight");
    // Business payroll runs first: 50 cents goes to the Corner Bar role and the
    // Chop Shop crew treasury pays its $60 payroll.
    assert_eq!(
        info.payroll_paid_cents,
        50 + 6_000,
        "only the available cash is paid"
    );
    assert_eq!(info.roles_departed, 4);
    assert_eq!(info.wages_paid_cents, 0, "nothing left for the helper wage");
    assert_eq!(info.helpers_departed, 1);
    assert!(loaded.save.helpers.is_empty());
    assert_eq!(loaded.save.organization.as_ref().unwrap().members.len(), 1);
    assert!(
        loaded
            .save
            .activity
            .iter()
            .any(|a| a.title == "Helper left the crew")
    );
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist");
    assert_eq!(wallet(dir.path()), 0);
    assert_eq!(loaded.save.ledger.total_balance_cents(), 0);
}

#[test]
fn payload_v8_upgrades_v2_to_v7_saves_and_keeps_their_legacy_hash() {
    let reference = tempfile::tempdir().expect("temp dir");
    new_world(reference.path());
    let reference_save = load_world(reference.path())
        .expect("load")
        .expect("world")
        .save;
    assert_eq!(reference_save.payload_version, 13);
    assert_eq!(
        reference_save.business_staff.get("biz-corner-bar"),
        Some(&4)
    );
    assert_eq!(reference_save.business_staff.get("biz-chop-shop"), Some(&2));
    let fresh_hash = hash_canonical(&reference_save).expect("hash").to_hex();

    let markers = [
        (2u32, ",\"jobCounter\":"),
        (3, ",\"skills\":"),
        (4, ",\"businessStaff\":"),
        (5, ",\"businessRoleStaff\":"),
        (6, ",\"districtHistory\":"),
        (7, ",\"rivalStates\":"),
        (8, ",\"guardPosts\":"),
        (9, ",\"guardOfficers\":"),
        (10, ",\"districtHeat\":"),
        (11, ",\"runEnd\":"),
    ];
    for (version, marker) in markers {
        let mut legacy = reference_save.clone();
        legacy.payload_version = version;
        let full = serde_json::to_string(&legacy).expect("serialize");
        let index = full
            .find(marker)
            .unwrap_or_else(|| panic!("marker {marker} in payload for v{version}"));
        let legacy_text = format!("{}}}", &full[..index]);
        let legacy_hash = hash_bytes(legacy_text.as_bytes()).to_hex();
        let payload: serde_json::Value =
            serde_json::from_str(&legacy_text).expect("legacy payload value");

        // Write that legacy save into a fresh world database with its legacy hash.
        let dir = tempfile::tempdir().expect("temp dir");
        new_world(dir.path());
        {
            let store = WorldStore::open(&world_path(dir.path())).expect("open store");
            let envelope = SaveEnvelope {
                format: SAVE_MAGIC.to_owned(),
                format_version: SAVE_FORMAT_VERSION,
                rules_version: legacy.rules_version,
                content_version: legacy.content_version.clone(),
                content_hash: legacy.content_hash.clone(),
                created_utc_ms: legacy.created_utc_ms,
                payload,
            };
            store
                .put_save("current", &envelope)
                .expect("put legacy save");
            store
                .set_meta("state_hash", &legacy_hash)
                .expect("set hash");
        }

        // Loading verifies the old shape against its legacy hash, then upgrades.
        let loaded = load_world(dir.path())
            .unwrap_or_else(|error| panic!("v{version} should load: {error}"))
            .expect("world exists");
        assert_eq!(loaded.save.payload_version, 13, "v{version} upgraded");
        assert_eq!(
            loaded.save.business_staff.get("biz-corner-bar"),
            Some(&4),
            "v{version} staff filled"
        );
        assert_eq!(
            loaded.save.business_staff.get("biz-chop-shop"),
            Some(&2),
            "v{version} staff filled"
        );
        let bar_roles = loaded
            .save
            .business_role_staff
            .get("biz-corner-bar")
            .expect("bar roles");
        assert_eq!(bar_roles.get("front_of_house"), Some(&4));
        let shop_roles = loaded
            .save
            .business_role_staff
            .get("biz-chop-shop")
            .expect("shop roles");
        assert_eq!(shop_roles.get("driver"), Some(&2));
        assert_eq!(
            loaded.load.state_hash, fresh_hash,
            "v{version} upgrades to the same v8 state"
        );
        // With the legacy fields cut, no skills or helpers exist in v2/v3.
        if version <= 3 {
            assert!(loaded.save.skills.is_empty());
            assert!(loaded.save.helpers.is_empty());
            assert_eq!(loaded.save.property_counter, 0);
        }
        assert_eq!(loaded.save.business_counter, 0);

        // A wrong stored hash is still rejected: the legacy hash check is real.
        let bad_dir = tempfile::tempdir().expect("temp dir");
        new_world(bad_dir.path());
        {
            let store = WorldStore::open(&world_path(bad_dir.path())).expect("open store");
            let envelope = SaveEnvelope {
                format: SAVE_MAGIC.to_owned(),
                format_version: SAVE_FORMAT_VERSION,
                rules_version: legacy.rules_version,
                content_version: legacy.content_version.clone(),
                content_hash: legacy.content_hash.clone(),
                created_utc_ms: legacy.created_utc_ms,
                payload: serde_json::from_str(&legacy_text).expect("value"),
            };
            store.put_save("current", &envelope).expect("put save");
            store
                .set_meta("state_hash", &"0".repeat(64))
                .expect("set bad hash");
        }
        // Remove backups so the loader cannot fall back to the fresh world.
        let _ = std::fs::remove_dir_all(bad_dir.path().join("backups"));
        assert!(
            load_world(bad_dir.path()).is_err(),
            "v{version} with a wrong hash must be rejected"
        );
    }
}

#[test]
fn property_buy_still_works_for_the_new_income_property() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let t0 = near_midnight(dir.path());
    pin_clock(dir.path(), t0, |_| {});
    // A fresh world has $25,000; the Duplex costs $18,000 and pays $90/day.
    let bought = buy_property(
        dir.path(),
        &me_app::BuyPropertyRequest {
            property_def_id: "maple_heights_duplex".to_owned(),
            district_id: None,
        },
    )
    .expect("buy duplex");
    assert_eq!(bought.notice.title, "Bought Maple Heights Duplex");
    assert_eq!(bought.notice.district_name, "Maple Heights");
    assert_eq!(bought.notice.price_cents, 1_800_000);
    assert_eq!(wallet(dir.path()), 2_500_000 - 1_800_000);
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    advance_world(&loaded.store, &mut loaded.save, (t0 + 2) * TICK_MS)
        .expect("advance past midnight");
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist");
    let collected = collect_income(
        dir.path(),
        &CollectIncomeRequest {
            target_kind: "property".to_owned(),
            target_id: "prop-1".to_owned(),
        },
    )
    .expect("collect duplex");
    assert_eq!(collected.notice.collected_cents, 9_000);
    // Midnight payroll for the Corner Bar ($72) also left the wallet.
    assert_eq!(wallet(dir.path()), 2_500_000 - 1_800_000 - 7_200 + 9_000);
    assert_ledger_balanced(dir.path());
}

#[test]
fn business_sell_pays_fair_value_and_sweeps_pending_income() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let t0 = near_midnight(dir.path());
    pin_clock(dir.path(), t0, |_| {});
    buy_business(
        dir.path(),
        &BuyBusinessRequest {
            business_def_id: "sunset_laundromat".to_owned(),
            district_id: Some("lantern_quarter".to_owned()),
        },
    )
    .expect("buy laundromat");
    for _ in 0..2 {
        staff_business(
            dir.path(),
            &StaffBusinessRequest {
                business_id: "biz-1".to_owned(),
                role_id: "front_of_house".to_owned(),
            },
        )
        .expect("hire front of house");
    }
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    let midnight = t0 + 2;
    advance_world(&loaded.store, &mut loaded.save, midnight * TICK_MS).expect("advance");
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist");
    // Midnight: income 22,060 waits in holding; laundromat payroll $10 and
    // Corner Bar payroll $72 left the wallet.
    assert_eq!(wallet(dir.path()), 1_700_000 - 5_000 - 1_000 - 7_200);
    let city_before = balance(dir.path(), "city:vesper_bay");
    let wallet_before = wallet(dir.path());
    let sold = sell_business(
        dir.path(),
        &BusinessIdRequest {
            business_id: "biz-1".to_owned(),
        },
    )
    .expect("sell business");
    assert_eq!(sold.notice.action, "sell");
    assert_eq!(sold.notice.amount_display.as_deref(), Some("$6,000.00"));
    assert_eq!(
        sold.notice.ledger_tx_id.as_deref(),
        Some("business-biz-1-sell")
    );
    assert!(
        sold.notice.message.contains("$6,000.00"),
        "{}",
        sold.notice.message
    );
    assert!(
        sold.notice.message.contains("$220.60"),
        "pending income swept: {}",
        sold.notice.message
    );
    // Sale value 75% of $8,000 = $6,000 plus pending $220.60 to the wallet.
    assert_eq!(wallet(dir.path()), wallet_before + 600_000 + 22_060);
    assert_eq!(
        balance(dir.path(), "city:vesper_bay"),
        city_before - 600_000
    );
    assert_ledger_balanced(dir.path());
    let BusinessesScreen::Ready {
        dashboard,
        businesses,
        ..
    } = get_businesses_screen(dir.path()).expect("screen")
    else {
        panic!("expected ready screen");
    };
    assert_eq!(dashboard.counts.businesses, 2);
    assert!(businesses.iter().all(|business| business.id != "biz-1"));
    let save = load_world(dir.path()).expect("load").expect("world").save;
    assert!(!save.business_role_staff.contains_key("biz-1"));
    assert!(!save.business_staff.contains_key("biz-1"));
}

#[test]
fn business_close_removes_it_and_sweeps_pending_without_sale_payout() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let t0 = near_midnight(dir.path());
    pin_clock(dir.path(), t0, |_| {});
    buy_business(
        dir.path(),
        &BuyBusinessRequest {
            business_def_id: "sunset_laundromat".to_owned(),
            district_id: Some("lantern_quarter".to_owned()),
        },
    )
    .expect("buy laundromat");
    for _ in 0..2 {
        staff_business(
            dir.path(),
            &StaffBusinessRequest {
                business_id: "biz-1".to_owned(),
                role_id: "front_of_house".to_owned(),
            },
        )
        .expect("hire front of house");
    }
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    advance_world(&loaded.store, &mut loaded.save, (t0 + 2) * TICK_MS).expect("advance");
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist");
    let wallet_before = wallet(dir.path());
    let city_before = balance(dir.path(), "city:vesper_bay");
    let closed = close_business(
        dir.path(),
        &BusinessIdRequest {
            business_id: "biz-1".to_owned(),
        },
    )
    .expect("close business");
    assert_eq!(closed.notice.action, "close");
    assert_eq!(closed.notice.amount_display, None);
    assert!(closed.notice.title.contains("Closed Sunset Laundromat"));
    assert!(
        closed.notice.message.contains("No sale payout"),
        "{}",
        closed.notice.message
    );
    // Only the pending $220.60 moves; the city account does not pay a sale value.
    assert_eq!(wallet(dir.path()), wallet_before + 22_060);
    assert_eq!(balance(dir.path(), "city:vesper_bay"), city_before);
    assert_ledger_balanced(dir.path());
    let save = load_world(dir.path()).expect("load").expect("world").save;
    assert!(save.businesses.iter().all(|b| b.id != "biz-1"));
    assert!(!save.business_role_staff.contains_key("biz-1"));
    assert!(
        save.activity
            .iter()
            .any(|activity| activity.title == "Business closed")
    );
}

#[test]
fn property_lease_posts_rent_at_day_boundary_and_blocks_sale_until_ended() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let t0 = near_midnight(dir.path());
    pin_clock(dir.path(), t0, |_| {});
    buy_property(
        dir.path(),
        &me_app::BuyPropertyRequest {
            property_def_id: "old_town_lockup".to_owned(),
            district_id: None,
        },
    )
    .expect("buy lock-up");
    let wallet_after_buy = wallet(dir.path());
    assert_eq!(wallet_after_buy, 2_500_000 - 900_000);

    let leased = lease_property(
        dir.path(),
        &PropertyActionRequest {
            property_id: "prop-1".to_owned(),
        },
    )
    .expect("lease");
    assert_eq!(leased.notice.action, "lease");
    assert_eq!(leased.notice.ledger_tx_id, None);
    assert_eq!(leased.notice.amount_display.as_deref(), Some("$90.00/day"));
    let PropertiesScreen::Ready { owned, .. } = &leased.screen else {
        panic!("expected ready properties");
    };
    let property = owned.iter().find(|p| p.id == "prop-1").expect("owned");
    assert!(property.leased);
    assert_eq!(property.status_label, "Leased");
    assert_eq!(property.lease_rent_cents_per_day, 9_000);
    assert_eq!(property.lease_rent_display, "$90.00/day");
    assert!(!property.can_sell);
    assert!(property.can_end_lease);
    assert_eq!(
        property.sell_blocked_reason.as_deref(),
        Some("This property is leased. End the lease before you sell it.")
    );
    assert_eq!(property.sale_value_cents, 675_000);
    assert_ledger_balanced(dir.path());

    // Selling while leased is refused in plain words and moves no money.
    let refused = sell_property(
        dir.path(),
        &PropertyActionRequest {
            property_id: "prop-1".to_owned(),
        },
    )
    .expect_err("leased property can not be sold");
    assert!(refused.to_string().contains("End the lease"), "{refused}");
    assert_eq!(wallet(dir.path()), wallet_after_buy);

    // Midnight: rent posts to the property holding account through the tick pipeline.
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    let midnight = t0 + 2;
    let info = advance_world(&loaded.store, &mut loaded.save, midnight * TICK_MS).expect("advance");
    assert_eq!(info.income_posted_cents, 9_000 + 88_080 + 196_000);
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist");
    assert_eq!(
        loaded
            .save
            .ledger
            .balance(&AccountId::from("prop-1:pending"))
            .expect("pending")
            .cents(),
        9_000
    );
    let collected = collect_income(
        dir.path(),
        &CollectIncomeRequest {
            target_kind: "property".to_owned(),
            target_id: "prop-1".to_owned(),
        },
    )
    .expect("collect rent");
    assert_eq!(collected.notice.collected_cents, 9_000);
    assert_eq!(wallet(dir.path()), wallet_after_buy - 7_200 + 9_000);
    assert_ledger_balanced(dir.path());

    // End the lease, then sell for 75% of the purchase price ($6,750).
    let ended = end_property_lease(
        dir.path(),
        &PropertyActionRequest {
            property_id: "prop-1".to_owned(),
        },
    )
    .expect("end lease");
    assert_eq!(ended.notice.action, "end_lease");
    let wallet_before_sale = wallet(dir.path());
    let city_before = balance(dir.path(), "city:vesper_bay");
    let sold = sell_property(
        dir.path(),
        &PropertyActionRequest {
            property_id: "prop-1".to_owned(),
        },
    )
    .expect("sell property");
    assert_eq!(sold.notice.action, "sell");
    assert_eq!(sold.notice.amount_display.as_deref(), Some("$6,750.00"));
    assert_eq!(
        sold.notice.ledger_tx_id.as_deref(),
        Some("property-prop-1-sell")
    );
    assert_eq!(wallet(dir.path()), wallet_before_sale + 675_000);
    assert_eq!(
        balance(dir.path(), "city:vesper_bay"),
        city_before - 675_000
    );
    assert_ledger_balanced(dir.path());
    let PropertiesScreen::Ready { owned, .. } = get_properties_screen(dir.path()).expect("screen")
    else {
        panic!("expected ready properties");
    };
    assert!(owned.is_empty());
    let save = load_world(dir.path()).expect("load").expect("world").save;
    assert!(save.properties.is_empty());
    assert!(save.property_leases.is_empty());
}

#[test]
fn unpaid_business_role_leaves_and_payroll_is_partial() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let t0 = near_midnight(dir.path());
    pin_clock(dir.path(), t0, |save| {
        // Leave $50.00 in the wallet: enough for two Front of House wages,
        // then a partial third wage and the last two leave.
        let wallet = AccountId::from("wallet:char-1");
        let have = save.ledger.balance(&wallet).expect("wallet").cents();
        save.ledger
            .transfer(
                "drain-payroll",
                "drain-payroll-key",
                "wallet:char-1",
                "source:sink",
                MoneyCents::from_cents(have - 5_000),
            )
            .expect("drain");
    });
    assert_eq!(wallet(dir.path()), 5_000);
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    let midnight = t0 + 2;
    let info = advance_world(&loaded.store, &mut loaded.save, midnight * TICK_MS)
        .expect("advance past midnight");
    // Corner Bar: $18 wage #1, $18 wage #2, then $14 partial (#3 leaves), $0 (#4 leaves).
    // Chop Shop crew treasury pays 2 Drivers $30 each = $60.
    assert_eq!(info.payroll_paid_cents, 5_000 + 6_000);
    assert_eq!(info.roles_departed, 2);
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist");
    assert_eq!(wallet(dir.path()), 0);
    let bar = loaded
        .save
        .businesses
        .iter()
        .find(|b| b.id == "biz-corner-bar")
        .expect("bar");
    assert_eq!(loaded.save.business_staff.get("biz-corner-bar"), Some(&2));
    let bar_roles = loaded
        .save
        .business_role_staff
        .get("biz-corner-bar")
        .expect("bar roles");
    assert_eq!(bar_roles.get("front_of_house"), Some(&2));
    // Two Front of House at half required staff: 98,400 * 0.5 = 49,200 base;
    // +10% revenue = 54,120; upkeep 30,000; wages 3,600; net 20,520.
    assert_eq!(bar.net_cents_per_day, 20_520);
    assert!(
        loaded
            .save
            .activity
            .iter()
            .any(|a| a.title == "Role left the business"
                && a.detail.contains("Corner Bar")
                && a.detail.contains("Front of House"))
    );
    assert_eq!(loaded.save.ledger.total_balance_cents(), 0);
    let BusinessesScreen::Ready { businesses, .. } =
        get_businesses_screen(dir.path()).expect("screen")
    else {
        panic!("expected ready screen");
    };
    let bar = businesses
        .iter()
        .find(|business| business.id == "biz-corner-bar")
        .expect("bar view");
    assert_eq!(bar.staff, 2);
    assert_eq!(bar.roles[0].staff, 2);
    assert!(bar.understaffed);
    assert_eq!(bar.payroll_display, "$36.00/day wages");
}

#[test]
fn max_staff_caps_hiring_before_role_caps_are_full() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    // Corner Bar: 4 Front of House + max 5 Muscle + max 2 Driver, but max_staff is 10.
    for _ in 0..5 {
        staff_business(
            dir.path(),
            &StaffBusinessRequest {
                business_id: "biz-corner-bar".to_owned(),
                role_id: "muscle".to_owned(),
            },
        )
        .expect("hire muscle up to 5");
    }
    staff_business(
        dir.path(),
        &StaffBusinessRequest {
            business_id: "biz-corner-bar".to_owned(),
            role_id: "driver".to_owned(),
        },
    )
    .expect("hire first driver to reach max staff");
    assert_eq!(wallet(dir.path()), 2_500_000 - 5 * 11_000 - 10_000);
    // The second Driver would fit the role (1 of 2) but max_staff (10 of 10) stops it.
    let refused = staff_business(
        dir.path(),
        &StaffBusinessRequest {
            business_id: "biz-corner-bar".to_owned(),
            role_id: "driver".to_owned(),
        },
    )
    .expect_err("max staff caps hiring");
    assert!(
        refused
            .to_string()
            .contains("Corner Bar is at max staff (10 of 10)."),
        "{refused}"
    );
    assert_eq!(wallet(dir.path()), 2_500_000 - 5 * 11_000 - 10_000);
    let BusinessesScreen::Ready { businesses, .. } =
        get_businesses_screen(dir.path()).expect("screen")
    else {
        panic!("expected ready screen");
    };
    let bar = &businesses[0];
    assert_eq!(bar.staff, 10);
    assert_eq!(bar.max_staff, 10);
    let driver = bar
        .roles
        .iter()
        .find(|role| role.role_id == "driver")
        .expect("driver role");
    assert_eq!(driver.staff, 1);
    assert_eq!(driver.max_staff, 2);
    assert!(!driver.can_hire);
    assert_eq!(
        driver.blocked_reason.as_deref(),
        Some("At max staff (10 of 10).")
    );
    let save = load_world(dir.path()).expect("load").expect("world").save;
    assert_eq!(
        save.business_role_staff
            .get("biz-corner-bar")
            .and_then(|roles| roles.get("driver")),
        Some(&1)
    );
    assert_eq!(save.ledger.total_balance_cents(), 0);
}
