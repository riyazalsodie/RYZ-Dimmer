//! RYZ Dimmer - Rust/Tauri backend.
//!
//! The dashboard is a frameless Tauri webview; the actual dimming is done by
//! native layered Win32 windows (see [`overlay`]) so it stays click-through,
//! zero-flicker and cheap even with several 4K displays attached.

pub mod autostart;
pub mod capture;
pub mod commands;
pub mod config;
pub mod monitors;
pub mod overlay;
pub mod single_instance;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, RunEvent, WebviewWindow, Window, WindowEvent,
};

use config::Config;
use monitors::MonitorInfo;
use overlay::OverlayShared;

pub struct AppState {
    pub config: Mutex<Config>,
    pub monitors: Mutex<Vec<MonitorInfo>>,
    pub overlay: Arc<OverlayShared>,
    pub dirty: AtomicBool,
}

#[derive(Clone, serde::Serialize)]
pub struct Snapshot {
    pub config: Config,
    pub monitors: Vec<MonitorInfo>,
    pub autostart: bool,
    pub version: String,
}

pub fn run() {
    // Exactly one dashboard/tray may run. A second launch pokes the primary.
    if !single_instance::acquire() {
        single_instance::notify_primary();
        std::process::exit(0);
    }

    let mut cfg = Config::load();
    cfg.normalize();

    let mut monitor_list = monitors::enumerate();
    seed_monitor_levels(&mut cfg, &monitor_list);

    let state = AppState {
        config: Mutex::new(cfg),
        monitors: Mutex::new(std::mem::take(&mut monitor_list)),
        overlay: Arc::new(OverlayShared::new()),
        dirty: AtomicBool::new(false),
    };

    let app = tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::refresh_monitors,
            commands::set_monitor_dim,
            commands::set_all_dims,
            commands::set_max_limit,
            commands::set_overlay_color,
            commands::set_flag,
            commands::set_always_on_top,
            commands::set_autostart,
            commands::minimize_window,
            commands::hide_window,
            commands::show_dashboard,
            commands::show_tray_menu,
            commands::hide_tray_menu,
            commands::set_all_dims_broadcast,
            commands::close_window,
            commands::quit_app,
            commands::open_url,
            commands::resize_dashboard,
            commands::capture_monitor,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let cfg = config_of(&handle);

            let overlay = handle.state::<AppState>().overlay.clone();
            overlay.set_raise_dashboard(cfg.always_on_top);

            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_always_on_top(cfg.always_on_top);
                restore_position(&window, &cfg);
                if let Ok(raw) = window.hwnd() {
                    overlay.set_dashboard(raw.0 as isize);
                }
            }

            build_tray(app)?;

            // Start the native overlay pump after the dashboard HWND is known.
            overlay::start(overlay.clone());
            apply_overlay(&handle);

            spawn_config_saver(handle.clone());
            spawn_monitor_watcher(handle.clone());

            if !cfg!(debug_assertions) {
                autostart::sync(cfg.auto_start);
            }

            single_instance::spawn_listener({
                let handle = handle.clone();
                move || show_dashboard(&handle)
            });

            if let Some(window) = app.get_webview_window("main") {
                if !cfg.start_minimized {
                    let _ = window.show();
                    let _ = window.set_focus();
                    schedule_foreground(&window);
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "tray-menu" {
                match event {
                    WindowEvent::Focused(false) => hide_tray_menu(window.app_handle()),
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        hide_tray_menu(window.app_handle());
                    }
                    _ => {}
                }
                return;
            }

            match event {
                WindowEvent::Moved(position) => {
                    let state = window.state::<AppState>().inner();
                    if let Ok(mut cfg) = state.config.lock() {
                        // Do not persist the (-32000, -32000) Windows reports
                        // while the window is minimized.
                        if position.x > -30_000 && position.y > -30_000 {
                            cfg.window_x = Some(position.x);
                            cfg.window_y = Some(position.y);
                        }
                    }
                    state.dirty.store(true, Ordering::Relaxed);
                }
                WindowEvent::CloseRequested { api, .. } => {
                    save_position(window);
                    if config_of(window.app_handle()).minimize_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        // The hidden tray-menu window would otherwise keep the
                        // process alive after the dashboard is closed.
                        window.app_handle().exit(0);
                    }
                }
                WindowEvent::Destroyed => {
                    save_now(window.app_handle());
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("failed to build RYZ Dimmer");

    app.run(|app, event| {
        if matches!(event, RunEvent::ExitRequested { .. } | RunEvent::Exit) {
            save_now(app);
        }
    });
}

// ---------------------------------------------------------------------------
// Snapshot / broadcast
// ---------------------------------------------------------------------------

pub fn snapshot(app: &AppHandle) -> Snapshot {
    let state = app.state::<AppState>().inner();
    let cfg = state
        .config
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default();
    let monitor_list = state
        .monitors
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default();

    Snapshot {
        autostart: if cfg!(debug_assertions) {
            cfg.auto_start
        } else {
            autostart::is_enabled()
        },
        config: cfg,
        monitors: monitor_list,
        version: env!("CARGO_PKG_VERSION").to_string(),
    }
}

pub fn broadcast(app: &AppHandle) {
    let _ = app.emit("state:update", snapshot(app));
}

fn config_of(app: &AppHandle) -> Config {
    let state = app.state::<AppState>().inner();
    state
        .config
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default()
}

fn mark_dirty(app: &AppHandle) {
    app.state::<AppState>()
        .inner()
        .dirty
        .store(true, Ordering::Relaxed);
}

pub fn save_now(app: &AppHandle) {
    let state = app.state::<AppState>().inner();
    if state.dirty.swap(false, Ordering::SeqCst) {
        if let Ok(cfg) = state.config.lock() {
            cfg.save();
        }
    }
}

fn seed_monitor_levels(cfg: &mut Config, monitors: &[MonitorInfo]) {
    for monitor in monitors {
        let level = cfg
            .monitor_dim_entry(&monitor.name, &monitor.aliases)
            .copied()
            .unwrap_or(cfg.master_dimmer);
        cfg.monitors.insert(monitor.name.clone(), level);
    }
}

// ---------------------------------------------------------------------------
// Overlay + state mutations
// ---------------------------------------------------------------------------

pub fn apply_overlay(app: &AppHandle) {
    let state = app.state::<AppState>().inner();
    let cfg = state
        .config
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default();
    let monitor_list = state
        .monitors
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default();

    let mut dims = HashMap::with_capacity(monitor_list.len());
    for monitor in &monitor_list {
        dims.insert(
            monitor.name.clone(),
            cfg.monitor_dim(&monitor.name, &monitor.aliases),
        );
    }

    state.overlay.set_desired(overlay::Desired {
        dims,
        rgb: config::parse_hex(&cfg.overlay_color),
        max_limit: cfg.max_dim_limit,
    });
}

pub fn set_monitor_dim(app: &AppHandle, monitor: &str, level: i32) {
    let state = app.state::<AppState>().inner();
    let monitor_list = state
        .monitors
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default();
    if let Ok(mut cfg) = state.config.lock() {
        cfg.set_monitor_dim(monitor, level);
        // Keep "Master Control" meaningful when displays are adjusted one at a
        // time: it shows the average of the live panels.
        if !monitor_list.is_empty() {
            let total: i32 = monitor_list
                .iter()
                .map(|m| cfg.monitor_dim(&m.name, &m.aliases))
                .sum();
            cfg.master_dimmer =
                (f64::from(total) / monitor_list.len() as f64).round() as i32;
        }
    }
    mark_dirty(app);
    apply_overlay(app);
}

pub fn set_all_dims(app: &AppHandle, level: i32, notify_ui: bool) {
    let state = app.state::<AppState>().inner();
    let monitor_list = state
        .monitors
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default();
    {
        if let Ok(mut cfg) = state.config.lock() {
            let level = level.clamp(0, cfg.max_dim_limit);
            cfg.master_dimmer = level;
            for monitor in &monitor_list {
                cfg.monitors.insert(monitor.name.clone(), level);
            }
        }
    }
    mark_dirty(app);
    apply_overlay(app);
    if notify_ui {
        broadcast(app);
    }
}

pub fn set_max_limit(app: &AppHandle, limit: i32) {
    {
        let state = app.state::<AppState>().inner();
        if let Ok(mut cfg) = state.config.lock() {
            cfg.max_dim_limit = limit.clamp(50, 95);
            let max = cfg.max_dim_limit;
            for value in cfg.monitors.values_mut() {
                *value = (*value).min(max);
            }
            cfg.master_dimmer = cfg.master_dimmer.min(max);
        }
    }
    mark_dirty(app);
    apply_overlay(app);
    broadcast(app);
}

pub fn set_overlay_color(app: &AppHandle, color: &str) -> bool {
    let changed = {
        let state = app.state::<AppState>().inner();
        match state.config.lock() {
            Ok(mut cfg) => cfg.set_color(color),
            Err(_) => false,
        }
    };
    if changed {
        mark_dirty(app);
        apply_overlay(app);
        broadcast(app);
    }
    changed
}

pub fn set_flag(app: &AppHandle, key: &str, value: bool) -> bool {
    if key == "always_on_top" {
        set_always_on_top(app, value);
        return true;
    }
    let changed = {
        let state = app.state::<AppState>().inner();
        match state.config.lock() {
            Ok(mut cfg) => cfg.set_flag(key, value),
            Err(_) => false,
        }
    };
    if changed {
        mark_dirty(app);
        broadcast(app);
    }
    changed
}

pub fn set_always_on_top(app: &AppHandle, enabled: bool) {
    {
        let state = app.state::<AppState>().inner();
        if let Ok(mut cfg) = state.config.lock() {
            cfg.always_on_top = enabled;
        }
    }
    mark_dirty(app);

    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_always_on_top(enabled);
    }

    app.state::<AppState>()
        .inner()
        .overlay
        .set_raise_dashboard(enabled);

    broadcast(app);
}

pub fn set_autostart(app: &AppHandle, enabled: bool) -> bool {
    let ok = autostart::set_enabled(enabled);
    if ok {
        let state = app.state::<AppState>().inner();
        if let Ok(mut cfg) = state.config.lock() {
            cfg.auto_start = enabled;
        }
        mark_dirty(app);
        broadcast(app);
    }
    ok
}

// ---------------------------------------------------------------------------
// Window helpers
// ---------------------------------------------------------------------------

pub fn show_dashboard(app: &AppHandle) {
    hide_tray_menu(app);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        ensure_on_screen(&window);

        if config_of(app).always_on_top {
            let _ = window.set_always_on_top(true);
        }
        let _ = window.set_focus();
        schedule_foreground(&window);
    }
}

pub fn hide_dashboard(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        save_position_web(&window);
        let _ = window.hide();
    }
    save_now(app);
}

pub fn quit_app(app: &AppHandle) {
    save_now(app);
    app.exit(0);
}

pub fn open_url(url: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let operation = wide("open");
    let file = wide(url);
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

fn restore_position(window: &WebviewWindow, cfg: &Config) {
    match (cfg.window_x, cfg.window_y) {
        (Some(x), Some(y)) => {
            let _ = window.set_position(PhysicalPosition::new(x, y));
        }
        _ => {
            let _ = window.center();
        }
    }
    ensure_on_screen(window);
    // Persist the clamped position so a stale/partially off-screen coordinate is
    // repaired once instead of on every launch.
    save_position_web(window);
}

fn save_position(window: &Window) {
    if let Ok(position) = window.outer_position() {
        store_position(window.app_handle(), position);
    }
}

fn save_position_web(window: &WebviewWindow) {
    if let Ok(position) = window.outer_position() {
        store_position(window.app_handle(), position);
    }
}

fn store_position(app: &AppHandle, position: PhysicalPosition<i32>) {
    if position.x <= -30_000 || position.y <= -30_000 {
        return;
    }
    let state = app.state::<AppState>().inner();
    if let Ok(mut cfg) = state.config.lock() {
        cfg.window_x = Some(position.x);
        cfg.window_y = Some(position.y);
    }
    state.dirty.store(true, Ordering::Relaxed);
}

/// Pull the dashboard fully into a monitor's work area (screen minus taskbar)
/// after a monitor is unplugged, rearranged or the saved position goes stale.
fn ensure_on_screen(window: &WebviewWindow) {
    let Ok(position) = window.outer_position() else {
        return;
    };
    let Ok(size) = window.outer_size() else {
        return;
    };
    let monitor_list = monitors::enumerate();
    if monitor_list.is_empty() {
        return;
    }

    let width = size.width as i32;
    let height = size.height as i32;
    let rect = (position.x, position.y, width, height);

    let mut target = monitor_list
        .iter()
        .find(|monitor| monitor.is_primary)
        .unwrap_or(&monitor_list[0]);
    let mut best_area = 0i64;
    for monitor in &monitor_list {
        let area = intersection_area(rect, monitor.work_rect());
        if area > best_area {
            best_area = area;
            target = monitor;
        }
    }

    // Entirely off-screen: re-center on the best available display.
    if best_area <= 0 {
        let x = target.work_x + ((target.work_width - width) / 2).max(0);
        let y = target.work_y + ((target.work_height - height) / 2).max(0);
        let _ = window.set_position(PhysicalPosition::new(x, y));
        return;
    }

    // Partially off-screen: clamp inside the work area so the header controls
    // and the footer stay reachable.
    let min_x = target.work_x;
    let max_x = (target.work_x + target.work_width - width).max(min_x);
    let min_y = target.work_y;
    let max_y = (target.work_y + target.work_height - height).max(min_y);
    let x = position.x.clamp(min_x, max_x);
    let y = position.y.clamp(min_y, max_y);

    if x != position.x || y != position.y {
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
}

fn intersection_area(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> i64 {
    let left = a.0.max(b.0);
    let top = a.1.max(b.1);
    let right = (a.0 + a.2).min(b.0 + b.2);
    let bottom = (a.1 + a.3).min(b.1 + b.3);
    if right <= left || bottom <= top {
        return 0;
    }
    i64::from(right - left) * i64::from(bottom - top)
}

/// Windows' foreground lock can swallow the first activation request during
/// login; retry briefly (same approach as the original Qt build).
fn schedule_foreground(window: &WebviewWindow) {
    let Ok(raw) = window.hwnd() else {
        return;
    };
    let hwnd = raw.0 as isize;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(120));
        force_foreground(hwnd);
        std::thread::sleep(Duration::from_millis(420));
        force_foreground(hwnd);
    });
}

fn force_foreground(hwnd: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsIconic,
        SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    unsafe {
        let target = hwnd as HWND;
        if target.is_null() {
            return;
        }
        ShowWindow(target, if IsIconic(target) != 0 { SW_RESTORE } else { SW_SHOW });

        let foreground = GetForegroundWindow();
        let mut foreground_thread = 0u32;
        if !foreground.is_null() {
            foreground_thread = GetWindowThreadProcessId(foreground, std::ptr::null_mut());
        }
        let current_thread = GetCurrentThreadId();
        let attached = foreground_thread != 0
            && foreground_thread != current_thread
            && AttachThreadInput(foreground_thread, current_thread, 1) != 0;

        BringWindowToTop(target);
        SetForegroundWindow(target);

        if attached {
            AttachThreadInput(foreground_thread, current_thread, 0);
        }
    }
}

// ---------------------------------------------------------------------------
// Background workers
// ---------------------------------------------------------------------------

/// Registry writes are coalesced: dim sliders can fire dozens of updates a
/// second and we only need the final value.
fn spawn_config_saver(app: AppHandle) {
    std::thread::Builder::new()
        .name("ryz-config-saver".into())
        .spawn(move || loop {
            std::thread::sleep(Duration::from_millis(600));
            let state = app.state::<AppState>().inner();
            if state.dirty.swap(false, Ordering::SeqCst) {
                if let Ok(cfg) = state.config.lock() {
                    cfg.save();
                }
            }
        })
        .ok();
}

/// Polls the display topology so hotplug, unplug and resolution changes show up
/// in the dashboard without depending on window messages.
fn spawn_monitor_watcher(app: AppHandle) {
    std::thread::Builder::new()
        .name("ryz-monitor-watcher".into())
        .spawn(move || {
            let mut last = {
                let state = app.state::<AppState>().inner();
                state
                    .monitors
                    .lock()
                    .map(|guard| monitors::signature(&guard))
                    .unwrap_or_default()
            };

            loop {
                std::thread::sleep(Duration::from_secs(3));
                let current = monitors::enumerate();
                let signature = monitors::signature(&current);
                if signature == last {
                    continue;
                }
                last = signature;
                refresh_monitors_inner(&app, current);
            }
        })
        .ok();
}

pub fn refresh_monitors(app: &AppHandle) {
    refresh_monitors_inner(app, monitors::enumerate());
}

fn refresh_monitors_inner(app: &AppHandle, current: Vec<MonitorInfo>) {
    let state = app.state::<AppState>().inner();
    {
        let mut cfg = match state.config.lock() {
            Ok(guard) => guard,
            Err(_) => return,
        };
        seed_monitor_levels(&mut cfg, &current);
    }
    if let Ok(mut slot) = state.monitors.lock() {
        *slot = current;
    }
    mark_dirty(app);
    apply_overlay(app);
    broadcast(app);
}

// ---------------------------------------------------------------------------
// System tray
// ---------------------------------------------------------------------------

fn build_tray(app: &mut tauri::App) -> tauri::Result<()> {
    let icon = app
        .default_window_icon()
        .cloned()
        .expect("bundled window icon");

    TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("RYZ Dimmer — Screen Dimmer Control")
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            let app = tray.app_handle();
            match event {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } => {
                    hide_tray_menu(app);
                    if let Some(window) = app.get_webview_window("main") {
                        let visible = window.is_visible().unwrap_or(false);
                        let minimized = window.is_minimized().unwrap_or(false);
                        if visible && !minimized {
                            let _ = window.hide();
                            save_now(app);
                        } else {
                            show_dashboard(app);
                        }
                    }
                }
                TrayIconEvent::Click {
                    button: MouseButton::Right,
                    button_state: MouseButtonState::Up,
                    ..
                } => show_tray_menu(app),
                _ => {}
            }
        })
        .build(app)?;

    Ok(())
}

/// Open the custom tray menu above the notification area, clamped to the
/// monitor's work area. Right-clicking the tray icon while it is open closes it.
pub fn show_tray_menu(app: &AppHandle) {
    let Some(window) = app.get_webview_window("tray-menu") else {
        return;
    };

    if window.is_visible().unwrap_or(false) {
        hide_tray_menu(app);
        return;
    }

    let (width, height) = window
        .outer_size()
        .map(|size| (size.width as i32, size.height as i32))
        .unwrap_or((260, 230));
    let (cursor_x, cursor_y) = cursor_position();
    let monitor_list = monitors::enumerate();
    let target = monitor_list
        .iter()
        .find(|monitor| {
            cursor_x >= monitor.x
                && cursor_x < monitor.x + monitor.width
                && cursor_y >= monitor.y
                && cursor_y < monitor.y + monitor.height
        })
        .or_else(|| monitor_list.iter().find(|monitor| monitor.is_primary))
        .or_else(|| monitor_list.first());

    // Open above-left of the cursor, like a system tray menu.
    let mut x = cursor_x - width + 12;
    let mut y = cursor_y - height - 10;

    if let Some(monitor) = target {
        if y < monitor.work_y {
            y = cursor_y + 10;
        }
        let max_x = (monitor.work_x + monitor.work_width - width).max(monitor.work_x);
        let max_y = (monitor.work_y + monitor.work_height - height).max(monitor.work_y);
        x = x.clamp(monitor.work_x, max_x);
        y = y.clamp(monitor.work_y, max_y);
    }

    // Keep the dim layer from re-raising itself above the menu.
    app.state::<AppState>().overlay.set_raise_paused(true);

    let _ = window.set_position(PhysicalPosition::new(x, y));
    let _ = window.show();
    let _ = window.set_focus();
    if let Ok(raw) = window.hwnd() {
        force_foreground(raw.0 as isize);
    }

    // Refresh the menu's slider and check state from the current config.
    broadcast(app);
}

pub fn hide_tray_menu(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("tray-menu") {
        let _ = window.hide();
    }
    app.state::<AppState>().overlay.set_raise_paused(false);
}

fn cursor_position() -> (i32, i32) {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let mut point = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut point);
    }
    (point.x, point.y)
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}
