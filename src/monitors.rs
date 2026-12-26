//! Cross-platform monitor discovery.
//!
//! - Windows: untouched `monitors_win.rs` (`EnumDisplayMonitors` + EDID names).
//! - macOS: CoreGraphics `CGDisplay::active_displays()`.
//! - Linux: Wayland (`wl_output` + `zxdg_output_manager_v1`), falling back to X11 RandR.

#[cfg(windows)]
#[path = "monitors_win.rs"]
mod imp;

#[cfg(windows)]
pub use imp::*;

#[cfg(not(windows))]
use serde::Serialize;

#[cfg(not(windows))]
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
    pub work_x: i32,
    pub work_y: i32,
    pub work_width: i32,
    pub work_height: i32,
    pub aliases: Vec<String>,
}

#[cfg(not(windows))]
impl MonitorInfo {
    pub fn rect(&self) -> (i32, i32, i32, i32) {
        (self.x, self.y, self.width, self.height)
    }

    pub fn work_rect(&self) -> (i32, i32, i32, i32) {
        (self.work_x, self.work_y, self.work_width, self.work_height)
    }
}

#[cfg(not(windows))]
pub fn signature(monitors: &[MonitorInfo]) -> String {
    let mut parts: Vec<String> = monitors
        .iter()
        .map(|m| format!("{}:{}x{}+{}+{}", m.name, m.width, m.height, m.x, m.y))
        .collect();
    parts.sort();
    parts.join("|")
}

#[cfg(target_os = "macos")]
pub fn enumerate() -> Vec<MonitorInfo> {
    use core_graphics::display::CGDisplay;

    let Ok(ids) = CGDisplay::active_displays() else {
        return Vec::new();
    };
    let mut monitors = Vec::with_capacity(ids.len());
    for (idx, id) in ids.into_iter().enumerate() {
        let display = CGDisplay::new(id);
        let bounds = display.bounds();
        let refresh = display
            .display_mode()
            .map(|m| m.refresh_rate().round() as u32)
            .unwrap_or(60);
        let is_primary = display.is_main();
        let is_builtin = display.is_builtin();
        let model_name = if is_builtin {
            "Built-in Display".to_string()
        } else {
            format!("External Display {}", idx + 1)
        };
        let x = bounds.origin.x.round() as i32;
        let y = bounds.origin.y.round() as i32;
        let width = bounds.size.width.round() as i32;
        let height = bounds.size.height.round() as i32;

        monitors.push(MonitorInfo {
            index: idx + 1,
            name: format!("cg:{id}"),
            model_name,
            width,
            height,
            x,
            y,
            refresh_rate: refresh,
            is_primary,
            work_x: x,
            work_y: y,
            work_width: width,
            work_height: height,
            aliases: Vec::new(),
        });
    }
    monitors.sort_by_key(|m| (!m.is_primary, m.x, m.y));
    for (i, m) in monitors.iter_mut().enumerate() {
        m.index = i + 1;
    }
    monitors
}

#[cfg(target_os = "linux")]
pub fn enumerate() -> Vec<MonitorInfo> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        let wl = wayland_monitors::enumerate();
        if !wl.is_empty() {
            return wl;
        }
    }
    if std::env::var_os("DISPLAY").is_some() {
        return x11_monitors::enumerate();
    }
    Vec::new()
}

#[cfg(target_os = "linux")]
mod wayland_monitors {
    use std::collections::HashMap;

    use wayland_client::protocol::{wl_output, wl_registry};
    use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
    use wayland_protocols::xdg::xdg_output::zv1::client::{zxdg_output_manager_v1, zxdg_output_v1};

    use super::MonitorInfo;

    #[derive(Default)]
    struct OutputData {
        output: Option<wl_output::WlOutput>,
        name: String,
        description: String,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        logical_x: Option<i32>,
        logical_y: Option<i32>,
        logical_w: Option<i32>,
        logical_h: Option<i32>,
        refresh_mhz: i32,
    }

    #[derive(Default)]
    struct State {
        xdg_mgr: Option<zxdg_output_manager_v1::ZxdgOutputManagerV1>,
        outputs: Vec<OutputData>,
        by_output: HashMap<u32, usize>,
        by_xdg: HashMap<u32, usize>,
    }

    impl Dispatch<wl_registry::WlRegistry, ()> for State {
        fn event(
            state: &mut Self,
            registry: &wl_registry::WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            if let wl_registry::Event::Global {
                name,
                interface,
                version,
            } = event
            {
                match interface.as_str() {
                    "wl_output" => {
                        let out = registry.bind::<wl_output::WlOutput, _, _>(
                            name,
                            version.min(4),
                            qh,
                            (),
                        );
                        let idx = state.outputs.len();
                        let obj_id = out.id().protocol_id();
                        state.by_output.insert(obj_id, idx);
                        state.outputs.push(OutputData {
                            output: Some(out),
                            ..Default::default()
                        });
                    }
                    "zxdg_output_manager_v1" => {
                        let mgr = registry.bind::<zxdg_output_manager_v1::ZxdgOutputManagerV1, _, _>(
                            name,
                            version.min(3),
                            qh,
                            (),
                        );
                        state.xdg_mgr = Some(mgr);
                    }
                    _ => {}
                }
            }
        }
    }

    impl Dispatch<wl_output::WlOutput, ()> for State {
        fn event(
            state: &mut Self,
            output: &wl_output::WlOutput,
            event: wl_output::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            let Some(&idx) = state.by_output.get(&output.id().protocol_id()) else {
                return;
            };
            let entry = &mut state.outputs[idx];
            match event {
                wl_output::Event::Geometry { x, y, model, .. } => {
                    entry.x = x;
                    entry.y = y;
                    if entry.description.is_empty() && !model.trim().is_empty() {
                        entry.description = model;
                    }
                }
                wl_output::Event::Mode {
                    flags,
                    width,
                    height,
                    refresh,
                } => {
                    if let WEnum::Value(f) = flags {
                        if f.contains(wl_output::Mode::Current) {
                            entry.width = width;
                            entry.height = height;
                            entry.refresh_mhz = refresh;
                        }
                    }
                }
                wl_output::Event::Name { name } => {
                    if entry.name.is_empty() {
                        entry.name = name;
                    }
                }
                wl_output::Event::Description { description } => {
                    if !description.trim().is_empty() {
                        entry.description = description;
                    }
                }
                _ => {}
            }
        }
    }

    impl Dispatch<zxdg_output_manager_v1::ZxdgOutputManagerV1, ()> for State {
        fn event(
            _: &mut Self,
            _: &zxdg_output_manager_v1::ZxdgOutputManagerV1,
            _: zxdg_output_manager_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<zxdg_output_v1::ZxdgOutputV1, ()> for State {
        fn event(
            state: &mut Self,
            xdg: &zxdg_output_v1::ZxdgOutputV1,
            event: zxdg_output_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            let Some(&idx) = state.by_xdg.get(&xdg.id().protocol_id()) else {
                return;
            };
            let entry = &mut state.outputs[idx];
            match event {
                zxdg_output_v1::Event::LogicalPosition { x, y } => {
                    entry.logical_x = Some(x);
                    entry.logical_y = Some(y);
                }
                zxdg_output_v1::Event::LogicalSize { width, height } => {
                    entry.logical_w = Some(width);
                    entry.logical_h = Some(height);
                }
                zxdg_output_v1::Event::Name { name } => {
                    entry.name = name;
                }
                zxdg_output_v1::Event::Description { description } => {
                    if !description.trim().is_empty() {
                        entry.description = description;
                    }
                }
                _ => {}
            }
        }
    }

    use wayland_client::Proxy;

    pub fn enumerate() -> Vec<MonitorInfo> {
        let Ok(conn) = Connection::connect_to_env() else {
            return Vec::new();
        };
        let display = conn.display();
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        let mut state = State::default();
        let _registry = display.get_registry(&qh, ());

        if queue.roundtrip(&mut state).is_err() {
            return Vec::new();
        }
        if let Some(mgr) = state.xdg_mgr.clone() {
            for idx in 0..state.outputs.len() {
                if let Some(out) = state.outputs[idx].output.as_ref() {
                    let xdg = mgr.get_xdg_output(out, &qh, ());
                    state.by_xdg.insert(xdg.id().protocol_id(), idx);
                }
            }
            let _ = queue.roundtrip(&mut state);
        } else {
            let _ = queue.roundtrip(&mut state);
        }

        let mut monitors: Vec<MonitorInfo> = state
            .outputs
            .into_iter()
            .enumerate()
            .filter_map(|(idx, o)| {
                let width = o.logical_w.unwrap_or(o.width);
                let height = o.logical_h.unwrap_or(o.height);
                if width <= 0 || height <= 0 {
                    return None;
                }
                let x = o.logical_x.unwrap_or(o.x);
                let y = o.logical_y.unwrap_or(o.y);
                let name = if o.name.is_empty() {
                    format!("WL-{}", idx + 1)
                } else {
                    o.name
                };
                let model_name = if o.description.is_empty() {
                    name.clone()
                } else {
                    o.description
                };
                let refresh_rate = if o.refresh_mhz > 0 {
                    (f64::from(o.refresh_mhz) / 1000.0).round() as u32
                } else {
                    60
                };
                Some(MonitorInfo {
                    index: idx + 1,
                    name,
                    model_name,
                    width,
                    height,
                    x,
                    y,
                    refresh_rate,
                    is_primary: x == 0 && y == 0,
                    work_x: x,
                    work_y: y,
                    work_width: width,
                    work_height: height,
                    aliases: Vec::new(),
                })
            })
            .collect();

        if !monitors.is_empty() && !monitors.iter().any(|m| m.is_primary) {
            monitors[0].is_primary = true;
        }
        monitors.sort_by_key(|m| (!m.is_primary, m.x, m.y));
        for (i, m) in monitors.iter_mut().enumerate() {
            m.index = i + 1;
        }
        monitors
    }
}

#[cfg(target_os = "linux")]
mod x11_monitors {
    use x11rb::connection::Connection;
    use x11rb::protocol::randr::ConnectionExt as RandrExt;

    use super::MonitorInfo;

    pub fn enumerate() -> Vec<MonitorInfo> {
        let Ok((conn, screen_num)) = x11rb::connect(None) else {
            return Vec::new();
        };
        let root = conn.setup().roots[screen_num].root;
        let Ok(res_cookie) = conn.randr_get_screen_resources_current(root) else {
            return Vec::new();
        };
        let Ok(res) = res_cookie.reply() else {
            return Vec::new();
        };
        let primary_output = conn
            .randr_get_output_primary(root)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| r.output)
            .unwrap_or(0);

        let mut monitors = Vec::new();
        for &output in &res.outputs {
            let Ok(info_cookie) = conn.randr_get_output_info(output, res.config_timestamp) else {
                continue;
            };
            let Ok(info) = info_cookie.reply() else {
                continue;
            };
            if info.crtc == 0 || info.connection != x11rb::protocol::randr::Connection::CONNECTED {
                continue;
            }
            let Ok(crtc_cookie) = conn.randr_get_crtc_info(info.crtc, res.config_timestamp) else {
                continue;
            };
            let Ok(crtc) = crtc_cookie.reply() else {
                continue;
            };
            if crtc.width == 0 || crtc.height == 0 {
                continue;
            }

            let refresh_rate = res
                .modes
                .iter()
                .find(|m| m.id == crtc.mode)
                .map(|m| {
                    let total = f64::from(m.htotal) * f64::from(m.vtotal);
                    if total > 0.0 {
                        (f64::from(m.dot_clock) / total).round() as u32
                    } else {
                        60
                    }
                })
                .unwrap_or(60);

            let name = String::from_utf8_lossy(&info.name).trim().to_string();
            let display_name = if name.is_empty() {
                format!("X11-{}", monitors.len() + 1)
            } else {
                name
            };
            let x = i32::from(crtc.x);
            let y = i32::from(crtc.y);
            let width = i32::from(crtc.width);
            let height = i32::from(crtc.height);

            monitors.push(MonitorInfo {
                index: monitors.len() + 1,
                name: display_name.clone(),
                model_name: display_name,
                width,
                height,
                x,
                y,
                refresh_rate,
                is_primary: output == primary_output,
                work_x: x,
                work_y: y,
                work_width: width,
                work_height: height,
                aliases: Vec::new(),
            });
        }

        if !monitors.is_empty() && !monitors.iter().any(|m| m.is_primary) {
            monitors[0].is_primary = true;
        }
        monitors.sort_by_key(|m| (!m.is_primary, m.x, m.y));
        for (i, m) in monitors.iter_mut().enumerate() {
            m.index = i + 1;
        }
        monitors
    }
}
