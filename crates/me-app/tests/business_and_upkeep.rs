//! Integration tests for Phase 6: the expanded content pack, business buying,
//! staffing and upgrading through the ledger, helper daily wages, helper
//! dismiss, and payload version 5 upgrading v2, v3 and v4 saves.

use std::path::Path;

use me_app::{
    BusinessesScreen, BuyBusinessRequest, CollectIncomeRequest, CreateWorldRequest, DashboardState,
    DismissHelperRequest, HireHelperRequest, PropertiesScreen, StaffBusinessRequest,
    UpgradeBusinessRequest, WorldSave, advance_world, buy_business, buy_property, collect_income,
    create_solo_world, dismiss_helper, get_businesses_screen, get_dashboard, get_properties_screen,
    hire_helper, load_world, persist_world, staff_business, upgrade_business, world_path,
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

    // Four districts: home, rival, one Residential and one Suburb.
    let DashboardState::Ready { dashboard, .. } = get_dashboard(dir.path()).expect("dashboard")
    else {
        panic!("expected ready dashboard");
    };
    assert_eq!(dashboard.territory.total_districts, 4);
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
    assert_eq!(unclaimed, 2);

    // Property market: 4 of 5 open in a fresh world; Walk-up is reachable.
    let PropertiesScreen::Ready { market, owned, .. } =
        get_properties_screen(dir.path()).expect("properties screen")
    else {
        panic!("expected ready properties");
    };
    assert!(owned.is_empty());
    assert_eq!(market.len(), 5);
    let open: Vec<&str> = market
        .iter()
        .filter(|listing| listing.available)
        .map(|listing| listing.def_id.as_str())
        .collect();
    assert_eq!(open.len(), 4, "{open:?}");
    for id in [
        "lantern_rentals",
        "walkup_apartment",
        "maple_heights_duplex",
        "old_town_lockup",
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
        market_summary.contains("1 of 3 businesses are open"),
        "{market_summary}"
    );
    let laundromat = businesses
        .iter()
        .find(|listing| listing.def_id == "sunset_laundromat")
        .expect("laundromat");
    assert!(laundromat.available, "{:?}", laundromat.unavailable_reason);
    assert_eq!(laundromat.price_cents, 800_000);
    // Lantern Quarter demand 8,200 bps, 2 staff: gross 24,600 - wages 1,000 - upkeep 5,000.
    assert_eq!(laundromat.income_per_day_cents, 18_600);
    assert_eq!(
        laundromat.income_per_day_display,
        "$186.00/day at full staff"
    );
    assert_eq!(laundromat.staff_note, "Needs 2 staff · opens with 0 staff");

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
    assert_eq!(shop.staff_display, "0 of 2 staff");
    assert!(shop.understaffed);
    assert_eq!(shop.status_label, "Understaffed");
    assert_eq!(shop.income_per_day_display, "No income");
    assert!(shop.status_detail.contains("No staff hired yet"));
    assert!(shop.can_hire_staff);
    assert_eq!(shop.hire_staff_label, "Hire staff");
    assert_eq!(shop.hire_staff_cost_cents, 2_500);
    assert_eq!(shop.hire_staff_blocked_reason, None);
    assert_eq!(shop.next_tier, Some(1));
    assert_eq!(shop.upgrade_cost_cents, Some(200_000));
    assert_eq!(shop.upgrade_label, "Upgrade to Tier 1");
    assert_eq!(shop.upgrade_blocked_reason, None);
    assert_eq!(shop.tier_multiplier_display, "Tier 0 · x1.00 output");

    // The two starter businesses are fully staffed and say so.
    let bar = businesses
        .iter()
        .find(|business| business.id == "biz-corner-bar")
        .expect("bar");
    assert_eq!(bar.staff_display, "4 of 4 staff");
    assert!(!bar.can_hire_staff);
    assert_eq!(
        bar.hire_staff_blocked_reason.as_deref(),
        Some("Fully staffed (4 of 4).")
    );
    assert_eq!(bar.upgrade_cost_cents, Some(1_250_000));
    assert_eq!(bar.upgrade_blocked_reason, None);
    assert_eq!(bar.income_per_day_cents, 60_400);
    assert_eq!(bar.status_label, "Active");

    // Hire one staff: $25 signing fee (5 x $5 wage) leaves the wallet.
    let staffed = staff_business(
        dir.path(),
        &StaffBusinessRequest {
            business_id: "biz-1".to_owned(),
        },
    )
    .expect("hire first staff");
    assert_eq!(staffed.notice.action, "staff");
    assert_eq!(
        staffed.notice.ledger_tx_id.as_deref(),
        Some("business-biz-1-staff-1")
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
    assert_eq!(shop.staff_display, "1 of 2 staff");
    assert!(shop.understaffed);
    // Half staff in Lantern Quarter: 30,000 * 0.82 * 0.5 = 12,300; minus 500 wages and 5,000 upkeep.
    assert_eq!(shop.income_per_day_cents, 6_800);
    assert_eq!(shop.income_per_day_display, "$68.00/day");
    assert_eq!(shop.payroll_display, "$5.00/day wages");
    assert!(
        shop.status_detail.contains("50% of full"),
        "{}",
        shop.status_detail
    );

    // Hire the second staff: the business is full and starts earning fully.
    let staffed = staff_business(
        dir.path(),
        &StaffBusinessRequest {
            business_id: "biz-1".to_owned(),
        },
    )
    .expect("hire second staff");
    assert_eq!(
        staffed.notice.ledger_tx_id.as_deref(),
        Some("business-biz-1-staff-2")
    );
    assert_eq!(wallet(dir.path()), 1_700_000 - 5_000);
    let BusinessesScreen::Ready { businesses, .. } = &staffed.screen else {
        panic!("expected ready screen");
    };
    let shop = businesses
        .iter()
        .find(|business| business.id == "biz-1")
        .expect("new business");
    assert_eq!(shop.staff_display, "2 of 2 staff");
    assert!(!shop.understaffed);
    assert_eq!(shop.status_label, "Active");
    assert_eq!(shop.income_per_day_cents, 18_600);
    assert_eq!(shop.income_per_day_display, "$186.00/day");
    assert_eq!(shop.payroll_display, "$10.00/day wages");
    assert!(!shop.can_hire_staff);
    assert_eq!(
        shop.hire_staff_blocked_reason.as_deref(),
        Some("Fully staffed (2 of 2).")
    );

    // A third staff member is refused with plain words and no ledger move.
    let refused = staff_business(
        dir.path(),
        &StaffBusinessRequest {
            business_id: "biz-1".to_owned(),
        },
    )
    .expect_err("already full");
    assert!(
        refused.to_string().contains("already fully staffed"),
        "{refused}"
    );
    assert_eq!(wallet(dir.path()), 1_700_000 - 5_000);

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
    assert_eq!(wallet(dir.path()), 1_700_000 - 5_000 - 200_000);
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
    // Full staff at tier 1: 30,000 * 0.82 * 1.25 = 30,750; minus 1,000 wages and 5,000 upkeep.
    assert_eq!(shop.income_per_day_cents, 24_750);
    assert_eq!(shop.income_per_day_display, "$247.50/day");
    assert_eq!(shop.tier_multiplier_display, "Tier 1 · x1.25 output");
    assert_eq!(shop.next_tier, Some(2));
    assert_eq!(shop.upgrade_cost_cents, Some(400_000));
    let dash_biz = dashboard
        .businesses
        .iter()
        .find(|business| business.id == "biz-1")
        .expect("dashboard business");
    assert_eq!(dash_biz.income_per_day_cents, 24_750);
    assert!(dash_biz.active);

    // Midnight: the tick pipeline posts the new business's net income, and
    // Collect moves it to the wallet through the ledger.
    let mut loaded = load_world(dir.path()).expect("load").expect("world");
    let midnight = t0 + 2;
    let info = advance_world(&loaded.store, &mut loaded.save, midnight * TICK_MS)
        .expect("advance past midnight");
    assert!(info.income_posted_cents >= 24_750);
    assert_eq!(info.wages_paid_cents, 0, "no helpers hired yet");
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist");
    assert_eq!(
        loaded
            .save
            .ledger
            .balance(&AccountId::from("biz-1:pending"))
            .expect("pending")
            .cents(),
        24_750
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
    assert_eq!(collected.notice.collected_cents, 24_750);
    assert_eq!(collected.notice.title, "Collected $247.50");
    assert_eq!(wallet(dir.path()), before + 24_750);
    assert_ledger_balanced(dir.path());

    // Spend the cash on a property so the wallet is short for the bar upgrade.
    buy_property(
        dir.path(),
        &me_app::BuyPropertyRequest {
            property_def_id: "lantern_rentals".to_owned(),
            district_id: Some("lantern_quarter".to_owned()),
        },
    )
    .expect("buy lantern rentals");
    let cash_now = wallet(dir.path());
    assert!(cash_now < 1_250_000, "wallet is short: {cash_now}");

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
    persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist");
    assert_eq!(wallet(dir.path()), before - 4_500);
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
    assert_eq!(wallet(dir.path()), wallet_before_next_day);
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
    assert_eq!(info.wages_paid_cents, 50, "only the available cash is paid");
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
fn payload_v5_upgrades_v2_v3_and_v4_saves_and_keeps_their_legacy_hash() {
    let reference = tempfile::tempdir().expect("temp dir");
    new_world(reference.path());
    let reference_save = load_world(reference.path())
        .expect("load")
        .expect("world")
        .save;
    assert_eq!(reference_save.payload_version, 5);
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
        assert_eq!(loaded.save.payload_version, 5, "v{version} upgraded");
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
        assert_eq!(
            loaded.load.state_hash, fresh_hash,
            "v{version} upgrades to the same v5 state"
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
    assert_eq!(wallet(dir.path()), 2_500_000 - 1_800_000 + 9_000);
    assert_ledger_balanced(dir.path());
}
