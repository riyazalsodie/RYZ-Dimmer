//! Tauri command surface. Every mutation is funnelled through the helpers in
//! `lib.rs` so tray actions, keyboard shortcuts and the webview stay in sync.

use tauri::Manager;

#[tauri::command]
pub fn get_snapshot(app: tauri::AppHandle) -> crate::Snapshot {
    crate::snapshot(&app)
}

#[tauri::command]
pub fn refresh_monitors(app: tauri::AppHandle) -> crate::Snapshot {
    crate::refresh_monitors(&app);
    crate::snapshot(&app)
}

#[tauri::command]
pub fn set_monitor_dim(app: tauri::AppHandle, monitor: String, level: i32) {
    crate::set_monitor_dim(&app, &monitor, level);
}

#[tauri::command]
pub fn set_all_dims(app: tauri::AppHandle, level: i32) {
    crate::set_all_dims(&app, level, false);
}

#[tauri::command]
pub fn set_max_limit(app: tauri::AppHandle, limit: i32) {
    crate::set_max_limit(&app, limit);
}

#[tauri::command]
pub fn set_overlay_color(app: tauri::AppHandle, color: String) -> bool {
    crate::set_overlay_color(&app, &color)
}

#[tauri::command]
pub fn set_flag(app: tauri::AppHandle, key: String, value: bool) -> bool {
    crate::set_flag(&app, &key, value)
}

#[tauri::command]
pub fn set_always_on_top(app: tauri::AppHandle, enabled: bool) {
    crate::set_always_on_top(&app, enabled);
}

#[tauri::command]
pub fn set_autostart(app: tauri::AppHandle, enabled: bool) -> bool {
    crate::set_autostart(&app, enabled)
}

#[tauri::command]
pub fn minimize_window(app: tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.minimize();
    }
}

#[tauri::command]
pub fn hide_window(app: tauri::AppHandle) {
    crate::hide_dashboard(&app);
}

#[tauri::command]
pub fn show_dashboard(app: tauri::AppHandle) {
    crate::show_dashboard(&app);
}

#[tauri::command]
pub fn show_tray_menu(app: tauri::AppHandle) {
    crate::show_tray_menu(&app);
}

#[tauri::command]
pub fn hide_tray_menu(app: tauri::AppHandle) {
    crate::hide_tray_menu(&app);
}

/// Same as `set_all_dims`, but notifies every window. Used by the tray menu so
/// its slider and the dashboard stay in sync.
#[tauri::command]
pub fn set_all_dims_broadcast(app: tauri::AppHandle, level: i32) {
    crate::set_all_dims(&app, level, true);
}

#[tauri::command]
pub fn close_window(app: tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.close();
    }
}

#[tauri::command]
pub fn quit_app(app: tauri::AppHandle) {
    crate::quit_app(&app);
}

#[tauri::command]
pub fn open_url(url: String) {
    crate::open_url(&url);
}

/// Grow/shrink the frameless dashboard to exactly fit the monitor cards, the
/// same way the Qt build resized itself between 542 and 1100 logical pixels.
#[tauri::command]
pub fn resize_dashboard(app: tauri::AppHandle, width: f64, height: f64) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_size(tauri::LogicalSize::new(
            width.clamp(542.0, 1100.0),
            height.clamp(465.0, 900.0),
        ));
    }
}

/// Live thumbnail of one monitor, returned as a PNG data URL.
#[tauri::command]
pub async fn capture_monitor(app: tauri::AppHandle, monitor: String) -> Option<String> {
    let info = {
        let state = app.state::<crate::AppState>();
        let monitors = state.monitors.lock().ok()?.clone();
        monitors.into_iter().find(|item| item.name == monitor)
    }?;

    tauri::async_runtime::spawn_blocking(move || crate::capture::capture_monitor(&info))
        .await
        .ok()
        .flatten()
}
