mod bridge;
mod hunter;

use bridge::BcuBridge;
use hunter::HunterTargetInfo;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

#[tauri::command]
async fn bcu_list_apps(
    app: AppHandle,
    bridge: State<'_, BcuBridge>,
    include_system: bool,
) -> Result<Value, String> {
    bridge
        .call(&app, "list_apps", json!({ "includeSystem": include_system }))
        .await
}

#[tauri::command]
async fn bcu_uninstall_apps(
    app: AppHandle,
    bridge: State<'_, BcuBridge>,
    ids: Vec<String>,
    silent: bool,
    simulate: bool,
) -> Result<Value, String> {
    bridge
        .call(
            &app,
            "uninstall_apps",
            json!({ "ids": ids, "silent": silent, "simulate": simulate }),
        )
        .await
}

#[tauri::command]
async fn bcu_scan_junk(
    app: AppHandle,
    bridge: State<'_, BcuBridge>,
    ids: Vec<String>,
) -> Result<Value, String> {
    bridge.call(&app, "scan_junk", json!({ "ids": ids })).await
}

#[tauri::command]
async fn bcu_delete_junk(
    app: AppHandle,
    bridge: State<'_, BcuBridge>,
    ids: Vec<String>,
) -> Result<Value, String> {
    bridge.call(&app, "delete_junk", json!({ "ids": ids })).await
}

#[tauri::command]
async fn bcu_list_startup(
    app: AppHandle,
    bridge: State<'_, BcuBridge>,
) -> Result<Value, String> {
    bridge.call(&app, "list_startup", json!({})).await
}

#[tauri::command]
async fn bcu_toggle_startup(
    app: AppHandle,
    bridge: State<'_, BcuBridge>,
    id: String,
    disabled: bool,
) -> Result<Value, String> {
    bridge
        .call(&app, "toggle_startup", json!({ "id": id, "disabled": disabled }))
        .await
}

#[tauri::command]
async fn bcu_delete_startup(
    app: AppHandle,
    bridge: State<'_, BcuBridge>,
    id: String,
) -> Result<Value, String> {
    bridge.call(&app, "delete_startup", json!({ "id": id })).await
}

#[tauri::command]
async fn bcu_open_startup_location(
    app: AppHandle,
    bridge: State<'_, BcuBridge>,
    id: String,
) -> Result<Value, String> {
    bridge
        .call(&app, "open_startup_location", json!({ "id": id }))
        .await
}

#[tauri::command]
async fn bcu_open_install_location(
    app: AppHandle,
    bridge: State<'_, BcuBridge>,
    id: String,
) -> Result<Value, String> {
    bridge
        .call(&app, "open_install_location", json!({ "id": id }))
        .await
}

#[tauri::command]
async fn bcu_match_process(
    app: AppHandle,
    bridge: State<'_, BcuBridge>,
    exe_path: String,
    process_name: String,
) -> Result<Value, String> {
    bridge
        .call(
            &app,
            "match_process",
            json!({ "exePath": exe_path, "processName": process_name }),
        )
        .await
}

#[tauri::command]
fn hunter_enter(app: AppHandle) -> Result<(), String> {
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.hide();
    }

    if let Some(existing) = app.get_webview_window("hunter") {
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    WebviewWindowBuilder::new(&app, "hunter", WebviewUrl::App("index.html#hunter".into()))
        .title("D4LETE — Modo de Caça")
        .inner_size(340.0, 420.0)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .resizable(false)
        .skip_taskbar(true)
        .position(48.0, 48.0)
        .build()
        .map_err(|e| format!("Falha ao abrir Modo de Caça: {}", e))?;

    Ok(())
}

#[tauri::command]
fn hunter_exit(app: AppHandle) -> Result<(), String> {
    if let Some(hunter_win) = app.get_webview_window("hunter") {
        let _ = hunter_win.close();
    }
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.show();
        let _ = main_win.unminimize();
        let _ = main_win.set_focus();
    }
    Ok(())
}

#[tauri::command]
fn hunter_send_action_to_main(app: AppHandle, action: Value) -> Result<(), String> {
    if let Some(hunter_win) = app.get_webview_window("hunter") {
        let _ = hunter_win.close();
    }
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.show();
        let _ = main_win.unminimize();
        let _ = main_win.set_focus();
    }
    let _ = app.emit("hunter-action", action);
    Ok(())
}

#[tauri::command]
fn hunter_inspect_cursor() -> Result<Option<HunterTargetInfo>, String> {
    hunter::inspect_window_at_cursor()
}

#[tauri::command]
fn hunter_kill_process(pid: u32) -> Result<(), String> {
    hunter::kill_process(pid)
}

#[tauri::command]
fn hunter_open_in_explorer(path: String) -> Result<(), String> {
    hunter::open_in_explorer(&path)
}

#[tauri::command]
fn system_is_elevated() -> bool {
    hunter::is_elevated()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(BcuBridge::new())
        .invoke_handler(tauri::generate_handler![
            bcu_list_apps,
            bcu_uninstall_apps,
            bcu_scan_junk,
            bcu_delete_junk,
            bcu_list_startup,
            bcu_toggle_startup,
            bcu_delete_startup,
            bcu_open_startup_location,
            bcu_open_install_location,
            bcu_match_process,
            hunter_enter,
            hunter_exit,
            hunter_send_action_to_main,
            hunter_inspect_cursor,
            hunter_kill_process,
            hunter_open_in_explorer,
            system_is_elevated,
        ])
        .run(tauri::generate_context!())
        .expect("error while running D4LETE");
}
