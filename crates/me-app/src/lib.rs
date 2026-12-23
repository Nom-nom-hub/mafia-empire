//! Application service for MAFIA EMPIRE.
//!
//! The Tauri shell calls only this crate. Phase 0 provides app information and
//! the end-to-end SQLite proof: open a world database, apply the migration,
//! write a versioned save, read it back and verify integrity.

pub mod proof;
pub mod world;

pub use proof::{
    AppError, AppInfo, PROOF_SAVE_ID, PROOF_WORLD_ID, SqliteProbe, app_info, prove_sqlite,
};
pub use world::{
    AttributeOption, AttributeValue, BackgroundOption, ChatView, CreateWorldRequest,
    CreationOptions, DashboardState, DashboardView, LoadInfo, LoadedWorld, WorldError, WorldSave,
    backup_dir, create_solo_world, creation_options, format_cents, get_dashboard, load_world,
    world_path,
};
