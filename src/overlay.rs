//! Cross-platform click-through dimming overlays.
//!
//! - Windows: untouched `overlay_win.rs` (`WS_EX_LAYERED | WS_EX_TRANSPARENT`).
//! - macOS: borderless `NSWindow` overlays on the AppKit main queue with
//!   `ignoresMouseEvents = true`, `NSScreenSaverWindowLevel`, and
//!   `NSWindowSharingNone` so captures stay undimmed.
//! - Linux: Wayland `zwlr_layer_shell_v1` overlay surfaces (Sway, Hyprland,
//!   River, Niri, labwc, Wayfire, KDE), with X11 32-bit ARGB `override_redirect`
//!   + empty XShape input mask fallback.

#[cfg(windows)]
#[path = "overlay_win.rs"]
mod imp;

#[cfg(windows)]
pub use imp::*;

#[cfg(not(windows))]
use std::collections::HashMap;
#[cfg(not(windows))]
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
#[cfg(not(windows))]
use std::sync::{Arc, Mutex};

#[cfg(not(windows))]
#[derive(Clone)]
pub struct Desired {
    pub dims: HashMap<String, i32>,
    pub rgb: (u8, u8, u8),
    pub max_limit: i32,
}

#[cfg(not(windows))]
impl Default for Desired {
    fn default() -> Self {
        Self {
            dims: HashMap::new(),
            rgb: (0, 0, 0),
            max_limit: 95,
        }
    }
}

#[cfg(not(windows))]
pub struct OverlayShared {
    desired: Mutex<Desired>,
    dashboard: AtomicIsize,
    raise_dashboard: AtomicBool,
    raise_paused: AtomicBool,
    dirty: AtomicBool,
}

#[cfg(not(windows))]
impl OverlayShared {
    pub fn new() -> Self {
        Self {
            desired: Mutex::new(Desired::default()),
            dashboard: AtomicIsize::new(0),
            raise_dashboard: AtomicBool::new(true),
            raise_paused: AtomicBool::new(false),
            dirty: AtomicBool::new(true),
        }
    }

    pub fn set_desired(&self, desired: Desired) {
        if let Ok(mut slot) = self.desired.lock() {
            *slot = desired;
        }
        self.notify();
    }

    pub fn set_dashboard(&self, hwnd: isize) {
        self.dashboard.store(hwnd, Ordering::SeqCst);
    }

    pub fn set_raise_dashboard(&self, enabled: bool) {
        self.raise_dashboard.store(enabled, Ordering::SeqCst);
        self.notify();
    }

    pub fn set_raise_paused(&self, paused: bool) {
        self.raise_paused.store(paused, Ordering::SeqCst);
        self.notify();
    }

    pub fn notify(&self) {
        self.dirty.store(true, Ordering::SeqCst);
    }

    #[allow(dead_code)]
    pub(crate) fn snapshot(&self) -> (Desired, isize, bool, bool) {
        let desired = self
            .desired
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        (
            desired,
            self.dashboard.load(Ordering::SeqCst),
            self.raise_dashboard.load(Ordering::SeqCst),
            self.raise_paused.load(Ordering::SeqCst),
        )
    }

    #[allow(dead_code)]
    pub(crate) fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::SeqCst)
    }
}

#[cfg(not(windows))]
#[allow(dead_code)]
pub(crate) fn alpha_for(dim: i32, limit: i32) -> u8 {
    let dim = dim.clamp(0, limit);
    if dim <= 0 {
        return 0;
    }
    let percent = (dim as f32 / 100.0).clamp(0.0, 0.95);
    (percent * 255.0).round().clamp(0.0, 242.0) as u8
}

#[cfg(target_os = "macos")]
pub fn start(shared: Arc<OverlayShared>) {
    use std::cell::RefCell;
    use std::collections::HashSet;
    use std::time::Duration;

    use core_graphics::display::CGDisplay;
    use dispatch2::DispatchQueue;
    use objc2::MainThreadOnly;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSBackingStoreType, NSColor, NSScreen, NSWindow, NSWindowCollectionBehavior,
        NSWindowSharingType, NSWindowStyleMask,
    };
    use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};

    thread_local! {
        static WINDOWS: RefCell<HashMap<String, Retained<NSWindow>>> = RefCell::new(HashMap::new());
    }

    std::thread::Builder::new()
        .name("ryz-overlay-macos".into())
        .spawn(move || loop {
            let need_sync = shared.take_dirty();
            let s = Arc::clone(&shared);
            DispatchQueue::main().exec_async(move || {
                let Some(mtm) = MainThreadMarker::new() else {
                    return;
                };
                let (desired, dash_view, raise_dash, raise_paused) = s.snapshot();
                let main_h = NSScreen::screens(mtm)
                    .firstObject()
                    .map(|scr| scr.frame().size.height)
                    .unwrap_or(0.0);
                let ids = CGDisplay::active_displays().unwrap_or_default();
                let mut live = HashSet::new();

                WINDOWS.with(|map_cell| {
                    let mut map = map_cell.borrow_mut();
                    for id in ids {
                        let key = format!("cg:{id}");
                        live.insert(key.clone());
                        let dim = desired.dims.get(&key).copied().unwrap_or(0);
                        let alpha_u8 = alpha_for(dim, desired.max_limit);
                        if alpha_u8 == 0 {
                            if let Some(win) = map.get(&key) {
                                win.orderOut(None);
                            }
                            continue;
                        }

                        let display = CGDisplay::new(id);
                        let bounds = display.bounds();
                        let cocoa_y = main_h - (bounds.origin.y + bounds.size.height);
                        let frame = NSRect::new(
                            NSPoint::new(bounds.origin.x, cocoa_y),
                            NSSize::new(bounds.size.width, bounds.size.height),
                        );

                        let win = map.entry(key).or_insert_with(|| {
                            let w = unsafe {
                                NSWindow::initWithContentRect_styleMask_backing_defer(
                                    NSWindow::alloc(mtm),
                                    frame,
                                    NSWindowStyleMask::Borderless,
                                    NSBackingStoreType::Buffered,
                                    false,
                                )
                            };
                            w.setOpaque(false);
                            w.setHasShadow(false);
                            w.setIgnoresMouseEvents(true);
                            w.setLevel(1000); // NSScreenSaverWindowLevel
                            w.setSharingType(NSWindowSharingType::None);
                            w.setCollectionBehavior(
                                NSWindowCollectionBehavior::CanJoinAllSpaces
                                    | NSWindowCollectionBehavior::Stationary
                                    | NSWindowCollectionBehavior::FullScreenAuxiliary
                                    | NSWindowCollectionBehavior::IgnoresCycle,
                            );
                            unsafe {
                                w.setReleasedWhenClosed(false);
                            }
                            w
                        });

                        win.setFrame_display(frame, false);
                        let color = NSColor::colorWithSRGBRed_green_blue_alpha(
                            f64::from(desired.rgb.0) / 255.0,
                            f64::from(desired.rgb.1) / 255.0,
                            f64::from(desired.rgb.2) / 255.0,
                            f64::from(alpha_u8) / 255.0,
                        );
                        win.setBackgroundColor(Some(&color));
                        win.orderFrontRegardless();
                    }

                    map.retain(|k, w| {
                        let keep = live.contains(k);
                        if !keep {
                            w.close();
                        }
                        keep
                    });
                });

                if !raise_paused && raise_dash && dash_view != 0 {
                    unsafe {
                        let view = dash_view as *mut objc2_app_kit::NSView;
                        if let Some(dash_win) = (*view).window() {
                            dash_win.setLevel(1001);
                            dash_win.orderFront(None);
                        }
                    }
                }
            });

            if need_sync {
                std::thread::sleep(Duration::from_millis(16));
            } else {
                std::thread::sleep(Duration::from_millis(250));
            }
        })
        .ok();
}

#[cfg(target_os = "linux")]
pub fn start(shared: Arc<OverlayShared>) {
    std::thread::Builder::new()
        .name("ryz-overlay-linux".into())
        .spawn(move || {
            if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                if wayland_overlay::run(Arc::clone(&shared)) {
                    return;
                }
            }
            if std::env::var_os("DISPLAY").is_some() {
                x11_overlay::run(shared);
            } else {
                eprintln!(
                    "RYZ Dimmer: no supported overlay backend found (requires Wayland wlr-layer-shell or X11)."
                );
            }
        })
        .ok();
}

#[cfg(target_os = "linux")]
mod wayland_overlay {
    use std::collections::{HashMap, HashSet};
    use std::ffi::CString;
    use std::os::fd::{AsFd, OwnedFd};
    use std::sync::Arc;
    use std::time::Duration;

    use wayland_client::protocol::{
        wl_buffer, wl_compositor, wl_output, wl_region, wl_registry, wl_shm, wl_shm_pool,
        wl_surface,
    };
    use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
    use wayland_protocols::xdg::xdg_output::zv1::client::{zxdg_output_manager_v1, zxdg_output_v1};
    use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

    use super::{OverlayShared, alpha_for};

    struct OutputInfo {
        output: wl_output::WlOutput,
        name: String,
    }

    struct LayerEntry {
        surface: wl_surface::WlSurface,
        layer: zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        width: u32,
        height: u32,
        configured: bool,
        last_color: Option<u32>,
        buffer: Option<wl_buffer::WlBuffer>,
        pool: Option<wl_shm_pool::WlShmPool>,
        _fd: Option<OwnedFd>,
        buf_size: usize,
    }

    #[derive(Default)]
    struct State {
        compositor: Option<wl_compositor::WlCompositor>,
        shm: Option<wl_shm::WlShm>,
        layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
        xdg_mgr: Option<zxdg_output_manager_v1::ZxdgOutputManagerV1>,
        outputs: Vec<OutputInfo>,
        output_by_id: HashMap<u32, usize>,
        xdg_by_id: HashMap<u32, usize>,
        layers: HashMap<String, LayerEntry>,
        layer_by_id: HashMap<u32, String>,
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
                    "wl_compositor" => {
                        state.compositor = Some(registry.bind(name, version.min(4), qh, ()));
                    }
                    "wl_shm" => {
                        state.shm = Some(registry.bind(name, version.min(1), qh, ()));
                    }
                    "zwlr_layer_shell_v1" => {
                        state.layer_shell = Some(registry.bind(name, version.min(4), qh, ()));
                    }
                    "zxdg_output_manager_v1" => {
                        state.xdg_mgr = Some(registry.bind(name, version.min(3), qh, ()));
                    }
                    "wl_output" => {
                        let out: wl_output::WlOutput =
                            registry.bind(name, version.min(4), qh, ());
                        let idx = state.outputs.len();
                        state.output_by_id.insert(out.id().protocol_id(), idx);
                        if let Some(mgr) = state.xdg_mgr.as_ref() {
                            let xdg = mgr.get_xdg_output(&out, qh, ());
                            state.xdg_by_id.insert(xdg.id().protocol_id(), idx);
                        }
                        state.outputs.push(OutputInfo {
                            output: out,
                            name: String::new(),
                        });
                    }
                    _ => {}
                }
            }
        }
    }

    impl Dispatch<wl_compositor::WlCompositor, ()> for State {
        fn event(
            _: &mut Self,
            _: &wl_compositor::WlCompositor,
            _: wl_compositor::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<wl_surface::WlSurface, ()> for State {
        fn event(
            _: &mut Self,
            _: &wl_surface::WlSurface,
            _: wl_surface::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<wl_region::WlRegion, ()> for State {
        fn event(
            _: &mut Self,
            _: &wl_region::WlRegion,
            _: wl_region::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<wl_shm::WlShm, ()> for State {
        fn event(
            _: &mut Self,
            _: &wl_shm::WlShm,
            _: wl_shm::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<wl_shm_pool::WlShmPool, ()> for State {
        fn event(
            _: &mut Self,
            _: &wl_shm_pool::WlShmPool,
            _: wl_shm_pool::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<wl_buffer::WlBuffer, ()> for State {
        fn event(
            _: &mut Self,
            _: &wl_buffer::WlBuffer,
            _: wl_buffer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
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
            if let wl_output::Event::Name { name } = event {
                if let Some(&idx) = state.output_by_id.get(&output.id().protocol_id()) {
                    if state.outputs[idx].name.is_empty() {
                        state.outputs[idx].name = name;
                    }
                }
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
            if let zxdg_output_v1::Event::Name { name } = event {
                if let Some(&idx) = state.xdg_by_id.get(&xdg.id().protocol_id()) {
                    state.outputs[idx].name = name;
                }
            }
        }
    }

    impl Dispatch<zwlr_layer_shell_v1::ZwlrLayerShellV1, ()> for State {
        fn event(
            _: &mut Self,
            _: &zwlr_layer_shell_v1::ZwlrLayerShellV1,
            _: zwlr_layer_shell_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, ()> for State {
        fn event(
            state: &mut Self,
            layer: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
            event: zwlr_layer_surface_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } = event
            {
                layer.ack_configure(serial);
                if let Some(key) = state.layer_by_id.get(&layer.id().protocol_id()) {
                    if let Some(entry) = state.layers.get_mut(key) {
                        if width > 0 && height > 0 {
                            entry.width = width;
                            entry.height = height;
                        }
                        entry.configured = true;
                        entry.last_color = None;
                    }
                }
            }
        }
    }

    fn premultiplied_argb(rgb: (u8, u8, u8), alpha: u8) -> u32 {
        let a = u32::from(alpha);
        let r = (u32::from(rgb.0) * a + 127) / 255;
        let g = (u32::from(rgb.1) * a + 127) / 255;
        let b = (u32::from(rgb.2) * a + 127) / 255;
        (a << 24) | (r << 16) | (g << 8) | b
    }

    fn create_memfd(size: usize) -> Option<OwnedFd> {
        use std::os::fd::FromRawFd;
        let name = CString::new("ryz-dimmer-shm").ok()?;
        let fd = unsafe { libc::memfd_create(name.as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 {
            return None;
        }
        if unsafe { libc::ftruncate(fd, size as libc::off_t) } != 0 {
            unsafe { libc::close(fd) };
            return None;
        }
        Some(unsafe { OwnedFd::from_raw_fd(fd) })
    }

    fn fill_buffer(
        entry: &mut LayerEntry,
        shm: &wl_shm::WlShm,
        qh: &QueueHandle<State>,
        argb: u32,
    ) {
        if !entry.configured || entry.width == 0 || entry.height == 0 {
            return;
        }
        if entry.last_color == Some(argb) {
            return;
        }
        let needed = (entry.width as usize) * (entry.height as usize) * 4;
        if entry.buf_size != needed || entry._fd.is_none() {
            if let Some(buf) = entry.buffer.take() {
                buf.destroy();
            }
            if let Some(pool) = entry.pool.take() {
                pool.destroy();
            }
            entry._fd = None;
            let Some(fd) = create_memfd(needed) else {
                return;
            };
            let pool = shm.create_pool(fd.as_fd(), needed as i32, qh, ());
            let buf = pool.create_buffer(
                0,
                entry.width as i32,
                entry.height as i32,
                (entry.width * 4) as i32,
                wl_shm::Format::Argb8888,
                qh,
                (),
            );
            entry.pool = Some(pool);
            entry.buffer = Some(buf);
            entry._fd = Some(fd);
            entry.buf_size = needed;
        }

        if let (Some(fd), Some(buf)) = (entry._fd.as_ref(), entry.buffer.as_ref()) {
            use std::os::fd::AsRawFd;
            let ptr = unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    needed,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED,
                    fd.as_raw_fd(),
                    0,
                )
            };
            if ptr != libc::MAP_FAILED {
                let slice = unsafe { std::slice::from_raw_parts_mut(ptr as *mut u32, needed / 4) };
                slice.fill(argb);
                unsafe { libc::munmap(ptr, needed) };
                entry.surface.attach(Some(buf), 0, 0);
                entry
                    .surface
                    .damage_buffer(0, 0, entry.width as i32, entry.height as i32);
                entry.surface.commit();
                entry.last_color = Some(argb);
            }
        }
    }

    pub fn run(shared: Arc<OverlayShared>) -> bool {
        let Ok(conn) = Connection::connect_to_env() else {
            return false;
        };
        let display = conn.display();
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        let mut state = State::default();
        let _registry = display.get_registry(&qh, ());
        if queue.roundtrip(&mut state).is_err() {
            return false;
        }

        let (Some(compositor), Some(shm), Some(layer_shell)) = (
            state.compositor.clone(),
            state.shm.clone(),
            state.layer_shell.clone(),
        ) else {
            eprintln!(
                "RYZ Dimmer: Wayland compositor does not advertise zwlr_layer_shell_v1; falling back to X11 if available."
            );
            return false;
        };

        if let Some(mgr) = state.xdg_mgr.clone() {
            for idx in 0..state.outputs.len() {
                let xdg = mgr.get_xdg_output(&state.outputs[idx].output, &qh, ());
                state.xdg_by_id.insert(xdg.id().protocol_id(), idx);
            }
        }
        let _ = queue.roundtrip(&mut state);

        loop {
            let (desired, _, _, _) = shared.snapshot();
            let _ = shared.take_dirty();
            let mut live_names = HashSet::new();

            for (idx, out) in state.outputs.iter().enumerate() {
                let key = if out.name.is_empty() {
                    format!("WL-{}", idx + 1)
                } else {
                    out.name.clone()
                };
                live_names.insert(key.clone());

                let entry = state.layers.entry(key.clone()).or_insert_with(|| {
                    let surface = compositor.create_surface(&qh, ());
                    let empty_region = compositor.create_region(&qh, ());
                    surface.set_input_region(Some(&empty_region));
                    empty_region.destroy();

                    let layer = layer_shell.get_layer_surface(
                        &surface,
                        Some(&out.output),
                        zwlr_layer_shell_v1::Layer::Overlay,
                        "ryz-dimmer".to_string(),
                        &qh,
                        (),
                    );
                    layer.set_anchor(zwlr_layer_surface_v1::Anchor::all());
                    layer.set_exclusive_zone(-1);
                    layer.set_keyboard_interactivity(
                        zwlr_layer_surface_v1::KeyboardInteractivity::None,
                    );
                    surface.commit();

                    state.layer_by_id.insert(layer.id().protocol_id(), key.clone());
                    LayerEntry {
                        surface,
                        layer,
                        width: 0,
                        height: 0,
                        configured: false,
                        last_color: None,
                        buffer: None,
                        pool: None,
                        _fd: None,
                        buf_size: 0,
                    }
                });

                let dim = desired.dims.get(&key).copied().unwrap_or(0);
                let alpha = alpha_for(dim, desired.max_limit);
                if alpha == 0 {
                    if entry.last_color.is_some() {
                        entry.surface.attach(None, 0, 0);
                        entry.surface.commit();
                        entry.last_color = None;
                    }
                } else {
                    let argb = premultiplied_argb(desired.rgb, alpha);
                    fill_buffer(entry, &shm, &qh, argb);
                }
            }

            state.layers.retain(|k, entry| {
                let keep = live_names.contains(k);
                if !keep {
                    if let Some(buf) = entry.buffer.take() {
                        buf.destroy();
                    }
                    if let Some(pool) = entry.pool.take() {
                        pool.destroy();
                    }
                    entry.layer.destroy();
                    entry.surface.destroy();
                }
                keep
            });

            let _ = conn.flush();
            let _ = queue.dispatch_pending(&mut state);
            if let Some(guard) = conn.prepare_read() {
                let _ = guard.read();
            }
            let _ = queue.dispatch_pending(&mut state);
            std::thread::sleep(Duration::from_millis(80));
        }
    }
}

#[cfg(target_os = "linux")]
mod x11_overlay {
    use std::collections::{HashMap, HashSet};
    use std::sync::Arc;
    use std::time::Duration;

    use x11rb::connection::Connection;
    use x11rb::protocol::shape::{self, SO};
    use x11rb::protocol::xproto::{
        ChangeGCAux, ClipOrdering, ColormapAlloc, ConfigureWindowAux, ConnectionExt, CreateGCAux,
        CreateWindowAux, PropMode, Rectangle, StackMode, VisualClass, Window as XWindow,
        WindowClass,
    };
    use x11rb::wrapper::ConnectionExt as WrapperExt;

    use super::{OverlayShared, alpha_for};
    use crate::monitors;

    struct WinEntry {
        window: XWindow,
        gc: u32,
        mapped: bool,
        rect: (i32, i32, i32, i32),
        last_argb: u32,
    }

    fn find_argb_visual(conn: &impl Connection, screen_num: usize) -> Option<(u8, u32)> {
        let screen = &conn.setup().roots[screen_num];
        for depth in &screen.allowed_depths {
            if depth.depth == 32 {
                for vis in &depth.visuals {
                    if vis.class == VisualClass::TRUE_COLOR {
                        return Some((depth.depth, vis.visual_id));
                    }
                }
            }
        }
        None
    }

    fn premultiplied_argb(rgb: (u8, u8, u8), alpha: u8) -> u32 {
        let a = u32::from(alpha);
        let r = (u32::from(rgb.0) * a + 127) / 255;
        let g = (u32::from(rgb.1) * a + 127) / 255;
        let b = (u32::from(rgb.2) * a + 127) / 255;
        (a << 24) | (r << 16) | (g << 8) | b
    }

    pub fn run(shared: Arc<OverlayShared>) {
        let Ok((conn, screen_num)) = x11rb::connect(None) else {
            return;
        };
        let Some((depth, visual)) = find_argb_visual(&conn, screen_num) else {
            eprintln!("RYZ Dimmer: X11 server has no 32-bit ARGB visual (compositor required).");
            return;
        };
        let root = conn.setup().roots[screen_num].root;
        let Ok(colormap) = conn.generate_id() else {
            return;
        };
        if conn
            .create_colormap(ColormapAlloc::NONE, colormap, root, visual)
            .is_err()
        {
            return;
        }

        let intern = |name: &[u8]| {
            conn.intern_atom(false, name)
                .ok()
                .and_then(|c| c.reply().ok())
                .map(|r| r.atom)
                .unwrap_or(0)
        };
        let atom_state = intern(b"_NET_WM_STATE");
        let atom_above = intern(b"_NET_WM_STATE_ABOVE");
        let atom_sticky = intern(b"_NET_WM_STATE_STICKY");
        let atom_skip_taskbar = intern(b"_NET_WM_STATE_SKIP_TASKBAR");
        let atom_skip_pager = intern(b"_NET_WM_STATE_SKIP_PAGER");
        let atom_type = intern(b"_NET_WM_WINDOW_TYPE");
        let atom_notification = intern(b"_NET_WM_WINDOW_TYPE_NOTIFICATION");

        let mut windows: HashMap<String, WinEntry> = HashMap::new();
        let mut last_tick = std::time::Instant::now();

        loop {
            let need_sync = shared.take_dirty() || last_tick.elapsed() >= Duration::from_millis(1200);
            if need_sync {
                last_tick = std::time::Instant::now();
                let (desired, dash_win, raise_dash, raise_paused) = shared.snapshot();
                let list = monitors::enumerate();
                let mut live = HashSet::new();

                for m in &list {
                    live.insert(m.name.clone());
                    let dim = desired.dims.get(&m.name).copied().unwrap_or(0);
                    let alpha = alpha_for(dim, desired.max_limit);

                    if alpha == 0 {
                        if let Some(entry) = windows.get_mut(&m.name) {
                            if entry.mapped {
                                let _ = conn.unmap_window(entry.window);
                                entry.mapped = false;
                            }
                        }
                        continue;
                    }

                    let argb = premultiplied_argb(desired.rgb, alpha);
                    let rect = m.rect();
                    let entry = match windows.get_mut(&m.name) {
                        Some(e) => e,
                        None => {
                            let (Ok(win), Ok(gc)) = (conn.generate_id(), conn.generate_id()) else {
                                continue;
                            };
                            let aux = CreateWindowAux::new()
                                .background_pixel(argb)
                                .border_pixel(0)
                                .override_redirect(1)
                                .colormap(colormap);
                            if conn
                                .create_window(
                                    depth,
                                    win,
                                    root,
                                    rect.0 as i16,
                                    rect.1 as i16,
                                    rect.2.max(1) as u16,
                                    rect.3.max(1) as u16,
                                    0,
                                    WindowClass::INPUT_OUTPUT,
                                    visual,
                                    &aux,
                                )
                                .is_err()
                            {
                                continue;
                            }
                            let _ = shape::rectangles(
                                &conn,
                                SO::SET,
                                shape::SK::INPUT,
                                ClipOrdering::UNSORTED,
                                win,
                                0,
                                0,
                                &[],
                            );
                            if atom_state != 0 {
                                let states = [
                                    atom_above,
                                    atom_sticky,
                                    atom_skip_taskbar,
                                    atom_skip_pager,
                                ];
                                let _ = conn.change_property32(
                                    PropMode::REPLACE,
                                    win,
                                    atom_state,
                                    x11rb::protocol::xproto::AtomEnum::ATOM,
                                    &states,
                                );
                            }
                            if atom_type != 0 && atom_notification != 0 {
                                let _ = conn.change_property32(
                                    PropMode::REPLACE,
                                    win,
                                    atom_type,
                                    x11rb::protocol::xproto::AtomEnum::ATOM,
                                    &[atom_notification],
                                );
                            }
                            let _ = conn.create_gc(gc, win, &CreateGCAux::new().foreground(argb));
                            windows.insert(
                                m.name.clone(),
                                WinEntry {
                                    window: win,
                                    gc,
                                    mapped: false,
                                    rect,
                                    last_argb: argb,
                                },
                            );
                            windows.get_mut(&m.name).unwrap()
                        }
                    };

                    let mut need_fill = entry.last_argb != argb || !entry.mapped;
                    if entry.rect != rect {
                        let _ = conn.configure_window(
                            entry.window,
                            &ConfigureWindowAux::new()
                                .x(rect.0)
                                .y(rect.1)
                                .width(rect.2.max(1) as u32)
                                .height(rect.3.max(1) as u32),
                        );
                        entry.rect = rect;
                        need_fill = true;
                    }
                    if !entry.mapped {
                        let _ = conn.map_window(entry.window);
                        entry.mapped = true;
                    }
                    if need_fill {
                        let _ = conn.change_gc(entry.gc, &ChangeGCAux::new().foreground(argb));
                        let _ = conn.poly_fill_rectangle(
                            entry.window,
                            entry.gc,
                            &[Rectangle {
                                x: 0,
                                y: 0,
                                width: rect.2.max(1) as u16,
                                height: rect.3.max(1) as u16,
                            }],
                        );
                        entry.last_argb = argb;
                    }
                    if !raise_paused {
                        let _ = conn.configure_window(
                            entry.window,
                            &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
                        );
                    }
                }

                if !raise_paused && raise_dash && dash_win != 0 {
                    let _ = conn.configure_window(
                        dash_win as XWindow,
                        &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
                    );
                }

                windows.retain(|k, entry| {
                    let keep = live.contains(k);
                    if !keep {
                        let _ = conn.free_gc(entry.gc);
                        let _ = conn.destroy_window(entry.window);
                    }
                    keep
                });
                let _ = conn.flush();
            }

            std::thread::sleep(Duration::from_millis(25));
        }
    }
}
