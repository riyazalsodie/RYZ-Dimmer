// Hide the console window on release builds. Debug builds keep it so
// `println!` diagnostics and panic messages stay visible.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub mod assets;
pub mod autostart;
pub mod capture;
pub mod config;
pub mod monitors;
pub mod overlay;
pub mod single_instance;
pub mod state;
pub mod tray;
pub mod ui;
pub mod win32_window;

use std::sync::Arc;

use gpui::{
    App, AppContext, Bounds, QuitMode, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowKind, WindowOptions, point, px, size,
};

use assets::EmbeddedAssets;
use state::{AppController, SharedController, WindowRegistry};
use tray::AppEvent;
use ui::dashboard::DashboardView;
use ui::theme::{TRAY_MENU_HEIGHT, TRAY_MENU_WIDTH};
use ui::tray_menu::TrayMenuView;

fn main() {
    // Exactly one dashboard/tray may run. A second launch pokes the primary.
    if !single_instance::acquire() {
        single_instance::notify_primary();
        std::process::exit(0);
    }

    let (tx, rx) = async_channel::unbounded::<AppEvent>();
    let controller = AppController::new(tx.clone());

    // Start the native click-through overlay thread and apply initial dim levels.
    overlay::start(Arc::clone(&controller.overlay));
    controller.apply_overlay();

    // Background workers (600ms coalesced registry saves, 3s display hotplug watcher).
    controller.spawn_config_saver();
    controller.spawn_monitor_watcher();

    if !cfg!(debug_assertions) {
        autostart::sync(controller.config().auto_start);
    }

    // Native system tray icon message pump.
    tray::start(tx.clone());
    let tray_tx = tx.clone();

    // Single-instance listener raising the dashboard on a second launch.
    let show_tx = tx;
    single_instance::spawn_listener(move || {
        let _ = show_tx.try_send(AppEvent::SingleInstanceShow);
    });

    gpui_platform::application()
        .with_assets(EmbeddedAssets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            assets::load_fonts(cx);
            tray::start_on_main_thread(tray_tx);

            cx.set_global(SharedController(Arc::clone(&controller)));
            cx.set_global(WindowRegistry::default());

            let quit_controller = Arc::clone(&controller);
            cx.on_app_quit(move |_cx| {
                quit_controller.save_now();
                async {}
            })
            .detach();

            if !controller.config().start_minimized {
                open_dashboard(cx);
            }

            cx.spawn(async move |cx| {
                while let Ok(event) = rx.recv().await {
                    let _ = cx.update(|cx| match event {
                        AppEvent::TrayLeftClick => toggle_dashboard(cx),
                        AppEvent::TrayRightClick => toggle_tray_menu(cx),
                        AppEvent::SingleInstanceShow => open_dashboard(cx),
                        AppEvent::MonitorsChanged | AppEvent::StateUpdated => {
                            sync_open_views(cx);
                        }
                    });
                }
            })
            .detach();
        });
}

fn open_dashboard(cx: &mut App) {
    close_tray_menu(cx);

    let existing = cx.global::<WindowRegistry>().dashboard;
    if let Some(handle) = existing {
        let hwnd = cx.global::<WindowRegistry>().dashboard_hwnd;
        let always_on_top = cx.global::<SharedController>().0.config().always_on_top;
        let updated = handle.update(cx, |view, window, cx| {
            view.sync_from_controller(window, cx);
            if let Some(hwnd) = hwnd {
                win32_window::ensure_on_screen(hwnd);
                win32_window::set_always_on_top(hwnd, always_on_top);
                win32_window::force_foreground(hwnd);
                win32_window::schedule_foreground(hwnd);
            }
            window.activate_window();
        });
        if updated.is_ok() {
            return;
        }
        cx.global_mut::<WindowRegistry>().dashboard = None;
        cx.global_mut::<WindowRegistry>().dashboard_hwnd = None;
    }

    let controller = Arc::clone(&cx.global::<SharedController>().0);
    let cfg = controller.config();
    let (width, height) = ui::theme::window_size_for(cfg.compact_mode, controller.monitors().len());
    let bounds = Bounds::centered(None, size(px(width), px(height)), cx);

    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("RYZ Dimmer".into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        focus: true,
        show: true,
        kind: WindowKind::Normal,
        is_movable: true,
        is_resizable: false,
        is_minimizable: true,
        window_background: WindowBackgroundAppearance::Transparent,
        window_min_size: None,
        ..Default::default()
    };

    let build_controller = Arc::clone(&controller);
    let task = cx.open_window(options, move |window, cx| {
        if let Some(hwnd) = win32_window::hwnd_from_window(window) {
            win32_window::remove_window_frame(hwnd);
            win32_window::restore_and_clamp_position(hwnd, cfg.window_x, cfg.window_y);
            win32_window::set_always_on_top(hwnd, cfg.always_on_top);
            build_controller.overlay.set_dashboard(hwnd);
            win32_window::schedule_foreground(hwnd);
        }
        cx.new(|cx| DashboardView::new(build_controller, window, cx))
    });
    cx.spawn(async move |cx| {
        if let Ok(handle) = task.await {
            let _ = cx.update(|cx| {
                let hwnd = handle
                    .update(cx, |_, window, _| win32_window::hwnd_from_window(window))
                    .ok()
                    .flatten();
                let reg = cx.global_mut::<WindowRegistry>();
                reg.dashboard = Some(handle);
                reg.dashboard_hwnd = hwnd;
            });
        }
    })
    .detach();
}

fn hide_dashboard(cx: &mut App) {
    let controller = Arc::clone(&cx.global::<SharedController>().0);
    let (handle, hwnd) = {
        let reg = cx.global_mut::<WindowRegistry>();
        (reg.dashboard.take(), reg.dashboard_hwnd.take())
    };
    if let Some(hwnd) = hwnd {
        if let Some((x, y)) = win32_window::outer_position(hwnd) {
            controller.store_window_position(x, y);
        }
    }
    controller.save_now();
    controller.overlay.set_dashboard(0);
    if let Some(handle) = handle {
        let _ = handle.update(cx, |_, window, _| {
            window.remove_window();
        });
    }
}

fn toggle_dashboard(cx: &mut App) {
    let reg = cx.global::<WindowRegistry>();
    let is_open_and_visible = reg.dashboard.is_some()
        && reg
            .dashboard_hwnd
            .map(|h| !win32_window::is_window_minimized(h))
            .unwrap_or(false);

    if is_open_and_visible {
        hide_dashboard(cx);
    } else {
        open_dashboard(cx);
    }
}

fn toggle_tray_menu(cx: &mut App) {
    if cx.global::<WindowRegistry>().tray_menu.is_some() {
        close_tray_menu(cx);
        return;
    }

    let controller = Arc::clone(&cx.global::<SharedController>().0);
    let (cursor_x, cursor_y) = win32_window::cursor_position();
    let monitor_list = monitors::enumerate();
    let target = monitor_list
        .iter()
        .find(|m| {
            cursor_x >= m.x
                && cursor_x < m.x + m.width
                && cursor_y >= m.y
                && cursor_y < m.y + m.height
        })
        .or_else(|| monitor_list.iter().find(|m| m.is_primary))
        .or_else(|| monitor_list.first());

    let w = TRAY_MENU_WIDTH as i32;
    let h = TRAY_MENU_HEIGHT as i32;
    let mut x = cursor_x - w + 12;
    let mut y = cursor_y - h - 10;
    if let Some(monitor) = target {
        if y < monitor.work_y {
            y = cursor_y + 10;
        }
        let max_x = (monitor.work_x + monitor.work_width - w).max(monitor.work_x);
        let max_y = (monitor.work_y + monitor.work_height - h).max(monitor.work_y);
        x = x.clamp(monitor.work_x, max_x);
        y = y.clamp(monitor.work_y, max_y);
    }

    controller.overlay.set_raise_paused(true);

    let bounds = Bounds {
        origin: point(px(x as f32), px(y as f32)),
        size: size(px(TRAY_MENU_WIDTH), px(TRAY_MENU_HEIGHT)),
    };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("RYZ Dimmer Menu".into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        focus: true,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };

    let menu_controller = Arc::clone(&controller);
    let task = cx.open_window(options, move |window, cx| {
        if let Some(hwnd) = win32_window::hwnd_from_window(window) {
            win32_window::remove_window_frame(hwnd);
            win32_window::set_outer_position(hwnd, x, y);
            win32_window::force_foreground(hwnd);
        }
        cx.new(|cx| {
            TrayMenuView::new(menu_controller, window, cx, open_dashboard, hide_dashboard)
        })
    });
    cx.spawn(async move |cx| {
        if let Ok(handle) = task.await {
            let _ = cx.update(|cx| {
                cx.global_mut::<WindowRegistry>().tray_menu = Some(handle);
            });
        } else {
            controller.overlay.set_raise_paused(false);
        }
    })
    .detach();
}

fn close_tray_menu(cx: &mut App) {
    let controller = Arc::clone(&cx.global::<SharedController>().0);
    let handle = cx.global_mut::<WindowRegistry>().tray_menu.take();
    if let Some(handle) = handle {
        let _ = handle.update(cx, |_, window, _| {
            window.remove_window();
        });
    }
    controller.overlay.set_raise_paused(false);
}

fn sync_open_views(cx: &mut App) {
    let dashboard = cx.global::<WindowRegistry>().dashboard;
    if let Some(handle) = dashboard {
        let _ = handle.update(cx, |view, window, cx| {
            view.sync_from_controller(window, cx);
        });
    }
    let tray_menu = cx.global::<WindowRegistry>().tray_menu;
    if let Some(handle) = tray_menu {
        let _ = handle.update(cx, |view, _window, cx| {
            view.sync_from_controller(cx);
        });
    }
}
