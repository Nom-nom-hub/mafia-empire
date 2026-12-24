//! Application service for MAFIA EMPIRE.
//!
//! The Tauri shell calls only this crate. It owns the solo world lifecycle:
//! save and load with backup fallback, the tick pipeline, the dashboard read
//! model, the job catalogue and the business income actions.

pub mod balance;
pub mod businesses;
pub mod campaign;
pub mod crew;
pub mod jobs;
pub mod ledger_ops;
pub mod next_moves;
pub mod police;
pub mod proof;
pub mod properties;
pub mod rivals;
pub mod run;
pub mod territory;
pub mod tick;
pub mod wording;
pub mod world;

pub use balance::{BalanceReport, DayReport, FirstSessionReport, run_balance_report};
pub use businesses::{
    BusinessActionResult, BusinessIdRequest, BusinessListingView, BusinessManageView,
    BusinessNotice, BusinessRoleView, BusinessesScreen, BuyBusinessRequest, CollectIncomeRequest,
    CollectNotice, CollectResult, StaffBusinessRequest, UpgradeBusinessRequest, buy_business,
    close_business, collect_income, get_businesses_screen, sell_business, staff_business,
    upgrade_business,
};
pub use campaign::{
    BuyCampaignPerkRequest, CampaignPerkNotice, CampaignPerkResult, CampaignTrackView,
    buy_campaign_perk,
};
pub use crew::{
    AssignHelperRequest, CrewActionResult, CrewNotice, CrewScreen, DismissHelperRequest,
    HireHelperRequest, TrainHelperRequest, TrainSkillRequest, assign_helper, dismiss_helper,
    get_crew_screen, hire_helper, train_helper, train_skill,
};
pub use jobs::{
    JobOutcomeView, JobRunView, JobsScreen, StartJobRequest, get_jobs_screen, start_job,
};
pub use ledger_ops::persist_world;
pub use police::{
    DistrictHeatView, InvestigationView, PoliceActionResult, PoliceDistrictRequest,
    PoliceEmptyRequest, PoliceNotice, PoliceRecordView, PoliceView, bribe_official, hire_lawyer,
    jail_lawyer, lay_low, order_crew, pay_fixer, serve_jail_day,
};
pub use proof::{
    AppError, AppInfo, PROOF_SAVE_ID, PROOF_WORLD_ID, SqliteProbe, app_info, prove_sqlite,
};
pub use properties::{
    BuyPropertyRequest, BuyPropertyResult, PropertiesScreen, PropertyActionNotice,
    PropertyActionRequest, PropertyActionResult, PropertyPurchaseNotice, buy_property,
    end_property_lease, get_properties_screen, lease_property, sell_property,
};
pub use rivals::{
    AttackDistrictNotice, AttackDistrictRequest, AttackDistrictResult, DeclareWarNotice,
    DeclareWarRequest, DeclareWarResult, DemandTributeNotice, DemandTributeRequest,
    DemandTributeResult, DismissGuardNotice, DismissGuardRequest, DismissGuardResult,
    GuardDistrictNotice, GuardDistrictRequest, GuardDistrictResult, HireGuardRequest,
    OfferTruceNotice, OfferTruceRequest, OfferTruceResult, PressRivalNotice, PressRivalRequest,
    PressRivalResult, attack_district, declare_war, demand_tribute, dismiss_guard, guard_district,
    hire_guard, offer_truce, press_rival,
};
pub use run::{
    CelebrationRequest, CelebrationView, EndView, KeyNumberView, LegacyRunSave, LegacyRunView,
    MilestoneSave, MilestoneView, NewGameRequest, RivalRaceEntryView, RunEndSave, RunView,
    ScorePartView, acknowledge_celebration, new_game,
};
pub use territory::{
    ClaimDistrictNotice, ClaimDistrictRequest, ClaimDistrictResult, DistrictBusinessView,
    DistrictDetailRequest, DistrictDetailView, DistrictHistoryView, DistrictPropertyView,
    claim_district, get_district_detail,
};
pub use tick::{AdvanceInfo, OFFLINE_CAP_TICKS, advance_and_persist, advance_world};
pub use world::{
    AttributeOption, AttributeValue, BackgroundOption, ChatView, CreateWorldRequest,
    CreationOptions, DashboardState, DashboardView, DistrictHistorySave, ExposureView,
    GuardOfficerSave, GuardOfficerView, GuardOptionView, HelperSave, InvestigationSave, JobLogSave,
    LoadInfo, LoadedWorld, PoliceRecordSave, RaidHistorySave, RivalStateSave, RivalView,
    RivalWarSave, WORLD_PAYLOAD_VERSION, WarRecordSave, WarRecordView, WorldError, WorldSave,
    backup_dir, create_solo_world, creation_options, format_cents, get_dashboard, load_and_advance,
    load_world, set_engine_clock_ms, world_path,
};
