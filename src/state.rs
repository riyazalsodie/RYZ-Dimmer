//! Shared application state, mutations, window registry, and background workers.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_channel::Sender;
use gpui::{Global, WindowHandle};

use crate::autostart;
use crate::config::{self, Config};
use crate::monitors::{self, MonitorInfo};
use crate::overlay::{self, OverlayShared};
use crate::tray::AppEvent;
use crate::ui::dashboard::DashboardView;
use crate::ui::tray_menu::TrayMenuView;
use crate::win32_window;

#[derive(Clone)]
pub struct Snapshot {
    pub config: Config,
    pub monitors: Vec<MonitorInfo>,
    pub autostart: bool,
    pub version: String,
}

pub struct AppController {
    pub config: Mutex<Config>,
    pub monitors: Mutex<Vec<MonitorInfo>>,
    pub overlay: Arc<OverlayShared>,
    pub dirty: AtomicBool,
    pub events: Sender<AppEvent>,
}

impl AppController {
    pub fn new(events: Sender<AppEvent>) -> Arc<Self> {
        let mut cfg = Config::load();
        cfg.normalize();

        let monitor_list = monitors::enumerate();
        seed_monitor_levels(&mut cfg, &monitor_list);

        let overlay = Arc::new(OverlayShared::new());
        overlay.set_raise_dashboard(cfg.always_on_top);

        Arc::new(Self {
            config: Mutex::new(cfg),
            monitors: Mutex::new(monitor_list),
            overlay,
            dirty: AtomicBool::new(false),
            events,
        })
    }

    pub fn config(&self) -> Config {
        self.config
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    pub fn monitors(&self) -> Vec<MonitorInfo> {
        self.monitors
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    pub fn snapshot(&self) -> Snapshot {
        let cfg = self.config();
        let monitor_list = self.monitors();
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

    pub fn mark_dirty(&self) {
        self.dirty.store(true, Ordering::Relaxed);
    }

    pub fn save_now(&self) {
        if self.dirty.swap(false, Ordering::SeqCst) {
            if let Ok(cfg) = self.config.lock() {
                cfg.save();
            }
        }
    }

    pub fn store_window_position(&self, x: i32, y: i32) {
        if x <= -30_000 || y <= -30_000 {
            return;
        }
        if let Ok(mut cfg) = self.config.lock() {
            cfg.window_x = Some(x);
            cfg.window_y = Some(y);
        }
        self.mark_dirty();
    }

    pub fn apply_overlay(&self) {
        let cfg = self.config();
        let monitor_list = self.monitors();

        let mut dims = HashMap::with_capacity(monitor_list.len());
        for monitor in &monitor_list {
            dims.insert(
                monitor.name.clone(),
                cfg.monitor_dim(&monitor.name, &monitor.aliases),
            );
        }

        self.overlay.set_desired(overlay::Desired {
            dims,
            rgb: config::parse_hex(&cfg.overlay_color),
            max_limit: cfg.max_dim_limit,
        });
    }

    pub fn set_monitor_dim(&self, monitor: &str, level: i32) {
        let monitor_list = self.monitors();
        if let Ok(mut cfg) = self.config.lock() {
            cfg.set_monitor_dim(monitor, level);
            if !monitor_list.is_empty() {
                let total: i32 = monitor_list
                    .iter()
                    .map(|m| cfg.monitor_dim(&m.name, &m.aliases))
                    .sum();
                cfg.master_dimmer =
                    (f64::from(total) / monitor_list.len() as f64).round() as i32;
            }
        }
        self.mark_dirty();
        self.apply_overlay();
        self.notify_ui();
    }

    pub fn set_all_dims(&self, level: i32) {
        let monitor_list = self.monitors();
        if let Ok(mut cfg) = self.config.lock() {
            let level = level.clamp(0, cfg.max_dim_limit);
            cfg.master_dimmer = level;
            for monitor in &monitor_list {
                cfg.monitors.insert(monitor.name.clone(), level);
            }
        }
        self.mark_dirty();
        self.apply_overlay();
        self.notify_ui();
    }

    pub fn set_max_limit(&self, limit: i32) {
        if let Ok(mut cfg) = self.config.lock() {
            cfg.max_dim_limit = limit.clamp(50, 95);
            let max = cfg.max_dim_limit;
            for value in cfg.monitors.values_mut() {
                *value = (*value).min(max);
            }
            cfg.master_dimmer = cfg.master_dimmer.min(max);
        }
        self.mark_dirty();
        self.apply_overlay();
        self.notify_ui();
    }

    pub fn set_overlay_color(&self, color: &str) -> bool {
        let changed = self
            .config
            .lock()
            .map(|mut cfg| cfg.set_color(color))
            .unwrap_or(false);
        if changed {
            self.mark_dirty();
            self.apply_overlay();
            self.notify_ui();
        }
        changed
    }

    pub fn set_flag(&self, key: &str, value: bool, dashboard_hwnd: Option<isize>) -> bool {
        if key == "always_on_top" {
            self.set_always_on_top(value, dashboard_hwnd);
            return true;
        }
        let changed = self
            .config
            .lock()
            .map(|mut cfg| cfg.set_flag(key, value))
            .unwrap_or(false);
        if changed {
            self.mark_dirty();
            self.notify_ui();
        }
        changed
    }

    pub fn set_always_on_top(&self, enabled: bool, dashboard_hwnd: Option<isize>) {
        if let Ok(mut cfg) = self.config.lock() {
            cfg.always_on_top = enabled;
        }
        self.mark_dirty();

        if let Some(hwnd) = dashboard_hwnd {
            win32_window::set_always_on_top(hwnd, enabled);
        }
        self.overlay.set_raise_dashboard(enabled);
        self.notify_ui();
    }

    pub fn set_autostart(&self, enabled: bool) -> bool {
        let ok = autostart::set_enabled(enabled);
        if ok {
            if let Ok(mut cfg) = self.config.lock() {
                cfg.auto_start = enabled;
            }
            self.mark_dirty();
            self.notify_ui();
        }
        ok
    }

    pub fn refresh_monitors(&self) {
        let current = monitors::enumerate();
        self.refresh_monitors_inner(current);
    }

    pub fn refresh_monitors_inner(&self, current: Vec<MonitorInfo>) {
        if let Ok(mut cfg) = self.config.lock() {
            seed_monitor_levels(&mut cfg, &current);
        }
        if let Ok(mut slot) = self.monitors.lock() {
            *slot = current;
        }
        self.mark_dirty();
        self.apply_overlay();
        self.notify_ui();
    }

    pub fn notify_ui(&self) {
        let _ = self.events.try_send(AppEvent::StateUpdated);
    }

    pub fn spawn_config_saver(self: &Arc<Self>) {
        let controller = Arc::clone(self);
        std::thread::Builder::new()
            .name("ryz-config-saver".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_millis(600));
                controller.save_now();
            })
            .ok();
    }

    pub fn spawn_monitor_watcher(self: &Arc<Self>) {
        let controller = Arc::clone(self);
        std::thread::Builder::new()
            .name("ryz-monitor-watcher".into())
            .spawn(move || {
                let mut last = controller
                    .monitors
                    .lock()
                    .map(|guard| monitors::signature(&guard))
                    .unwrap_or_default();

                loop {
                    std::thread::sleep(Duration::from_secs(3));
                    let current = monitors::enumerate();
                    let signature = monitors::signature(&current);
                    if signature == last {
                        continue;
                    }
                    last = signature;
                    controller.refresh_monitors_inner(current);
                    let _ = controller.events.try_send(AppEvent::MonitorsChanged);
                }
            })
            .ok();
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

pub struct SharedController(pub Arc<AppController>);

impl Global for SharedController {}

#[derive(Default)]
pub struct WindowRegistry {
    pub dashboard: Option<WindowHandle<DashboardView>>,
    pub dashboard_hwnd: Option<isize>,
    pub tray_menu: Option<WindowHandle<TrayMenuView>>,
}

impl Global for WindowRegistry {}
