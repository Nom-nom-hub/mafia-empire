#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use me_app::{
    AppInfo, BusinessesScreen, CollectIncomeRequest, CollectResult, CreateWorldRequest,
    DashboardState, JobRunView, JobsScreen, SqliteProbe, StartJobRequest,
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
            collect_income
        ])
        .run(tauri::generate_context!())
        .expect("error while running Mafia Empire");
}
