//! Integration tests for the solo world lifecycle and the dashboard read model.

use std::path::Path;

use me_app::{
    AppError, CreateWorldRequest, DashboardState, DashboardView, WorldError, WorldSave, backup_dir,
    create_solo_world, get_dashboard, load_world, world_path,
};
use me_content::seed_pack;
use me_core::hash_canonical;

fn request_with(attributes: &[(&str, u8)]) -> CreateWorldRequest {
    CreateWorldRequest {
        player_name: "Alex".to_owned(),
        character_name: "Vito Moretti".to_owned(),
        background: "street_kid".to_owned(),
        portrait_id: "boss".to_owned(),
        attributes: attributes
            .iter()
            .map(|(id, value)| me_app::AttributeValue {
                attribute: (*id).to_owned(),
                value: *value,
            })
            .collect(),
    }
}

fn valid_request() -> CreateWorldRequest {
    request_with(&[
        ("strength", 6),
        ("agility", 6),
        ("endurance", 5),
        ("intellect", 5),
        ("cunning", 5),
        ("charisma", 5),
        ("connections", 4),
        ("nerve", 5),
        ("streetwise", 4),
    ])
}

fn ready(state: DashboardState) -> (DashboardView, me_app::LoadInfo) {
    match state {
        DashboardState::Ready { dashboard, load } => (*dashboard, load),
        DashboardState::NeedsWorld { .. } => panic!("expected a ready dashboard"),
    }
}

fn world_files(data_dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files: Vec<_> = std::fs::read_dir(backup_dir(data_dir))
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok().map(|e| e.path()))
                .filter(|path| path.extension().is_some_and(|ext| ext == "db"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

#[test]
fn empty_data_dir_asks_for_a_world_with_engine_options() {
    let dir = tempfile::tempdir().expect("temp dir");
    let state = get_dashboard(dir.path()).expect("dashboard call");
    let DashboardState::NeedsWorld { creation } = state else {
        panic!("an empty data dir must need a world");
    };
    assert_eq!(creation.attribute_budget, 45);
    assert_eq!(creation.attribute_min, 1);
    assert_eq!(creation.attribute_max, 100);
    assert_eq!(creation.attributes.len(), 9);
    assert_eq!(creation.backgrounds.len(), 5);
    assert_eq!(creation.portraits.len(), 4);
    assert_eq!(creation.world_name, "Vesper Bay");
    assert_eq!(creation.starting_cash_display, "$75,000.00");
    for background in &creation.backgrounds {
        let total: u32 = background.preset.iter().map(|v| u32::from(v.value)).sum();
        assert_eq!(total, 45, "background preset must spend the budget");
        assert_eq!(background.preset.len(), 9);
    }
}

#[test]
fn invalid_character_requests_are_rejected_without_leaving_files() {
    let dir = tempfile::tempdir().expect("temp dir");

    let low_sum = request_with(&[
        ("strength", 5),
        ("agility", 5),
        ("endurance", 5),
        ("intellect", 5),
        ("cunning", 5),
        ("charisma", 5),
        ("connections", 5),
        ("nerve", 5),
        ("streetwise", 4),
    ]);
    let error = create_solo_world(dir.path(), &low_sum).expect_err("44 points must fail");
    assert!(matches!(
        error,
        AppError::World(WorldError::AttributeBudget)
    ));
    assert!(error.to_string().contains("45"));

    let mut missing = valid_request();
    missing.attributes.pop();
    assert!(matches!(
        create_solo_world(dir.path(), &missing).expect_err("8 attributes must fail"),
        AppError::World(WorldError::AttributeBudget)
    ));

    let mut high = valid_request();
    high.attributes[0].value = 101;
    assert!(matches!(
        create_solo_world(dir.path(), &high).expect_err("value over limit must fail"),
        AppError::World(WorldError::AttributeRange)
    ));

    let mut duplicate = valid_request();
    duplicate.attributes[8] = duplicate.attributes[0].clone();
    assert!(matches!(
        create_solo_world(dir.path(), &duplicate).expect_err("duplicate attribute must fail"),
        AppError::World(WorldError::BadAttribute(_))
    ));

    let mut background = valid_request();
    background.background = "astronaut".to_owned();
    assert!(matches!(
        create_solo_world(dir.path(), &background).expect_err("unknown background must fail"),
        AppError::World(WorldError::BadBackground(_))
    ));

    let mut portrait = valid_request();
    portrait.portrait_id = "robot".to_owned();
    assert!(matches!(
        create_solo_world(dir.path(), &portrait).expect_err("unknown portrait must fail"),
        AppError::World(WorldError::BadPortrait)
    ));

    let mut name = valid_request();
    name.character_name = "V".to_owned();
    assert!(matches!(
        create_solo_world(dir.path(), &name).expect_err("short name must fail"),
        AppError::World(WorldError::BadName(_))
    ));

    assert!(!world_path(dir.path()).exists());
    assert!(world_files(dir.path()).is_empty());
}

#[test]
fn created_world_is_alive_with_real_ledger_state_and_ai_orgs() {
    let dir = tempfile::tempdir().expect("temp dir");
    let state = create_solo_world(dir.path(), &valid_request()).expect("create world");
    let (view, load) = ready(state);

    assert_eq!(load.source, "main");
    assert!(!load.used_backup);
    assert_eq!(load.state_hash.len(), 64);

    // Cash comes from the ledger: 7,500,000 stake minus a 5,000,000 front.
    assert_eq!(view.resources.cash_cents, 2_500_000);
    assert_eq!(view.resources.cash_display, "$25,000.00");
    // Two fronts at their engine-computed income: $808.80 + $1,900.00 per day.
    assert_eq!(view.businesses.len(), 2);
    assert!(view.businesses.iter().all(|b| b.active));
    assert!(
        view.businesses
            .iter()
            .all(|b| b.status_label == "Active" && b.status == "operating")
    );
    let daily: i64 = view.businesses.iter().map(|b| b.income_per_day_cents).sum();
    assert_eq!(daily, 80_880 + 190_000);
    assert_eq!(view.resources.cash_per_hour_display, "+$112.87/hr");
    assert_eq!(view.counts.businesses, 2);
    assert_eq!(view.counts.properties, 0);

    // Character and crew.
    assert_eq!(view.character.name, "Vito Moretti");
    assert_eq!(view.character.portrait_id, "boss");
    assert_eq!(view.character.background_label, "Street Kid");
    assert_eq!(view.character.rank_name, "Associate");
    assert_eq!(view.character.attributes.len(), 9);
    let total: u32 = view
        .character
        .attributes
        .iter()
        .map(|a| u32::from(a.value))
        .sum();
    assert_eq!(total, 45);
    let org = view.organization.as_ref().expect("crew");
    assert_eq!(org.name, "Vito Moretti Family");
    assert_eq!(org.member_count, 1);
    assert!(org.members[0].leader);

    // AI organizations come from the content pack.
    let pack = seed_pack();
    assert_eq!(view.territory.total_districts, 12);
    assert_eq!(view.territory.controlled_districts, 1);
    assert_eq!(view.territory.share_bps, 416);
    assert_eq!(view.territory.share_display, "4.2%");
    assert_eq!(
        view.territory
            .districts
            .iter()
            .filter(|d| d.controller_name == "Unclaimed")
            .count(),
        6
    );
    assert_eq!(view.territory.rivals.len(), pack.ai_org_templates.len());
    assert_eq!(view.territory.rivals.len(), 5);
    for template in &pack.ai_org_templates {
        let rival = view
            .territory
            .rivals
            .iter()
            .find(|rival| rival.name == template.name)
            .unwrap_or_else(|| panic!("rival {}", template.name));
        assert_eq!(rival.temperament, template.temperament.id());
        assert_eq!(rival.crest_color, template.crest_color);
        assert_eq!(rival.districts_held, 1);
        assert_eq!(rival.stance, "neutral");
        assert!(
            view.territory
                .districts
                .iter()
                .any(|d| d.controller_name == template.name && !d.controlled_by_player)
        );
    }

    // Events and activity exist and come from the saved world.
    assert_eq!(view.events.len(), pack.events.len());
    for event in &view.events {
        assert!(event.active);
        assert!(event.ends_in_seconds > 0);
        assert!(event.ends_in_display.starts_with("Ends in "));
    }
    assert!(view.activity.len() >= 5);
    assert!(view.activity.iter().all(|a| a.time_label == "just now"));
    assert!(!view.chat.connected);
    assert_eq!(view.chat.message, "Chat needs a connected world.");
    assert_eq!(view.notifications.unread, 1);
    assert_eq!(view.world.city_name, "Vesper Bay");
    assert!(!view.world.weather.code.is_empty());
    assert!(view.world.next_tick_seconds <= 60);
    assert!(view.world.next_day_seconds > 0);

    // Creation is stored in SQLite and survives a fresh load.
    let loaded = load_world(dir.path()).expect("load").expect("some world");
    assert_eq!(loaded.load.source, "main");
    assert_eq!(
        loaded.save.ai_organizations.len(),
        pack.ai_org_templates.len()
    );
    assert_eq!(
        loaded.save.ai_organizations[0].name,
        pack.ai_org_templates[0].name
    );
    assert_eq!(loaded.save.ai_organizations[0].personality, "cautious");
    assert_eq!(loaded.save.ai_organizations[0].districts_controlled, 1);
    assert_eq!(loaded.save.ai_organizations[0].businesses_owned, 1);
    assert_eq!(loaded.save.ledger.total_balance_cents(), 0);
    assert!(!world_files(dir.path()).is_empty());

    // A second creation is refused and the first world is untouched.
    let error = create_solo_world(dir.path(), &valid_request()).expect_err("exists");
    assert!(matches!(error, AppError::World(WorldError::WorldExists)));
    assert!(world_path(dir.path()).exists());
}

#[test]
fn state_hash_survives_save_load_and_dashboard_reload() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (first, load) = ready(create_solo_world(dir.path(), &valid_request()).expect("create"));

    let first_loaded = load_world(dir.path()).expect("load").expect("world");
    let save: &WorldSave = &first_loaded.save;
    let recomputed = hash_canonical(save).expect("hash").to_hex();
    assert_eq!(recomputed, load.state_hash);
    assert_eq!(first_loaded.load.state_hash, load.state_hash);

    let again = load_world(dir.path()).expect("load again").expect("world");
    assert_eq!(again.load.state_hash, load.state_hash);
    assert_eq!(again.save, first_loaded.save);

    let (second, load2) = ready(get_dashboard(dir.path()).expect("dashboard"));
    assert_eq!(load2.state_hash, load.state_hash);
    assert_eq!(second, first);

    // The save envelope checksum is valid and the payload equals the state.
    let envelope = first_loaded
        .store
        .load(me_app::world::WORLD_SAVE_ID)
        .expect("save");
    envelope.validate().expect("checksum");
    let payload_save: WorldSave = serde_json::from_value(envelope.payload).expect("payload");
    assert_eq!(&payload_save, save);

    // The canonical snapshot row is stored with a matching snapshot hash.
    let snapshot =
        me_store::repo::sim::current_snapshot(first_loaded.store.connection().expect("conn"))
            .expect("snapshot query")
            .expect("snapshot row");
    assert_eq!(snapshot.payload, serde_json::to_vec(save).expect("bytes"));
    let stored_hash: Vec<u8> = first_loaded
        .store
        .connection()
        .expect("conn")
        .query_row(
            "SELECT state_hash FROM snapshots WHERE is_current = 1",
            [],
            |row| row.get(0),
        )
        .expect("current snapshot hash");
    assert_eq!(
        stored_hash,
        load.state_hash.as_bytes().to_vec(),
        "snapshot state hash matches the state hash"
    );
}

#[test]
fn corrupt_main_save_falls_back_to_newest_backup_and_reports_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (original, load) = ready(create_solo_world(dir.path(), &valid_request()).expect("create"));
    let main = world_path(dir.path());
    std::fs::write(&main, b"this is not a sqlite database").expect("corrupt main");

    let (restored, restored_load) = ready(get_dashboard(dir.path()).expect("fallback dashboard"));
    assert_eq!(restored_load.source, "backup");
    assert!(restored_load.used_backup);
    let backup_name = restored_load.backup_name.clone().expect("backup name");
    assert!(backup_name.starts_with("world-backup-"));
    assert!(
        restored_load
            .label
            .contains("Restored the newest good backup")
    );
    assert!(restored_load.label.contains(&backup_name));
    assert_eq!(restored_load.state_hash, load.state_hash);
    assert_eq!(restored, original);

    // The main file is good again after the restore.
    me_store::verify_database(&main).expect("main restored and valid");
    let (_, next_load) = ready(get_dashboard(dir.path()).expect("second dashboard"));
    assert_eq!(next_load.source, "main");
    assert!(!next_load.used_backup);
}

#[test]
fn newest_backup_is_skipped_when_it_is_damaged() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (original, load) = ready(create_solo_world(dir.path(), &valid_request()).expect("create"));

    // Make a second, newer backup of the same world.
    {
        let mut store = me_store::WorldStore::open(&world_path(dir.path())).expect("open");
        std::thread::sleep(std::time::Duration::from_millis(5));
        store
            .backup(&backup_dir(dir.path()))
            .expect("second backup");
    }
    let backups = world_files(dir.path());
    assert!(backups.len() >= 2, "expected at least two backups");
    let newest = backups.last().expect("newest").clone();
    let older = backups[backups.len() - 2].clone();

    // Damage the newest backup and the main file.
    std::fs::write(&newest, b"broken backup").expect("corrupt backup");
    std::fs::write(world_path(dir.path()), b"broken main").expect("corrupt main");

    let (restored, restored_load) = ready(get_dashboard(dir.path()).expect("fallback"));
    assert!(restored_load.used_backup);
    let used = restored_load.backup_name.clone().expect("name");
    assert_ne!(
        used,
        newest.file_name().unwrap().to_string_lossy(),
        "the damaged backup must be skipped"
    );
    assert!(used.starts_with("world-backup-"));
    assert_eq!(restored, original);
    assert_eq!(restored_load.state_hash, load.state_hash);
    let _ = older;
}

#[test]
fn missing_main_file_is_restored_from_backup() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (original, _) = ready(create_solo_world(dir.path(), &valid_request()).expect("create"));
    std::fs::remove_file(world_path(dir.path())).expect("remove main");

    let (restored, load) = ready(get_dashboard(dir.path()).expect("restore"));
    assert_eq!(load.source, "backup");
    assert!(load.used_backup);
    assert_eq!(restored, original);
    assert!(world_path(dir.path()).exists());
}

#[test]
fn when_nothing_loads_the_error_is_plain_player_text() {
    let dir = tempfile::tempdir().expect("temp dir");
    create_solo_world(dir.path(), &valid_request()).expect("create");

    // Damage the main file and every backup.
    std::fs::write(world_path(dir.path()), b"broken").expect("corrupt main");
    for backup in world_files(dir.path()) {
        std::fs::write(backup, b"broken").expect("corrupt backup");
    }

    let error = get_dashboard(dir.path()).expect_err("nothing should load");
    let text = error.to_string();
    assert!(
        text.starts_with("We could not open your world."),
        "unexpected text: {text}"
    );
    assert!(text.contains("no good backup was found"));
    assert!(text.contains("Nothing was deleted"));
    assert!(!text.contains("sqlite"));
    assert!(!text.contains("SQLITE"));

    // The damaged files are still there for the player to recover by hand.
    assert!(world_path(dir.path()).exists());
}
