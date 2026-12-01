mod headless;
mod pty;

use codeforge_core::{
    add_account, delete_conversation, discover_agy, fetch_agy_models, kill_external_session,
    list_account_ids, list_accounts, list_conversations, list_external_sessions, load_conversation,
    logout_account, refresh_all_weekly, refresh_weekly_one, remove_account, rename_account,
    set_account_plan, start_external_account, start_external_grid, AccountInfo, AccountPlan,
    AgyDiscovery, AgyModelInfo, AppSettings, ChatTurn, CodeForgePaths, ConversationDetail,
    ConversationSummary, ExternalSessionInfo,
};
use headless::HeadlessManager;
use pty::{GuiPtyManager, GuiSessionInfo};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, State};

struct AppState {
    paths: CodeForgePaths,
    pty: GuiPtyManager,
    headless: HeadlessManager,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PathsInfo {
    real_home: String,
    accounts_root: String,
    weekly_cache_dir: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DashboardState {
    accounts: Vec<AccountInfo>,
    agy: AgyDiscovery,
    settings: AppSettings,
    paths: PathsInfo,
    gui_sessions: Vec<GuiSessionInfo>,
    external_sessions: Vec<ExternalSessionInfo>,
    conversations: Vec<ConversationSummary>,
}

fn build_dashboard_state(state: &AppState) -> DashboardState {
    let settings = AppSettings::load(&state.paths);
    let agy = discover_agy(Some(&settings.agy_path), &state.paths);
    DashboardState {
        accounts: list_accounts(&state.paths, true),
        agy,
        settings,
        paths: PathsInfo {
            real_home: state.paths.real_home.to_string_lossy().to_string(),
            accounts_root: state.paths.accounts_root.to_string_lossy().to_string(),
            weekly_cache_dir: state.paths.weekly_cache_dir.to_string_lossy().to_string(),
        },
        gui_sessions: state.pty.list(),
        external_sessions: list_external_sessions(),
        conversations: list_conversations(&state.paths, None),
    }
}

#[tauri::command]
fn get_state(state: State<'_, AppState>) -> Result<DashboardState, String> {
    Ok(build_dashboard_state(&state))
}

#[tauri::command]
fn create_account(state: State<'_, AppState>, name: String) -> Result<AccountInfo, String> {
    add_account(&state.paths, &name).map_err(|e| e.to_string())
}

#[tauri::command]
fn rename_account_cmd(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> Result<(), String> {
    rename_account(&state.paths, &id, &name).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_account_plan_cmd(
    state: State<'_, AppState>,
    id: String,
    plan: String,
) -> Result<(), String> {
    let parsed = AccountPlan::from_str_lossy(&plan);
    set_account_plan(&state.paths, &id, parsed).map_err(|e| e.to_string())
}

#[tauri::command]
fn logout_account_cmd(state: State<'_, AppState>, id: String) -> Result<(), String> {
    logout_account(&state.paths, &id).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_account_cmd(state: State<'_, AppState>, id: String) -> Result<(), String> {
    remove_account(&state.paths, &id).map_err(|e| e.to_string())
}

#[tauri::command]
async fn refresh_weekly_cmd(
    state: State<'_, AppState>,
    account_id: Option<String>,
    force: bool,
) -> Result<DashboardState, String> {
    let paths = state.paths.clone();
    let settings = AppSettings::load(&paths);
    tokio::task::spawn_blocking(move || {
        if let Some(id) = account_id {
            refresh_weekly_one(&paths, &id, Some(&settings.agy_path), force);
        } else {
            refresh_all_weekly(&paths, Some(&settings.agy_path), force);
        }
    })
    .await
    .map_err(|e| e.to_string())?;

    Ok(build_dashboard_state(&state))
}

#[tauri::command]
fn save_settings_cmd(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<DashboardState, String> {
    settings.save(&state.paths).map_err(|e| e.to_string())?;
    Ok(build_dashboard_state(&state))
}

#[tauri::command]
async fn fetch_models_cmd(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<Vec<AgyModelInfo>, String> {
    let paths = state.paths.clone();
    let settings = AppSettings::load(&paths);
    tokio::task::spawn_blocking(move || fetch_agy_models(&paths, Some(&settings.agy_path), &account_id))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_conversations_cmd(
    state: State<'_, AppState>,
    account_id: Option<String>,
) -> Vec<ConversationSummary> {
    list_conversations(&state.paths, account_id.as_deref())
}

#[tauri::command]
fn load_conversation_cmd(
    state: State<'_, AppState>,
    account_id: String,
    conversation_id: String,
) -> Result<ConversationDetail, String> {
    load_conversation(&state.paths, &account_id, &conversation_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_conversation_cmd(
    state: State<'_, AppState>,
    account_id: String,
    conversation_id: String,
) -> Result<(), String> {
    delete_conversation(&state.paths, &account_id, &conversation_id).map_err(|e| e.to_string())
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
fn start_headless_turn_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    pane_id: String,
    account_id: String,
    cwd: String,
    prompt: String,
    model: String,
    effort: String,
    mode: String,
    conversation_id: Option<String>,
    existing_turns: Option<Vec<ChatTurn>>,
) -> Result<String, String> {
    let settings = AppSettings::load(&state.paths);
    state
        .headless
        .start_turn(
            app,
            state.paths.clone(),
            settings,
            pane_id,
            account_id,
            cwd,
            prompt,
            model,
            effort,
            mode,
            conversation_id,
            existing_turns.unwrap_or_default(),
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn abort_headless_turn_cmd(state: State<'_, AppState>, turn_id: String) -> bool {
    state.headless.abort(&turn_id)
}

#[tauri::command]
fn start_pty_session(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
    cwd: Option<String>,
    cols: Option<u16>,
    rows: Option<u16>,
    extra_args: Option<Vec<String>>,
) -> Result<GuiSessionInfo, String> {
    let settings = AppSettings::load(&state.paths);
    state
        .pty
        .spawn(
            app,
            &state.paths,
            &settings,
            &account_id,
            cwd.as_deref(),
            cols.unwrap_or(100),
            rows.unwrap_or(30),
            &extra_args.unwrap_or_default(),
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn start_pty_grid(
    app: AppHandle,
    state: State<'_, AppState>,
    account_ids: Option<Vec<String>>,
    cwd: Option<String>,
    cols: Option<u16>,
    rows: Option<u16>,
) -> Result<Vec<GuiSessionInfo>, String> {
    let settings = AppSettings::load(&state.paths);
    let ids = account_ids
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| list_account_ids(&state.paths));
    if ids.is_empty() {
        return Err("Noch keine Accounts hinterlegt.".to_string());
    }
    let mut created = Vec::with_capacity(ids.len());
    for id in ids {
        let info = state
            .pty
            .spawn(
                app.clone(),
                &state.paths,
                &settings,
                &id,
                cwd.as_deref(),
                cols.unwrap_or(90),
                rows.unwrap_or(26),
                &[],
            )
            .map_err(|e| e.to_string())?;
        created.push(info);
    }
    Ok(created)
}

#[tauri::command]
fn pty_write(state: State<'_, AppState>, session_id: String, data: String) -> Result<(), String> {
    state
        .pty
        .write(&session_id, &data)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn pty_resize(
    state: State<'_, AppState>,
    session_id: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    state
        .pty
        .resize(&session_id, cols, rows)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn pty_kill(state: State<'_, AppState>, session_id: String) -> bool {
    state.pty.kill(&session_id)
}

#[tauri::command]
fn start_external_account_cmd(
    state: State<'_, AppState>,
    account_id: String,
    cwd: Option<String>,
) -> Result<String, String> {
    let settings = AppSettings::load(&state.paths);
    let dir = cwd
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| settings.resolved_cwd(&state.paths));
    start_external_account(&state.paths, &settings, &account_id, &dir, &[], false)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn start_external_grid_cmd(
    state: State<'_, AppState>,
    cwd: Option<String>,
) -> Result<String, String> {
    let settings = AppSettings::load(&state.paths);
    let dir = cwd
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| settings.resolved_cwd(&state.paths));
    start_external_grid(&state.paths, &settings, &dir, false).map_err(|e| e.to_string())
}

#[tauri::command]
fn kill_external_session_cmd(name: String) -> Result<bool, String> {
    kill_external_session(&name).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let paths = CodeForgePaths::detect();
    let _ = paths.ensure_dirs();
    let app_state = AppState {
        paths,
        pty: GuiPtyManager::new(),
        headless: HeadlessManager::new(),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            get_state,
            create_account,
            rename_account_cmd,
            set_account_plan_cmd,
            logout_account_cmd,
            delete_account_cmd,
            refresh_weekly_cmd,
            save_settings_cmd,
            fetch_models_cmd,
            list_conversations_cmd,
            load_conversation_cmd,
            delete_conversation_cmd,
            start_headless_turn_cmd,
            abort_headless_turn_cmd,
            start_pty_session,
            start_pty_grid,
            pty_write,
            pty_resize,
            pty_kill,
            start_external_account_cmd,
            start_external_grid_cmd,
            kill_external_session_cmd,
        ])
        .run(tauri::generate_context!())
        .expect("Fehler beim Starten der CodeForge-GUI");
}
