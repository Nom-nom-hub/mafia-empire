//! SQLite persistence for MAFIA EMPIRE.
//!
//! Phase 0 provides the migration runner, the first world migration, the
//! versioned save envelope with a BLAKE3 integrity check, and the world store.

mod error;
pub mod migrations;
pub mod save;
mod world_store;

pub use error::StoreError;
pub use migrations::{SCHEMA_VERSION, migrate, schema_version};
pub use save::{SAVE_FORMAT_VERSION, SAVE_MAGIC, SaveEnvelope};
pub use world_store::WorldStore;
