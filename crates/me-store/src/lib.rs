//! SQLite persistence for MAFIA EMPIRE.
//!
//! Provides the migration runner (schema v1 to v2), the versioned save
//! envelope with a BLAKE3 integrity check, repository modules over the full
//! game schema, and the world store with ledger-checked integrity, online
//! backups, rotation and verified restore.

mod error;
pub mod migrations;
pub mod repo;
pub mod save;
mod world_store;

pub use error::StoreError;
pub use migrations::{SCHEMA_VERSION, migrate, schema_version};
pub use repo::{
    AccountRow, AchievementRow, BusinessRow, CharacterRow, ChatMessageRow, Direction, DistrictRow,
    EntryRow, MemberRow, NewBusiness, NewCharacter, NewChatMessage, NewItem, NewListing,
    NewNotification, NewOrganization, NewPlayer, NewPosting, NewProperty, NewSnapshot,
    NewTransaction, NewVehicle, NewWorldEvent, NotificationRow, OrganizationRow, PlayerRow,
    PropertyRow, RankRow, RecordRow, SnapshotRow, TreatyRow, WarRow, WorldEventRow,
};
pub use save::{SAVE_FORMAT_VERSION, SAVE_MAGIC, SaveEnvelope};
pub use world_store::{
    BACKUPS_KEPT, BackupInfo, BackupSnapshot, WorldStore, read_backup_snapshot, verify_database,
};
