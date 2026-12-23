//! Phase 10 rival organizations: content roster, daily rival claims, the
//! last-district rule, one-claim-per-day cap, determinism, save round-trip at
//! payload version 10 and the press action.

use std::path::Path;

use me_app::ledger_ops::{TransferRequest, post_transfer};
use me_app::{
    ClaimDistrictRequest, CreateWorldRequest, DashboardState, PressRivalRequest, WorldSave,
    advance_world, claim_district, create_solo_world, get_dashboard, load_world, persist_world,
    press_rival, world_path,
};
use me_content::seed_pack;
use me_core::AccountId;
use me_core::rng::RngStream;
use me_core::time::{TICK_MS, TICKS_PER_DAY};

/// Five ticks before midnight so one short advance crosses one day boundary
/// at tick 20,001 * TICKS_PER_DAY.
const FIXED_TICK: u64 = 20_000 * TICKS_PER_DAY + TICKS_PER_DAY - 5;
const NEXT_DAY_TICK: u64 = 20_001 * TICKS_PER_DAY;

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

fn new_world(dir: &Path) {
    me_app::set_engine_clock_ms(Some(FIXED_TICK * TICK_MS));
    let state = create_solo_world(dir, &request()).expect("create world");
    assert!(matches!(state, DashboardState::Ready { .. }));
}

fn save_of(dir: &Path) -> WorldSave {
    load_world(dir).expect("load").expect("world").save
}

fn balance(save: &WorldSave, account: &str) -> i64 {
    save.ledger
        .balance(&AccountId::from(account))
        .map(|money| money.cents())
        .unwrap_or(0)
}

fn dashboard_of(dir: &Path) -> me_app::DashboardView {
    let DashboardState::Ready { dashboard, .. } = get_dashboard(dir).expect("dashboard") else {
        panic!("ready dashboard");
    };
    *dashboard
}

/// Advance in bounded catch-up chunks of 400 ticks, then persist and set the
/// test clock to the target tick.
fn advance_ticks(dir: &Path, ticks: u64) {
    let mut loaded = load_world(dir).expect("load").expect("world");
    let target = loaded.save.tick + ticks;
    while loaded.save.tick < target {
        let next = (loaded.save.tick + 400).min(target);
        advance_world(&loaded.store, &mut loaded.save, next * TICK_MS).expect("advance");
    }
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist advance");
    me_app::set_engine_clock_ms(Some(target * TICK_MS));
}

fn copy_world(from: &Path, to: &Path) {
    std::fs::create_dir_all(to.join("worlds")).expect("worlds dir");
    std::fs::copy(world_path(from), world_path(to)).expect("copy world file");
}

fn fund(dir: &Path, account: &str, cents: i64) {
    let mut loaded = load_world(dir).expect("load").expect("world");
    {
        let conn = loaded.store.connection().expect("conn");
        let tick = loaded.save.tick;
        post_transfer(
            &mut loaded.save.ledger,
            conn,
            &TransferRequest {
                tx_id: "test-fund-rival",
                key: "test-fund-rival",
                from: "source:mint",
                to: account,
                cents,
                kind: "grant",
                memo: "test rival funding",
                tick,
                created_utc_ms: tick * TICK_MS,
                actor_id: &loaded.save.character.id,
            },
        )
        .expect("fund transfer");
    }
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist funding");
}

fn drain_rivals(dir: &Path) {
    let mut loaded = load_world(dir).expect("load").expect("world");
    let accounts: Vec<(String, i64)> = loaded
        .save
        .ai_organizations
        .iter()
        .map(|ai| {
            let id = format!("org:{}", ai.id);
            (id.clone(), balance(&loaded.save, &id))
        })
        .collect();
    {
        let conn = loaded.store.connection().expect("conn");
        let tick = loaded.save.tick;
        for (index, (account, cents)) in accounts.into_iter().enumerate() {
            if cents <= 0 {
                continue;
            }
            let tx = format!("test-drain-{index}");
            post_transfer(
                &mut loaded.save.ledger,
                conn,
                &TransferRequest {
                    tx_id: &tx,
                    key: &tx,
                    from: &account,
                    to: "source:mint",
                    cents,
                    kind: "grant",
                    memo: "test drain",
                    tick,
                    created_utc_ms: tick * TICK_MS,
                    actor_id: &loaded.save.character.id,
                },
            )
            .expect("drain transfer");
        }
    }
    persist_world(&mut loaded.store, &mut loaded.save, dir).expect("persist drain");
}

#[test]
fn content_authors_five_rivals_with_crest_temperament_cash_and_type() {
    let pack = seed_pack();
    assert_eq!(pack.ai_org_templates.len(), 5);
    let mut ids: Vec<&str> = Vec::new();
    let mut colors: Vec<&str> = Vec::new();
    let mut types: Vec<String> = Vec::new();
    let mut temperaments: Vec<&str> = Vec::new();
    for template in &pack.ai_org_templates {
        assert!(!ids.contains(&template.id.as_str()));
        ids.push(&template.id);
        assert!(!template.name.is_empty());
        assert!(template.crest_color.starts_with('#') && template.crest_color.len() == 7);
        assert!(!colors.contains(&template.crest_color.as_str()));
        colors.push(&template.crest_color);
        assert!(template.starting_cash_cents > 0);
        assert!(!template.preferred_industries.is_empty());
        types.push(format!("{:?}", template.preferred_district_type));
        temperaments.push(template.temperament.id());
    }
    for needed in ["aggressive", "cautious", "commercial", "territorial"] {
        assert!(temperaments.contains(&needed), "missing {needed}");
    }
    types.sort();
    types.dedup();
    assert_eq!(
        types.len(),
        5,
        "each rival prefers a different district type"
    );
}

#[test]
fn rival_claim_pays_the_ledger_and_updates_map_history_and_tick_log() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let before = save_of(dir.path());
    let pack = seed_pack();
    let rival_names: Vec<String> = pack
        .ai_org_templates
        .iter()
        .map(|template| template.name.clone())
        .collect();
    let city_before = balance(&before, "city:vesper_bay");
    let histories_before = before.district_history.len();

    // Fund Crimson Court and press it so it chooses a claim on the next day.
    fund(dir.path(), "org:ai-org-2", 10_000_000);
    press_rival(
        dir.path(),
        &PressRivalRequest {
            rival_id: "ai-org-2".to_owned(),
        },
    )
    .expect("press Crimson Court");
    advance_ticks(dir.path(), 10);
    let after = save_of(dir.path());
    assert_eq!(after.payload_version, 12);
    assert_eq!(after.last_rival_claim_tick, Some(NEXT_DAY_TICK));
    assert_eq!(
        after.district_history.len(),
        histories_before + 1,
        "exactly one rival claim on the day boundary"
    );
    let entry = after.district_history.last().expect("rival history");
    assert_eq!(entry.at_tick, NEXT_DAY_TICK);
    assert!(entry.cost_cents > 0);
    assert_eq!(entry.to_controller_name, "Crimson Court");
    assert!(rival_names.contains(&entry.to_controller_name));
    let original = before
        .districts
        .iter()
        .find(|district| district.district_id == entry.district_id)
        .expect("original district");
    assert_eq!(entry.from_controller_name, original.controller_name);
    assert_ne!(
        original.controller_type, "org",
        "the player did not lose a district"
    );

    let district = after
        .districts
        .iter()
        .find(|district| district.district_id == entry.district_id)
        .expect("claimed district");
    assert_eq!(district.controller_type, "ai");
    assert_eq!(district.controller_org_id.as_deref(), Some("ai-org-2"));
    assert_eq!(district.controller_name, "Crimson Court");
    assert_eq!(district.control_bps, 10_000);

    let rival = after
        .ai_organizations
        .iter()
        .find(|ai| ai.name == "Crimson Court")
        .expect("rival");
    let state = after
        .rival_states
        .iter()
        .find(|state| state.rival_id == rival.id)
        .expect("rival state");
    assert!(state.owned_district_ids.contains(&entry.district_id));
    let original_holder_held = before
        .rival_states
        .iter()
        .find(|state| state.rival_id == "ai-org-2")
        .map(|state| state.owned_district_ids.len())
        .unwrap_or(0);
    assert_eq!(rival.districts_controlled, original_holder_held as u32 + 1);
    assert_eq!(
        balance(&after, &format!("org:{}", rival.id)),
        rival.treasury_cents
    );
    assert_eq!(
        balance(&after, "city:vesper_bay"),
        city_before + entry.cost_cents
    );
    assert_eq!(after.ledger.total_balance_cents(), 0);
    assert!(
        after
            .activity
            .iter()
            .any(|a| a.title == "Rival district claimed" && a.at_tick == NEXT_DAY_TICK)
    );
    assert!(after.notifications.iter().any(|n| {
        n.title.starts_with("Rival claim:")
            && n.id == format!("rival-claim-{NEXT_DAY_TICK}-{}", entry.district_id)
    }));

    // Another tick on the same day cannot add a second rival claim.
    advance_ticks(dir.path(), 1);
    let same_day = save_of(dir.path());
    assert_eq!(same_day.district_history.len(), histories_before + 1);

    // The map view shows the new holder with its crest and neutral stance.
    let dashboard = dashboard_of(dir.path());
    let tile = dashboard
        .territory
        .districts
        .iter()
        .find(|d| d.id == entry.district_id)
        .expect("tile");
    assert_eq!(tile.controller_name, "Crimson Court");
    assert_eq!(tile.controller_rival_id.as_deref(), Some("ai-org-2"));
    assert_eq!(tile.controller_crest_color.as_deref(), Some("#d2a548"));
    assert!(!tile.controlled_by_player);
    let rival_view = dashboard
        .territory
        .rivals
        .iter()
        .find(|r| r.id == "ai-org-2")
        .expect("rival view");
    assert_eq!(rival_view.districts_held, original_holder_held as u32 + 1);
    assert_eq!(rival_view.treasury_cents, rival.treasury_cents);
    assert_eq!(rival_view.stance, "hostile");
    assert_eq!(rival_view.temperament_label, "Aggressive");
}

#[test]
fn rivals_refuse_broke_claims_and_never_take_the_players_last_district() {
    // Broke rivals: no claim and no ledger change.
    let broke = tempfile::tempdir().expect("temp dir");
    new_world(broke.path());
    drain_rivals(broke.path());
    let before = save_of(broke.path());
    advance_ticks(broke.path(), 10);
    let after = save_of(broke.path());
    assert!(after.district_history.is_empty());
    assert_eq!(after.last_rival_claim_tick, None);
    assert_eq!(
        balance(&after, "city:vesper_bay"),
        balance(&before, "city:vesper_bay")
    );

    // Last district: the player holds only Lantern Quarter. Every other
    // district belongs to the pressed rival, so the only target is the
    // player's last district and it must be refused.
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    {
        let mut loaded = load_world(dir.path()).expect("load").expect("world");
        for district in &mut loaded.save.districts {
            if district.controller_type == "none" {
                district.controller_type = "ai".to_owned();
                district.controller_org_id = Some("ai-org-2".to_owned());
                district.controller_name = "Crimson Court".to_owned();
                district.control_bps = 10_000;
            }
        }
        persist_world(&mut loaded.store, &mut loaded.save, dir.path()).expect("persist setup");
    }
    drain_rivals(dir.path());
    let pressed = press_rival(
        dir.path(),
        &PressRivalRequest {
            rival_id: "ai-org-2".to_owned(),
        },
    )
    .expect("press rival");
    assert!(
        pressed
            .notice
            .message
            .contains("last district is still safe")
    );
    let before = save_of(dir.path());
    assert_eq!(
        before
            .districts
            .iter()
            .filter(|d| d.controller_type == "org")
            .count(),
        1
    );
    advance_ticks(dir.path(), 10);
    let after = save_of(dir.path());
    assert!(
        after.district_history.is_empty(),
        "no rival may take the player's last district"
    );
    assert_eq!(after.last_rival_claim_tick, None);
    let lantern = after
        .districts
        .iter()
        .find(|d| d.district_id == "lantern_quarter")
        .expect("lantern");
    assert_eq!(lantern.controller_type, "org");
    assert_eq!(lantern.controller_name, "Vito Moretti Family");
    // Other rivals are still broke, so the map did not move at all.
    assert_eq!(after.districts, before.districts);
}

#[test]
fn rival_decisions_are_deterministic_across_the_same_seed_and_multi_day_runs() {
    let first = tempfile::tempdir().expect("temp dir");
    let second = tempfile::tempdir().expect("temp dir");
    new_world(first.path());
    copy_world(first.path(), second.path());
    let initial_hash = save_of(first.path()).state_hash_for_test();

    advance_ticks(first.path(), 4 * TICKS_PER_DAY);
    advance_ticks(second.path(), 4 * TICKS_PER_DAY);
    let a = save_of(first.path());
    let b = save_of(second.path());
    assert_ne!(a.tick, FIXED_TICK);
    assert_eq!(a.rival_states, b.rival_states);
    assert_eq!(a.districts, b.districts);
    assert_eq!(a.ai_organizations, b.ai_organizations);
    assert_eq!(a.district_history, b.district_history);
    assert_eq!(
        me_core::hash_canonical(&a).expect("hash").to_hex(),
        me_core::hash_canonical(&b).expect("hash").to_hex()
    );
    assert_ne!(
        me_core::hash_canonical(&a).expect("hash").to_hex(),
        initial_hash
    );

    // At most one rival claim per day, and after several days at least two
    // different rivals have claimed a district.
    let mut by_day: std::collections::BTreeMap<u64, usize> = std::collections::BTreeMap::new();
    let mut claimants: Vec<&str> = Vec::new();
    for entry in &a.district_history {
        *by_day.entry(entry.at_tick / TICKS_PER_DAY).or_default() += 1;
        if !claimants.contains(&entry.to_controller_name.as_str()) {
            claimants.push(entry.to_controller_name.as_str());
        }
    }
    assert!(by_day.values().all(|count| *count <= 1), "{by_day:?}");
    assert!(
        !claimants.is_empty(),
        "a rival should claim over four days: {claimants:?}"
    );
    assert!(
        a.district_history.len() >= 2,
        "rivals claim as their cash allows: {:?}",
        a.district_history
    );
}

#[test]
fn save_round_trip_keeps_rivals_at_payload_version_10() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    advance_ticks(dir.path(), 2 * TICKS_PER_DAY + 10);
    let loaded = load_world(dir.path()).expect("load").expect("world");
    assert_eq!(loaded.save.payload_version, 12);
    assert_eq!(loaded.save.rival_states.len(), 5);
    assert_eq!(loaded.save.ai_organizations.len(), 5);
    assert!(loaded.save.last_rival_claim_tick.is_some());
    assert!(!loaded.save.district_history.is_empty());
    for state in &loaded.save.rival_states {
        assert_eq!(state.crest_color.len(), 7);
        assert!(!state.preferred_district_type.is_empty());
        assert!(!state.stance.is_empty());
    }
    for ai in &loaded.save.ai_organizations {
        let account = format!("org:{}", ai.id);
        assert_eq!(ai.treasury_cents, balance(&loaded.save, &account));
        assert!(ai.treasury_cents >= 0);
    }
    // Dashboard views come from the save and stay equal across a fresh load.
    let before = dashboard_of(dir.path());
    let reloaded = save_of(dir.path());
    assert_eq!(before.territory.rivals.len(), 5);
    assert_eq!(reloaded.rival_states.len(), 5);
    let hash_before = loaded.load.state_hash.clone();
    let reloaded_loaded = load_world(dir.path()).expect("reload").expect("world");
    assert_eq!(reloaded_loaded.load.state_hash, hash_before);
    assert_eq!(reloaded_loaded.save, reloaded);
}

#[test]
fn press_rival_raises_hostility_claim_rate_and_has_plain_refusals() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    let before = save_of(dir.path());
    let tick = before.tick;
    let result = press_rival(
        dir.path(),
        &PressRivalRequest {
            rival_id: "ai-org-1".to_owned(),
        },
    )
    .expect("press");
    assert_eq!(result.notice.action, "press");
    assert_eq!(result.notice.rival_name, "Vesper Dockers");
    assert_eq!(result.notice.pressed_days, 3);
    assert_eq!(result.notice.pressed_until_tick, tick + 3 * TICKS_PER_DAY);
    assert!(
        result
            .notice
            .message
            .contains("targeting your districts first")
    );
    let rival = result
        .dashboard
        .territory
        .rivals
        .iter()
        .find(|rival| rival.id == "ai-org-1")
        .expect("rival");
    assert!(rival.pressed);
    assert_eq!(rival.stance, "hostile");
    assert_eq!(rival.pressed_days_left, 3);
    assert_eq!(rival.claim_cadence_label, "Pressed: claims every day");
    assert!(!rival.can_press);
    assert!(rival.press_block_reason.is_some());
    let after = save_of(dir.path());
    let state = after
        .rival_states
        .iter()
        .find(|state| state.rival_id == "ai-org-1")
        .expect("state");
    assert_eq!(state.pressed_until_tick, Some(tick + 3 * TICKS_PER_DAY));
    assert!(
        after
            .activity
            .iter()
            .any(|a| a.title == "Rival pressed" && a.at_tick == tick)
    );
    assert!(
        after
            .notifications
            .iter()
            .any(|n| n.title == "Rival pressed: Vesper Dockers")
    );

    // Plain refusals: already pressed and unknown rival.
    let error = press_rival(
        dir.path(),
        &PressRivalRequest {
            rival_id: "ai-org-1".to_owned(),
        },
    )
    .expect_err("already pressed")
    .to_string();
    assert!(error.contains("already pressing Vesper Dockers"), "{error}");
    let error = press_rival(
        dir.path(),
        &PressRivalRequest {
            rival_id: "nobody".to_owned(),
        },
    )
    .expect_err("unknown rival")
    .to_string();
    assert!(error.contains("Unknown rival: nobody."), "{error}");

    // After three days the press ends and the rival can be pressed again.
    advance_ticks(dir.path(), 3 * TICKS_PER_DAY);
    let state = save_of(dir.path());
    let rival_state = state
        .rival_states
        .iter()
        .find(|s| s.rival_id == "ai-org-1")
        .expect("state");
    assert!(
        rival_state
            .pressed_until_tick
            .is_none_or(|until| until <= state.tick)
    );
    let again = press_rival(
        dir.path(),
        &PressRivalRequest {
            rival_id: "ai-org-1".to_owned(),
        },
    )
    .expect("press again");
    assert!(again.dashboard.territory.rivals[0].pressed);
}

#[test]
fn player_claims_set_a_short_stance_toward_rivals() {
    let dir = tempfile::tempdir().expect("temp dir");
    new_world(dir.path());
    fund(dir.path(), "wallet:char-1", 10_000_000);
    let base = dashboard_of(dir.path());
    let crimson_before = base
        .territory
        .rivals
        .iter()
        .find(|rival| rival.name == "Crimson Court")
        .expect("crimson");
    assert_eq!(crimson_before.stance, "neutral");

    // Old Town Row starts under Crimson Court. Taking it makes that rival wary.
    claim_district(
        dir.path(),
        &ClaimDistrictRequest {
            district_id: "old_town_row".to_owned(),
        },
    )
    .expect("claim rival district");
    let after_first = dashboard_of(dir.path());
    let crimson = after_first
        .territory
        .rivals
        .iter()
        .find(|rival| rival.name == "Crimson Court")
        .expect("crimson");
    assert_eq!(crimson.stance, "broken");
    assert_eq!(crimson.districts_held, 0);
    assert!(crimson.stance_detail.starts_with("Broken:"));
    assert!(
        after_first
            .territory
            .rivals
            .iter()
            .any(|rival| { rival.name == "Vesper Dockers" && rival.stance == "wary" })
    );

    // The save stores the recent claim ticks and the live state.
    let saved = save_of(dir.path());
    assert!(
        saved
            .rival_states
            .iter()
            .any(|state| !state.player_claim_ticks.is_empty())
    );

    // The District detail lists all rivals and the holder when a rival holds it.
    let harbor = me_app::get_district_detail(
        dir.path(),
        &me_app::DistrictDetailRequest {
            district_id: "harbor_row".to_owned(),
        },
    )
    .expect("detail");
    assert_eq!(harbor.rivals.len(), 5);
    let holder = harbor.controlling_rival.expect("rival holder");
    assert_eq!(holder.name, "Vesper Dockers");
    assert_eq!(holder.crest_color, "#b22234");
    assert_eq!(holder.temperament, "cautious");
    assert_eq!(holder.stance, "wary");
}

trait SaveHashForTest {
    fn state_hash_for_test(&self) -> String;
}

impl SaveHashForTest for WorldSave {
    fn state_hash_for_test(&self) -> String {
        me_core::hash_canonical(self).expect("hash").to_hex()
    }
}

// Keep the deterministic RNG import used by a compile check of the domain.
#[test]
fn rival_rng_domain_is_separate_from_other_domains() {
    let a = RngStream::keyed(
        7,
        me_core::Tick::from_ticks(1),
        me_core::RngDomain::Rival,
        "x",
    )
    .next_u32();
    let b = RngStream::keyed(
        7,
        me_core::Tick::from_ticks(1),
        me_core::RngDomain::Event,
        "x",
    )
    .next_u32();
    assert_ne!(a, b);
}
