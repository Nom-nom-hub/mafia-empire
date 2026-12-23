#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use me_app::{
    AppInfo, AssignHelperRequest, BusinessActionResult, BusinessIdRequest, BusinessesScreen,
    CelebrationRequest,
    BuyBusinessRequest, BuyPropertyRequest, BuyPropertyResult, ClaimDistrictRequest,
    ClaimDistrictResult, CollectIncomeRequest, CollectResult, CreateWorldRequest,
    CrewActionResult, CrewScreen, DashboardState, DismissHelperRequest, DistrictDetailRequest,
    DistrictDetailView, HireHelperRequest, JobRunView, JobsScreen, PropertiesScreen,
    PropertyActionRequest, PropertyActionResult, SqliteProbe, StaffBusinessRequest,
    NewGameRequest, StartJobRequest, TrainHelperRequest, TrainSkillRequest,
    UpgradeBusinessRequest,
};
use tauri::Manager;

/// Version and contract numbers of the running build.
#[tauri::command]
fn app_version() -> AppInfo {
    me_app::app_info()
}

/// Liveness check for the IPC bridge.
#[tauri::command]
fn app_health() -> &'static str {
    "ok"
}

/// Phase 0 proof: open the world database in the app data folder, apply the
/// migration, write and read back the versioned save, and check integrity.
#[tauri::command]
async fn sqlite_proof(app: tauri::AppHandle) -> Result<SqliteProbe, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::prove_sqlite(&data_dir))
        .await
        .map_err(|error| format!("proof task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// One call for the dashboard screen: returns the live dashboard, or the
/// options to create the first solo world when none exists yet.
#[tauri::command]
async fn dashboard(app: tauri::AppHandle) -> Result<DashboardState, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::get_dashboard(&data_dir))
        .await
        .map_err(|error| format!("dashboard task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Close a full-screen milestone celebration card; play continues.
#[tauri::command]
async fn acknowledge_celebration(
    app: tauri::AppHandle,
    request: CelebrationRequest,
) -> Result<DashboardState, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || {
        me_app::acknowledge_celebration(&data_dir, &request)
    })
    .await
    .map_err(|error| format!("celebration task failed: {error}"))?
    .map_err(|error| error.to_string())
}

/// Start a fresh run from an ended one and keep the legacy record.
#[tauri::command]
async fn new_game(
    app: tauri::AppHandle,
    request: NewGameRequest,
) -> Result<DashboardState, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::new_game(&data_dir, &request))
        .await
        .map_err(|error| format!("new game task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Create the solo world and the first character in one call.
#[tauri::command]
async fn create_world(
    app: tauri::AppHandle,
    request: CreateWorldRequest,
) -> Result<DashboardState, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::create_solo_world(&data_dir, &request))
        .await
        .map_err(|error| format!("creation task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Start a Job screen: real catalogue, job log and world clock.
#[tauri::command]
async fn jobs(app: tauri::AppHandle) -> Result<JobsScreen, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::get_jobs_screen(&data_dir))
        .await
        .map_err(|error| format!("jobs task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Start one job through the engine and return the real outcome.
#[tauri::command]
async fn start_job(
    app: tauri::AppHandle,
    request: StartJobRequest,
) -> Result<JobRunView, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::start_job(&data_dir, &request))
        .await
        .map_err(|error| format!("job task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Manage Business screen: owned businesses, properties and pending income.
#[tauri::command]
async fn businesses(app: tauri::AppHandle) -> Result<BusinessesScreen, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::get_businesses_screen(&data_dir))
        .await
        .map_err(|error| format!("businesses task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Collect pending income through the ledger.
#[tauri::command]
async fn collect_income(
    app: tauri::AppHandle,
    request: CollectIncomeRequest,
) -> Result<CollectResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::collect_income(&data_dir, &request))
        .await
        .map_err(|error| format!("collect task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Buy one business through the ledger.
#[tauri::command]
async fn buy_business(
    app: tauri::AppHandle,
    request: BuyBusinessRequest,
) -> Result<BusinessActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::buy_business(&data_dir, &request))
        .await
        .map_err(|error| format!("business purchase task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Hire one staff member for a business through the ledger.
#[tauri::command]
async fn staff_business(
    app: tauri::AppHandle,
    request: StaffBusinessRequest,
) -> Result<BusinessActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::staff_business(&data_dir, &request))
        .await
        .map_err(|error| format!("staffing task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Upgrade one business to the next tier through the ledger.
#[tauri::command]
async fn upgrade_business(
    app: tauri::AppHandle,
    request: UpgradeBusinessRequest,
) -> Result<BusinessActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::upgrade_business(&data_dir, &request))
        .await
        .map_err(|error| format!("upgrade task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Sell one business back to the city through the ledger.
#[tauri::command]
async fn sell_business(
    app: tauri::AppHandle,
    request: BusinessIdRequest,
) -> Result<BusinessActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::sell_business(&data_dir, &request))
        .await
        .map_err(|error| format!("sell task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Close one business and remove it from holdings.
#[tauri::command]
async fn close_business(
    app: tauri::AppHandle,
    request: BusinessIdRequest,
) -> Result<BusinessActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::close_business(&data_dir, &request))
        .await
        .map_err(|error| format!("close task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Crew screen: helper roster, character skills and assignments.
#[tauri::command]
async fn crew(app: tauri::AppHandle) -> Result<CrewScreen, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::get_crew_screen(&data_dir))
        .await
        .map_err(|error| format!("crew task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Hire one helper through the ledger.
#[tauri::command]
async fn hire_helper(
    app: tauri::AppHandle,
    request: HireHelperRequest,
) -> Result<CrewActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::hire_helper(&data_dir, &request))
        .await
        .map_err(|error| format!("hire task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Train one character skill rank through the ledger.
#[tauri::command]
async fn train_skill(
    app: tauri::AppHandle,
    request: TrainSkillRequest,
) -> Result<CrewActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::train_skill(&data_dir, &request))
        .await
        .map_err(|error| format!("skill task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Train one helper skill rank at once through the ledger.
#[tauri::command]
async fn train_helper(
    app: tauri::AppHandle,
    request: TrainHelperRequest,
) -> Result<CrewActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::train_helper(&data_dir, &request))
        .await
        .map_err(|error| format!("helper training task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Assign a helper to a job, or take the helper off the job.
#[tauri::command]
async fn assign_helper(
    app: tauri::AppHandle,
    request: AssignHelperRequest,
) -> Result<CrewActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::assign_helper(&data_dir, &request))
        .await
        .map_err(|error| format!("assign task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Dismiss one helper; the daily wage stops.
#[tauri::command]
async fn dismiss_helper(
    app: tauri::AppHandle,
    request: DismissHelperRequest,
) -> Result<CrewActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::dismiss_helper(&data_dir, &request))
        .await
        .map_err(|error| format!("dismiss task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Properties screen: the property market and owned properties.
#[tauri::command]
async fn properties(app: tauri::AppHandle) -> Result<PropertiesScreen, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::get_properties_screen(&data_dir))
        .await
        .map_err(|error| format!("properties task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Buy one property through the ledger.
#[tauri::command]
async fn buy_property(
    app: tauri::AppHandle,
    request: BuyPropertyRequest,
) -> Result<BuyPropertyResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::buy_property(&data_dir, &request))
        .await
        .map_err(|error| format!("property purchase task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Sell one property back to the city through the ledger.
#[tauri::command]
async fn sell_property(
    app: tauri::AppHandle,
    request: PropertyActionRequest,
) -> Result<PropertyActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::sell_property(&data_dir, &request))
        .await
        .map_err(|error| format!("property sale task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Lease out one owned property.
#[tauri::command]
async fn lease_property(
    app: tauri::AppHandle,
    request: PropertyActionRequest,
) -> Result<PropertyActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::lease_property(&data_dir, &request))
        .await
        .map_err(|error| format!("property lease task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// End an active property lease early.
#[tauri::command]
async fn end_property_lease(
    app: tauri::AppHandle,
    request: PropertyActionRequest,
) -> Result<PropertyActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::end_property_lease(&data_dir, &request))
        .await
        .map_err(|error| format!("end lease task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Claim one district for the player crew through the ledger.
#[tauri::command]
async fn claim_district(
    app: tauri::AppHandle,
    request: ClaimDistrictRequest,
) -> Result<ClaimDistrictResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::claim_district(&data_dir, &request))
        .await
        .map_err(|error| format!("claim task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// District detail: local businesses, properties, adjacency bonus and history.
#[tauri::command]
async fn district_detail(
    app: tauri::AppHandle,
    request: DistrictDetailRequest,
) -> Result<DistrictDetailView, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::get_district_detail(&data_dir, &request))
        .await
        .map_err(|error| format!("district detail task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Station one guard in a player-controlled district.
#[tauri::command]
async fn guard_district(
    app: tauri::AppHandle,
    request: me_app::GuardDistrictRequest,
) -> Result<me_app::GuardDistrictResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::guard_district(&data_dir, &request))
        .await
        .map_err(|error| format!("guard_district task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Press one rival crew for a few days.
#[tauri::command]
async fn press_rival(
    app: tauri::AppHandle,
    request: me_app::PressRivalRequest,
) -> Result<me_app::PressRivalResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::press_rival(&data_dir, &request))
        .await
        .map_err(|error| format!("press rival task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Hire one named guard officer in a player-controlled district.
#[tauri::command]
async fn hire_guard(
    app: tauri::AppHandle,
    request: me_app::HireGuardRequest,
) -> Result<me_app::GuardDistrictResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::hire_guard(&data_dir, &request))
        .await
        .map_err(|error| format!("hire guard task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Dismiss one named guard officer.
#[tauri::command]
async fn dismiss_guard(
    app: tauri::AppHandle,
    request: me_app::DismissGuardRequest,
) -> Result<me_app::DismissGuardResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::dismiss_guard(&data_dir, &request))
        .await
        .map_err(|error| format!("dismiss guard task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Declare war on one rival crew.
#[tauri::command]
async fn declare_war(
    app: tauri::AppHandle,
    request: me_app::DeclareWarRequest,
) -> Result<me_app::DeclareWarResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::declare_war(&data_dir, &request))
        .await
        .map_err(|error| format!("declare war task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Attack one rival-held district.
#[tauri::command]
async fn attack_district(
    app: tauri::AppHandle,
    request: me_app::AttackDistrictRequest,
) -> Result<me_app::AttackDistrictResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::attack_district(&data_dir, &request))
        .await
        .map_err(|error| format!("attack district task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Offer a truce gift to a hostile rival.
#[tauri::command]
async fn offer_truce(
    app: tauri::AppHandle,
    request: me_app::OfferTruceRequest,
) -> Result<me_app::OfferTruceResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::offer_truce(&data_dir, &request))
        .await
        .map_err(|error| format!("offer truce task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Demand tribute from a rival.
#[tauri::command]
async fn demand_tribute(
    app: tauri::AppHandle,
    request: me_app::DemandTributeRequest,
) -> Result<me_app::DemandTributeResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::demand_tribute(&data_dir, &request))
        .await
        .map_err(|error| format!("demand tribute task failed: {error}"))?
        .map_err(|error| error.to_string())
}


/// Bribe the official on a district investigation.
#[tauri::command]
async fn bribe_official(
    app: tauri::AppHandle,
    request: me_app::PoliceDistrictRequest,
) -> Result<me_app::PoliceActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::bribe_official(&data_dir, &request))
        .await
        .map_err(|error| format!("bribe official task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Police action: lay low.
#[tauri::command]
async fn lay_low(
    app: tauri::AppHandle,
    request: me_app::PoliceEmptyRequest,
) -> Result<me_app::PoliceActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::lay_low(&data_dir, &request))
        .await
        .map_err(|error| format!("lay low task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Police action: hire lawyer.
#[tauri::command]
async fn hire_lawyer(
    app: tauri::AppHandle,
    request: me_app::PoliceEmptyRequest,
) -> Result<me_app::PoliceActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::hire_lawyer(&data_dir, &request))
        .await
        .map_err(|error| format!("hire lawyer task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Police action: jail lawyer.
#[tauri::command]
async fn jail_lawyer(
    app: tauri::AppHandle,
    request: me_app::PoliceEmptyRequest,
) -> Result<me_app::PoliceActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::jail_lawyer(&data_dir, &request))
        .await
        .map_err(|error| format!("jail lawyer task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Police action: pay fixer.
#[tauri::command]
async fn pay_fixer(
    app: tauri::AppHandle,
    request: me_app::PoliceEmptyRequest,
) -> Result<me_app::PoliceActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::pay_fixer(&data_dir, &request))
        .await
        .map_err(|error| format!("pay fixer task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Police action: order crew.
#[tauri::command]
async fn order_crew(
    app: tauri::AppHandle,
    request: me_app::PoliceEmptyRequest,
) -> Result<me_app::PoliceActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::order_crew(&data_dir, &request))
        .await
        .map_err(|error| format!("order crew task failed: {error}"))?
        .map_err(|error| error.to_string())
}

/// Police action: serve jail day.
#[tauri::command]
async fn serve_jail_day(
    app: tauri::AppHandle,
    request: me_app::PoliceEmptyRequest,
) -> Result<me_app::PoliceActionResult, String> {
    let data_dir: PathBuf = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("no app data directory: {error}"))?;

    tauri::async_runtime::spawn_blocking(move || me_app::serve_jail_day(&data_dir, &request))
        .await
        .map_err(|error| format!("serve jail day task failed: {error}"))?
        .map_err(|error| error.to_string())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            app_version,
            app_health,
            sqlite_proof,
            dashboard,
            create_world,
            jobs,
            start_job,
            businesses,
            collect_income,
            buy_business,
            staff_business,
            upgrade_business,
            sell_business,
            close_business,
            crew,
            hire_helper,
            train_skill,
            train_helper,
            assign_helper,
            dismiss_helper,
            properties,
            buy_property,
            sell_property,
            lease_property,
            end_property_lease,
            claim_district,
            district_detail,
            guard_district,
            press_rival,
            hire_guard,
            dismiss_guard,
            declare_war,
            attack_district,
            offer_truce,
            demand_tribute,
            bribe_official,
            lay_low,
            hire_lawyer,
            jail_lawyer,
            pay_fixer,
            order_crew,
            serve_jail_day,
            new_game,
            acknowledge_celebration
        ])
        .run(tauri::generate_context!())
        .expect("error while running Mafia Empire");
}
