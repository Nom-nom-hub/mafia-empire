//! Phase 8 progression proof: a fresh world reaches a mid-tier business
//! through real jobs, rank unlocks, bought staff, collected income and the
//! ledger. No save fields are edited by hand.

use std::path::Path;

use me_app::{
    BuyBusinessRequest, CollectIncomeRequest, CreateWorldRequest, DashboardState,
    StaffBusinessRequest, StartJobRequest, WorldSave, advance_world, buy_business, collect_income,
    create_solo_world, load_world, persist_world, staff_business, start_job,
};
use me_core::time::{TICK_MS, TICKS_PER_DAY};
use me_core::{AccountId, CriminalRank};

const FIXED_TICK: u64 = 20_000 * TICKS_PER_DAY + 360;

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

fn save_of(dir: &Path) -> WorldSave {
    load_world(dir).expect("load").expect("world").save
}

/// Advance the real tick pipeline to `target_tick`, 8 hours at a time, and
/// move the engine clock with it so later actions see the new time.
fn advance_to(dir: &Path, target_tick: u64) {
    let mut loaded = load_world(dir).expect("load").expect("world");
    if loaded.save.tick >= target_tick {
        return;
    }
    while loaded.save.tick < target_tick {
        let next = (loaded.save.tick + 480).min(target_tick);
        advance_world(&loaded.store, &mut loaded.save, next * TICK_MS).expect("advance world");
    }
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist world");
    me_app::set_engine_clock_ms(Some(loaded.save.tick * TICK_MS));
}

fn wallet(save: &WorldSave) -> i64 {
    save.ledger
        .balance(&AccountId::from("wallet:char-1"))
        .map(|money| money.cents())
        .unwrap_or(0)
}

fn pending(save: &WorldSave, account: &str) -> i64 {
    save.ledger
        .balance(&AccountId::from(account))
        .map(|money| money.cents())
        .unwrap_or(0)
}

#[test]
fn fresh_world_reaches_runner_rank_then_buys_a_mid_tier_business() {
    let dir = tempfile::tempdir().expect("temp dir");
    me_app::set_engine_clock_ms(Some(FIXED_TICK * TICK_MS));
    let state = create_solo_world(dir.path(), &request()).expect("create world");
    assert!(matches!(state, DashboardState::Ready { .. }));

    // A fresh Associate has $25,000 after the starter Corner Bar and owns it.
    let save = save_of(dir.path());
    assert_eq!(wallet(&save), 2_500_000);
    assert_eq!(
        CriminalRank::from_xp(save.character.xp),
        CriminalRank::Associate
    );
    assert!(save.businesses.iter().any(|b| b.id == "biz-corner-bar"));

    // Buy Harbor Watch Services for $18,000 and staff its three guards.
    buy_business(
        dir.path(),
        &BuyBusinessRequest {
            business_def_id: "harbor_watch".to_owned(),
            district_id: Some("harbor_row".to_owned()),
        },
    )
    .expect("buy Harbor Watch");
    for _ in 0..3 {
        staff_business(
            dir.path(),
            &StaffBusinessRequest {
                business_id: "biz-1".to_owned(),
                role_id: "guard".to_owned(),
            },
        )
        .expect("hire guard");
    }

    // Play day by day: at most two pickpocket jobs per day so heat stays low,
    // collect business income when the wallet needs payroll or the next buy,
    // buy Sunset Laundromat when affordable, and wait out any jail term on the
    // tick pipeline. No save fields are edited by hand.
    let mut sunset_bought = false;
    let mut days = 0u32;
    loop {
        let save = save_of(dir.path());
        let rank = CriminalRank::from_xp(save.character.xp);
        let ready = wallet(&save)
            + pending(&save, "biz-corner-bar:pending")
            + pending(&save, "biz-1:pending")
            + if sunset_bought {
                pending(&save, "biz-2:pending")
            } else {
                0
            };
        if rank >= CriminalRank::Runner && ready >= 7_000_000 {
            break;
        }
        days += 1;
        assert!(
            days < 200,
            "a fresh world did not reach Runner with $70,000"
        );

        let mut jobs = 0u32;
        while jobs < 2 {
            let save = save_of(dir.path());
            if save.character.jail_until_tick > save.tick {
                advance_to(dir.path(), save.character.jail_until_tick + 1);
                continue;
            }
            let run = start_job(
                dir.path(),
                &StartJobRequest {
                    crime_id: "pickpocket".to_owned(),
                    district_id: None,
                },
            )
            .expect("pickpocket job");
            jobs += 1;
            if run.outcome.arrested {
                let until = run.outcome.jailed_until_tick.expect("jail release tick");
                advance_to(dir.path(), until + 1);
            }
        }

        // Collect when the wallet is low, then buy the laundromat when it is
        // affordable with enough left for the next payroll.
        let save = save_of(dir.path());
        let mut owned = vec!["biz-corner-bar", "biz-1"];
        if sunset_bought {
            owned.push("biz-2");
        }
        if wallet(&save) < 500_000 {
            for business_id in &owned {
                collect_income(
                    dir.path(),
                    &CollectIncomeRequest {
                        target_kind: "business".to_owned(),
                        target_id: (*business_id).to_owned(),
                    },
                )
                .expect("collect business income");
            }
        }
        if !sunset_bought {
            let save = save_of(dir.path());
            if wallet(&save) >= 800_000 + 2 * 2_500 + 200_000 {
                buy_business(
                    dir.path(),
                    &BuyBusinessRequest {
                        business_def_id: "sunset_laundromat".to_owned(),
                        district_id: Some("lantern_quarter".to_owned()),
                    },
                )
                .expect("buy the first affordable business");
                for _ in 0..2 {
                    staff_business(
                        dir.path(),
                        &StaffBusinessRequest {
                            business_id: "biz-2".to_owned(),
                            role_id: "front_of_house".to_owned(),
                        },
                    )
                    .expect("hire front of house");
                }
                sunset_bought = true;
            }
        }

        let save = save_of(dir.path());
        advance_to(dir.path(), save.tick + TICKS_PER_DAY);
    }
    assert!(
        sunset_bought,
        "the laundromat was bought with earned income"
    );
    assert_eq!(
        CriminalRank::from_xp(save_of(dir.path()).character.xp),
        CriminalRank::Runner
    );

    // Mid-tier Backroom Card Room costs $70,000 and unlocks at Runner.
    for business_id in ["biz-corner-bar", "biz-1", "biz-2"] {
        collect_income(
            dir.path(),
            &CollectIncomeRequest {
                target_kind: "business".to_owned(),
                target_id: business_id.to_owned(),
            },
        )
        .expect("collect business income");
    }
    let save = save_of(dir.path());
    assert!(wallet(&save) >= 7_000_000, "wallet {}", wallet(&save));
    let purchase = buy_business(
        dir.path(),
        &BuyBusinessRequest {
            business_def_id: "backroom_card_room".to_owned(),
            district_id: Some("lantern_quarter".to_owned()),
        },
    )
    .expect("buy mid-tier business at Runner rank");
    assert_eq!(purchase.notice.action, "buy");
    assert!(
        purchase
            .screen
            .owned_list()
            .iter()
            .any(|b| b.def_id == "backroom_card_room")
    );
    let save = save_of(dir.path());
    assert_eq!(
        save.ledger.total_balance_cents(),
        0,
        "ledger stays balanced"
    );
    assert_eq!(
        CriminalRank::from_xp(save.character.xp),
        CriminalRank::Runner
    );
}

trait OwnedList {
    fn owned_list(&self) -> Vec<&me_app::BusinessManageView>;
}

impl OwnedList for me_app::BusinessesScreen {
    fn owned_list(&self) -> Vec<&me_app::BusinessManageView> {
        match self {
            me_app::BusinessesScreen::Ready { businesses, .. } => businesses.iter().collect(),
            me_app::BusinessesScreen::NeedsWorld => Vec::new(),
        }
    }
}
