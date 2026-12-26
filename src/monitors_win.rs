//! Monitor discovery with friendly hardware names.
//!
//! Geometry/index/refresh rate come from the Win32 display APIs. Friendly
//! model names are read straight from each panel's EDID blob in the registry,
//! which is what gives us "DELL U2720Q" instead of "Generic PnP Monitor".

#![allow(unsafe_op_in_unsafe_fn)]

use std::mem::size_of;

use serde::Serialize;
use winreg::enums::*;
use winreg::RegKey;
use windows_sys::Win32::Foundation::{BOOL, LPARAM, RECT, TRUE};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW,
    DISPLAY_DEVICEW, ENUM_CURRENT_SETTINGS, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{EDD_GET_DEVICE_INTERFACE_NAME, MONITORINFOF_PRIMARY};

#[derive(Debug, Clone, Serialize)]
pub struct MonitorInfo {
    pub index: usize,
    pub name: String,
    pub model_name: String,
    pub width: i32,
    pub height: i32,
    pub x: i32,
    pub y: i32,
    pub refresh_rate: u32,
    pub is_primary: bool,
    /// Work area (screen minus taskbar) used to clamp the dashboard on-screen.
    pub work_x: i32,
    pub work_y: i32,
    pub work_width: i32,
    pub work_height: i32,
    /// Every name this display has been known by, used to heal saved dim levels.
    pub aliases: Vec<String>,
}

impl MonitorInfo {
    pub fn rect(&self) -> (i32, i32, i32, i32) {
        (self.x, self.y, self.width, self.height)
    }

    pub fn work_rect(&self) -> (i32, i32, i32, i32) {
        (self.work_x, self.work_y, self.work_width, self.work_height)
    }
}

struct RawMonitor {
    name: String,
    rect: RECT,
    work: RECT,
    primary: bool,
}

pub fn enumerate() -> Vec<MonitorInfo> {
    let mut raw: Vec<RawMonitor> = Vec::new();

    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut::<core::ffi::c_void>() as HDC,
            std::ptr::null(),
            Some(monitor_callback),
            &mut raw as *mut _ as LPARAM,
        );
    }

    // Match Windows' own display numbering (`\\.\DISPLAY2` is "Display 2"),
    // then fall back to left-to-right ordering for virtual displays.
    raw.sort_by_key(|m| {
        (
            display_number(&m.name).unwrap_or(usize::MAX),
            m.rect.left,
            m.rect.top,
        )
    });

    raw.into_iter()
        .enumerate()
        .map(|(position, monitor)| {
            let index = display_number(&monitor.name).unwrap_or(position + 1);
            build_monitor(index, monitor)
        })
        .collect()
}

/// Cheap change detector for the monitor watcher.
pub fn signature(monitors: &[MonitorInfo]) -> String {
    let mut parts: Vec<String> = monitors
        .iter()
        .map(|m| format!("{}:{}x{}+{}+{}", m.name, m.width, m.height, m.x, m.y))
        .collect();
    parts.sort();
    parts.join("|")
}

unsafe extern "system" fn monitor_callback(
    monitor: HMONITOR,
    _hdc: HDC,
    _clip: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let list = &mut *(data as *mut Vec<RawMonitor>);

    let mut info: MONITORINFOEXW = std::mem::zeroed();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;

    if GetMonitorInfoW(monitor, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO) != 0 {
        list.push(RawMonitor {
            name: utf16_string(&info.szDevice),
            rect: info.monitorInfo.rcMonitor,
            work: info.monitorInfo.rcWork,
            primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        });
    }

    TRUE
}

fn build_monitor(index: usize, raw: RawMonitor) -> MonitorInfo {
    let width = raw.rect.right - raw.rect.left;
    let height = raw.rect.bottom - raw.rect.top;

    let refresh_rate = refresh_rate(&raw.name);
    let (device_string, device_id) = display_device(&raw.name);
    let model_name = friendly_name(&raw.name, &device_string, &device_id);

    let mut aliases: Vec<String> = Vec::new();
    for candidate in [
        raw.name.clone(),
        format!(r"\\.\DISPLAY{}", index),
        model_name.clone(),
        device_string,
    ] {
        push_alias(&mut aliases, &candidate);
    }

    MonitorInfo {
        index,
        name: raw.name,
        model_name,
        width,
        height,
        x: raw.rect.left,
        y: raw.rect.top,
        refresh_rate,
        is_primary: raw.primary,
        work_x: raw.work.left,
        work_y: raw.work.top,
        work_width: raw.work.right - raw.work.left,
        work_height: raw.work.bottom - raw.work.top,
        aliases,
    }
}

fn display_number(device_name: &str) -> Option<usize> {
    device_name
        .rsplit_once("DISPLAY")
        .and_then(|(_, number)| number.trim().parse().ok())
}

fn push_alias(aliases: &mut Vec<String>, value: &str) {
    let value = value.trim();
    if value.is_empty() {
        return;
    }
    if !aliases
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(value))
    {
        aliases.push(value.to_string());
    }
}

fn refresh_rate(device_name: &str) -> u32 {
    let wide = wide(device_name);
    let mut devmode: windows_sys::Win32::Graphics::Gdi::DEVMODEW = unsafe { std::mem::zeroed() };
    devmode.dmSize = size_of::<windows_sys::Win32::Graphics::Gdi::DEVMODEW>() as u16;

    let ok = unsafe { EnumDisplaySettingsW(wide.as_ptr(), ENUM_CURRENT_SETTINGS, &mut devmode) };
    if ok != 0 && devmode.dmDisplayFrequency > 1 {
        devmode.dmDisplayFrequency
    } else {
        60
    }
}

fn display_device(adapter_name: &str) -> (String, String) {
    let wide = wide(adapter_name);
    let mut device: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
    device.cb = size_of::<DISPLAY_DEVICEW>() as u32;

    // The interface-name flag exposes `\\?\DISPLAY#HARDWAREID#INSTANCE#{guid}`,
    // which maps 1:1 to the registry key that holds the panel's EDID blob.
    let mut ok = unsafe {
        EnumDisplayDevicesW(
            wide.as_ptr(),
            0,
            &mut device,
            EDD_GET_DEVICE_INTERFACE_NAME,
        )
    };
    if ok == 0 {
        device = unsafe { std::mem::zeroed() };
        device.cb = size_of::<DISPLAY_DEVICEW>() as u32;
        ok = unsafe { EnumDisplayDevicesW(wide.as_ptr(), 0, &mut device, 0) };
    }
    if ok == 0 {
        return (String::new(), String::new());
    }
    (
        utf16_string(&device.DeviceString),
        utf16_string(&device.DeviceID),
    )
}

fn friendly_name(_device_name: &str, device_string: &str, device_id: &str) -> String {
    if let Some(model) = edid_model(device_id) {
        if !is_generic(&model) {
            return model;
        }
    }
    if !is_generic(device_string) {
        return device_string.trim().to_string();
    }
    // Last resort: EDID-less virtual displays keep their GDI adapter name.
    "Generic PnP Monitor".to_string()
}

fn is_generic(value: &str) -> bool {
    let lower = value.trim().to_ascii_lowercase();
    lower.is_empty()
        || lower.contains("generic")
        || lower.contains("standard monitor")
        || lower.contains("microsoft")
        || lower.contains("unknown")
        || lower.contains("plug and play")
}

/// Read the monitor descriptor (0xFC) out of the EDID blob exposed by the PnP
/// driver. This is the same friendly name Windows shows in Settings.
fn edid_model(device_id: &str) -> Option<String> {
    for path in edid_registry_paths(device_id) {
        let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(path) else {
            continue;
        };
        let Ok(raw) = key.get_raw_value("EDID") else {
            continue;
        };
        if let Some(name) = parse_edid_name(&raw.bytes) {
            return Some(name);
        }
    }
    None
}

fn edid_registry_paths(device_id: &str) -> Vec<String> {
    let mut paths = Vec::new();

    // Device interface path: \\?\DISPLAY#MSI30B9#5&2aeded4&0&UID176384#{guid}
    if let Some(rest) = device_id.strip_prefix("\\\\?\\") {
        let parts: Vec<&str> = rest.split('#').collect();
        if parts.len() >= 3 {
            paths.push(format!(
                r"SYSTEM\CurrentControlSet\Enum\{}\{}\{}\Device Parameters",
                parts[0], parts[1], parts[2]
            ));
        }
    }

    // Devnode path: MONITOR\MSI30B9\{4d36e96e-...}\0001
    let parts: Vec<&str> = device_id.trim().split('\\').collect();
    if parts.len() >= 2 && parts[0].eq_ignore_ascii_case("MONITOR") {
        let hardware_id = parts[1];
        if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(format!(
            r"SYSTEM\CurrentControlSet\Enum\DISPLAY\{}",
            hardware_id
        )) {
            for instance in key.enum_keys().flatten() {
                paths.push(format!(
                    r"SYSTEM\CurrentControlSet\Enum\DISPLAY\{}\{}\Device Parameters",
                    hardware_id, instance
                ));
            }
        }
    }

    paths
}

fn parse_edid_name(edid: &[u8]) -> Option<String> {
    if edid.len() < 128 {
        return None;
    }
    // Four 18-byte descriptor blocks start at offset 54.
    for offset in [54usize, 72, 90, 108] {
        let block = edid.get(offset..offset + 18)?;
        if block[0] != 0 || block[1] != 0 || block[3] != 0xFC {
            continue;
        }
        let name: String = block[5..]
            .iter()
            .take_while(|&&byte| byte != 0x0A && byte != 0)
            .map(|&byte| byte as char)
            .collect();
        let name = name.trim().to_string();
        if !name.is_empty() {
            return Some(name);
        }
    }
    None
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn utf16_string(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
        .trim()
        .trim_matches('\u{0}')
        .to_string()
}
