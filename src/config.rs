//! Persistent configuration.
//!
//! Stored in `HKCU\Software\RYZDimmer` on Windows (preserving settings from
//! earlier PyQt/Tauri builds), `~/Library/Application Support/RYZDimmer/config.json`
//! on macOS, and `${XDG_CONFIG_HOME:-$HOME/.config}/ryz-dimmer/config.json` on Linux.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
#[cfg(windows)]
use winreg::RegKey;
#[cfg(windows)]
use winreg::enums::*;

#[cfg(windows)]
pub const REG_SUBKEY: &str = r"Software\RYZDimmer";

/// A monitor's dim level, keyed by platform display name.
pub type MonitorDims = HashMap<String, i32>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub monitors: MonitorDims,
    pub master_dimmer: i32,
    pub auto_start: bool,
    pub minimize_to_tray: bool,
    pub start_minimized: bool,
    pub always_on_top: bool,
    pub compact_mode: bool,
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
    pub max_dim_limit: i32,
    pub overlay_color: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            monitors: MonitorDims::new(),
            master_dimmer: 0,
            auto_start: false,
            minimize_to_tray: true,
            start_minimized: false,
            always_on_top: true,
            compact_mode: false,
            window_x: None,
            window_y: None,
            max_dim_limit: 95,
            overlay_color: "#000000".to_string(),
        }
    }
}

impl Config {
    #[cfg(windows)]
    pub fn load() -> Self {
        let mut cfg = Config::default();

        // One-time migration from the legacy config.json used by early builds.
        if let Some(path) = legacy_json_path() {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Ok(parsed) = serde_json::from_str::<Config>(&text) {
                    cfg = parsed;
                    cfg.normalize();
                    cfg.save();
                    let _ = std::fs::remove_file(&path);
                    return cfg;
                }
            }
        }

        if let Ok(key) =
            RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(REG_SUBKEY, KEY_READ)
        {
            if let Ok(raw) = key.get_value::<String, _>("monitors") {
                if let Ok(map) = serde_json::from_str::<MonitorDims>(&raw) {
                    cfg.monitors = map;
                }
            }
            if let Ok(v) = key.get_value::<u32, _>("master_dimmer") {
                cfg.master_dimmer = v as i32;
            }
            if let Ok(v) = key.get_value::<u32, _>("max_dim_limit") {
                cfg.max_dim_limit = v as i32;
            }
            for (name, target) in [
                ("auto_start", &mut cfg.auto_start),
                ("minimize_to_tray", &mut cfg.minimize_to_tray),
                ("start_minimized", &mut cfg.start_minimized),
                ("always_on_top", &mut cfg.always_on_top),
                ("compact_mode", &mut cfg.compact_mode),
            ] {
                if let Ok(v) = key.get_value::<u32, _>(name) {
                    *target = v != 0;
                }
            }
            if let Ok(v) = key.get_value::<String, _>("overlay_color") {
                cfg.overlay_color = v;
            }

            // Window coordinates are stored as strings so negative positions on
            // left/top monitors survive; older builds stored DWORDs.
            for (name, target) in [
                ("window_x", &mut cfg.window_x),
                ("window_y", &mut cfg.window_y),
            ] {
                if let Ok(s) = key.get_value::<String, _>(name) {
                    *target = s.trim().parse::<i32>().ok();
                } else if let Ok(v) = key.get_value::<u32, _>(name) {
                    *target = Some(v as i32);
                }
            }
        }

        cfg.normalize();
        cfg
    }

    #[cfg(not(windows))]
    pub fn load() -> Self {
        let mut cfg = unix_config_path()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str::<Config>(&text).ok())
            .unwrap_or_default();
        cfg.normalize();
        cfg
    }

    /// Clamp every value into a state the overlay engine can trust.
    pub fn normalize(&mut self) {
        self.max_dim_limit = self.max_dim_limit.clamp(50, 95);
        self.master_dimmer = self.master_dimmer.clamp(0, self.max_dim_limit);
        if !is_hex_color(&self.overlay_color) {
            self.overlay_color = "#000000".to_string();
        }
        for value in self.monitors.values_mut() {
            *value = (*value).clamp(0, self.max_dim_limit);
        }
    }

    #[cfg(windows)]
    pub fn save(&self) -> bool {
        let attempt = (|| -> std::io::Result<()> {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let (key, _) = hkcu.create_subkey(REG_SUBKEY)?;

            let monitors_json = serde_json::to_string(&self.monitors).unwrap_or_else(|_| "{}".into());
            key.set_value("monitors", &monitors_json)?;
            key.set_value("master_dimmer", &(self.master_dimmer.max(0) as u32))?;
            key.set_value("max_dim_limit", &(self.max_dim_limit.max(0) as u32))?;
            key.set_value("auto_start", &u32::from(self.auto_start))?;
            key.set_value("minimize_to_tray", &u32::from(self.minimize_to_tray))?;
            key.set_value("start_minimized", &u32::from(self.start_minimized))?;
            key.set_value("always_on_top", &u32::from(self.always_on_top))?;
            key.set_value("compact_mode", &u32::from(self.compact_mode))?;
            key.set_value("overlay_color", &self.overlay_color)?;

            for (name, value) in [("window_x", self.window_x), ("window_y", self.window_y)] {
                match value {
                    Some(v) => key.set_value(name, &v.to_string())?,
                    None => {
                        if let Err(err) = key.delete_value(name) {
                            if err.kind() != std::io::ErrorKind::NotFound {
                                return Err(err);
                            }
                        }
                    }
                }
            }
            Ok(())
        })();

        attempt.is_ok()
    }

    #[cfg(not(windows))]
    pub fn save(&self) -> bool {
        let Some(path) = unix_config_path() else {
            return false;
        };
        if let Some(parent) = path.parent() {
            if std::fs::create_dir_all(parent).is_err() {
                return false;
            }
        }
        serde_json::to_string_pretty(self)
            .ok()
            .and_then(|json| std::fs::write(path, json).ok())
            .is_some()
    }

    /// Exact match first, then any known alias. This heals saved dim levels when
    /// Windows reports the same panel under a different EDID name after a reboot.
    pub fn monitor_dim(&self, name: &str, aliases: &[String]) -> i32 {
        self.monitor_dim_entry(name, aliases).copied().unwrap_or(0)
    }

    pub fn monitor_dim_entry(&self, name: &str, aliases: &[String]) -> Option<&i32> {
        if let Some(v) = self.monitors.get(name) {
            return Some(v);
        }
        aliases.iter().find_map(|alias| self.monitors.get(alias))
    }

    pub fn set_monitor_dim(&mut self, name: &str, level: i32) {
        let level = level.clamp(0, self.max_dim_limit);
        self.monitors.insert(name.to_string(), level);
    }

    pub fn set_flag(&mut self, key: &str, value: bool) -> bool {
        match key {
            "auto_start" => self.auto_start = value,
            "minimize_to_tray" => self.minimize_to_tray = value,
            "start_minimized" => self.start_minimized = value,
            "always_on_top" => self.always_on_top = value,
            "compact_mode" => self.compact_mode = value,
            _ => return false,
        }
        true
    }

    pub fn set_color(&mut self, color: &str) -> bool {
        if is_hex_color(color) {
            self.overlay_color = color.to_ascii_uppercase();
            true
        } else {
            false
        }
    }
}

pub fn is_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7
        && bytes[0] == b'#'
        && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

/// Convert `#RRGGBB` (or `#RGB`) into an sRGB triple.
pub fn parse_hex(value: &str) -> (u8, u8, u8) {
    let v = value.trim().trim_start_matches('#');
    match v.len() {
        6 => (
            u8::from_str_radix(&v[0..2], 16).unwrap_or(0),
            u8::from_str_radix(&v[2..4], 16).unwrap_or(0),
            u8::from_str_radix(&v[4..6], 16).unwrap_or(0),
        ),
        3 => {
            let r = u8::from_str_radix(&v[0..1], 16).unwrap_or(0);
            let g = u8::from_str_radix(&v[1..2], 16).unwrap_or(0);
            let b = u8::from_str_radix(&v[2..3], 16).unwrap_or(0);
            (r * 17, g * 17, b * 17)
        }
        _ => (0, 0, 0),
    }
}

#[cfg(windows)]
fn legacy_json_path() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("config.json"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("config.json"));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

#[cfg(target_os = "macos")]
fn unix_config_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Application Support/RYZDimmer/config.json"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn unix_config_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("ryz-dimmer/config.json"))
}
