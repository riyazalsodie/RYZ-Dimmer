//! Native click-through dimming overlays.
//!
//! One layered `WS_POPUP` window per monitor, owned by a dedicated thread with
//! its own message pump. A timer re-applies geometry, click-through styles,
//! alpha and topmost z-order every tick so the dim layer survives display
//! sleep, resolution changes, Explorer restarts and fullscreen apps.

#![allow(unsafe_op_in_unsafe_fn)]

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use windows_sys::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, InvalidateRect, UpdateWindow,
    HBRUSH, PAINTSTRUCT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
    GetMessageW, GetWindowLongPtrW, IsIconic, IsWindowVisible, PostThreadMessageW,
    RegisterClassW, SetLayeredWindowAttributes, SetTimer, SetWindowDisplayAffinity,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, GWL_EXSTYLE, HWND_TOPMOST,
    LWA_ALPHA, MSG, SW_HIDE, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, WNDCLASSW, WM_APP, WM_ERASEBKGND, WM_PAINT, WM_TIMER,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::monitors::MonitorInfo;

const WATCHDOG_INTERVAL_MS: u32 = 1_200;
const OVERLAY_CLASS: &str = "RYZDimmerOverlayWindow";
/// Keep dim layers out of screen captures so dashboard thumbnails show the
/// real (un-dimmed) desktop instead of double-darkening it.
const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;
const REQUIRED_EX_STYLE: u32 =
    WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;

/// Paint colour for every overlay, as a Win32 `COLORREF`.
static PAINT_COLOR: AtomicU32 = AtomicU32::new(0x000000);

#[derive(Clone)]
pub struct Desired {
    pub dims: HashMap<String, i32>,
    pub rgb: (u8, u8, u8),
    pub max_limit: i32,
}

impl Default for Desired {
    fn default() -> Self {
        Self {
            dims: HashMap::new(),
            rgb: (0, 0, 0),
            max_limit: 95,
        }
    }
}

pub struct OverlayShared {
    desired: Mutex<Desired>,
    thread_id: AtomicU32,
    dashboard: AtomicIsize,
    raise_dashboard: AtomicBool,
    raise_paused: AtomicBool,
}

impl OverlayShared {
    pub fn new() -> Self {
        Self {
            desired: Mutex::new(Desired::default()),
            thread_id: AtomicU32::new(0),
            dashboard: AtomicIsize::new(0),
            raise_dashboard: AtomicBool::new(true),
            raise_paused: AtomicBool::new(false),
        }
    }

    pub fn set_desired(&self, desired: Desired) {
        if let Ok(mut slot) = self.desired.lock() {
            *slot = desired;
        }
        self.notify();
    }

    /// The dashboard HWND that must stay above the dim layer.
    pub fn set_dashboard(&self, hwnd: isize) {
        self.dashboard.store(hwnd, Ordering::SeqCst);
    }

    pub fn set_raise_dashboard(&self, enabled: bool) {
        self.raise_dashboard.store(enabled, Ordering::SeqCst);
        self.notify();
    }

    /// Stop re-raising overlays/dashboard while a tray menu or popup is open,
    /// so the popup cannot be pushed behind the dim layers.
    pub fn set_raise_paused(&self, paused: bool) {
        self.raise_paused.store(paused, Ordering::SeqCst);
        self.notify();
    }

    /// Wake the overlay thread so slider movement is applied immediately
    /// instead of waiting for the next watchdog tick.
    pub fn notify(&self) {
        let thread_id = self.thread_id.load(Ordering::Relaxed);
        if thread_id != 0 {
            unsafe {
                PostThreadMessageW(thread_id, WM_APP, 0, 0);
            }
        }
    }
}

struct OverlayWindow {
    hwnd: HWND,
}

impl OverlayWindow {
    fn new(hwnd: HWND, monitor: &MonitorInfo, alpha: u8) -> Option<Self> {
        if hwnd.is_null() {
            return None;
        }
        unsafe {
            // Set the alpha before the first paint so a fresh overlay can never
            // flash a fully opaque rectangle over the screen.
            SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
            SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                monitor.x,
                monitor.y,
                monitor.width,
                monitor.height,
                SWP_NOACTIVATE,
            );
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        Some(Self { hwnd })
    }
}

struct Engine {
    windows: HashMap<String, OverlayWindow>,
    color: (u8, u8, u8),
}

pub fn start(shared: Arc<OverlayShared>) {
    std::thread::Builder::new()
        .name("ryz-dim-overlays".into())
        .spawn(move || unsafe { run(shared) })
        .ok();
}

unsafe fn run(shared: Arc<OverlayShared>) {
    let instance = GetModuleHandleW(std::ptr::null());
    let class_name = wide(OVERLAY_CLASS);

    let mut window_class: WNDCLASSW = std::mem::zeroed();
    window_class.lpfnWndProc = Some(overlay_proc);
    window_class.hInstance = instance;
    window_class.hbrBackground = std::ptr::null_mut::<core::ffi::c_void>() as HBRUSH;
    window_class.lpszClassName = class_name.as_ptr();

    if RegisterClassW(&window_class) == 0 {
        // Almost always "class already registered" from a previous run in the
        // same process; carrying on is safe.
    }

    shared
        .thread_id
        .store(GetCurrentThreadId(), Ordering::SeqCst);

    let mut engine = Engine {
        windows: HashMap::new(),
        color: (0, 0, 0),
    };

    SetTimer(std::ptr::null_mut(), 1, WATCHDOG_INTERVAL_MS, None);
    apply(&shared, &mut engine, &class_name, instance);

    let mut message: MSG = std::mem::zeroed();
    loop {
        let result = GetMessageW(&mut message, std::ptr::null_mut(), 0, 0);
        if result <= 0 {
            break;
        }
        // Thread messages (PostThreadMessage / thread timers) have no HWND.
        if message.hwnd.is_null() {
            if message.message == WM_TIMER || message.message == WM_APP {
                apply(&shared, &mut engine, &class_name, instance);
            }
            continue;
        }
        TranslateMessage(&message);
        DispatchMessageW(&message);
    }
}

unsafe fn apply(
    shared: &OverlayShared,
    engine: &mut Engine,
    class_name: &[u16],
    instance: HINSTANCE,
) {
    let desired = match shared.desired.lock() {
        Ok(guard) => guard.clone(),
        Err(_) => return,
    };

    let monitors = crate::monitors::enumerate();
    let live: HashSet<&str> = monitors.iter().map(|m| m.name.as_str()).collect();

    // Drop overlays whose display disappeared.
    let stale: Vec<String> = engine
        .windows
        .keys()
        .filter(|name| !live.contains(name.as_str()))
        .cloned()
        .collect();
    for name in stale {
        if let Some(window) = engine.windows.remove(&name) {
            DestroyWindow(window.hwnd);
        }
    }

    // Tint changes need a repaint of every overlay.
    if engine.color != desired.rgb {
        PAINT_COLOR.store(colorref(desired.rgb), Ordering::Relaxed);
        engine.color = desired.rgb;
        for window in engine.windows.values() {
            InvalidateRect(window.hwnd, std::ptr::null(), 0);
            UpdateWindow(window.hwnd);
        }
    }

    let limit = desired.max_limit.clamp(1, 100);
    let paused = shared.raise_paused.load(Ordering::SeqCst);
    let insert_after = if paused {
        std::ptr::null_mut()
    } else {
        HWND_TOPMOST
    };
    let zorder = if paused { SWP_NOZORDER } else { 0 };

    for monitor in &monitors {
        let dim = desired.dims.get(&monitor.name).copied().unwrap_or(0);
        let alpha = alpha_for(dim, limit);

        if !engine.windows.contains_key(&monitor.name) {
            let hwnd = CreateWindowExW(
                REQUIRED_EX_STYLE,
                class_name.as_ptr(),
                std::ptr::null(),
                WS_POPUP,
                monitor.x,
                monitor.y,
                monitor.width.max(1),
                monitor.height.max(1),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            );
            match OverlayWindow::new(hwnd, monitor, alpha) {
                Some(window) => {
                    engine.windows.insert(monitor.name.clone(), window);
                }
                None => continue,
            }
        }

        let Some(window) = engine.windows.get(&monitor.name) else {
            continue;
        };

        // Windows can silently strip extended styles after a display power
        // cycle or an Explorer restart - put them back.
        let style = GetWindowLongPtrW(window.hwnd, GWL_EXSTYLE) as u32;
        if style & REQUIRED_EX_STYLE != REQUIRED_EX_STYLE {
            SetWindowLongPtrW(
                window.hwnd,
                GWL_EXSTYLE,
                (style | REQUIRED_EX_STYLE) as isize,
            );
            SetWindowPos(
                window.hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED | zorder,
            );
        }

        SetWindowPos(
            window.hwnd,
            insert_after,
            monitor.x,
            monitor.y,
            monitor.width.max(1),
            monitor.height.max(1),
            SWP_NOACTIVATE | zorder,
        );
        SetLayeredWindowAttributes(window.hwnd, 0, alpha, LWA_ALPHA);
        SetWindowDisplayAffinity(window.hwnd, WDA_EXCLUDEFROMCAPTURE);
        ShowWindow(
            window.hwnd,
            if alpha > 0 { SW_SHOWNOACTIVATE } else { SW_HIDE },
        );
    }

    if paused {
        return;
    }

    // Keep the dashboard above the dim layer so its header controls remain usable.
    let dashboard = shared.dashboard.load(Ordering::SeqCst);
    if shared.raise_dashboard.load(Ordering::SeqCst) && dashboard != 0 {
        let hwnd = dashboard as HWND;
        if IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

unsafe extern "system" fn overlay_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_PAINT => {
            let mut paint: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut paint);
            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);
            let brush = CreateSolidBrush(PAINT_COLOR.load(Ordering::Relaxed) as COLORREF);
            FillRect(hdc, &rect, brush);
            DeleteObject(brush);
            EndPaint(hwnd, &paint);
            0
        }
        WM_ERASEBKGND => 1,
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

fn alpha_for(dim: i32, limit: i32) -> u8 {
    let dim = dim.clamp(0, limit);
    if dim <= 0 {
        return 0;
    }
    // 95% is the hard ceiling - never allow a fully black, unrecoverable screen.
    let percent = (dim as f32 / 100.0).clamp(0.0, 0.95);
    (percent * 255.0).round().clamp(0.0, 242.0) as u8
}

fn colorref(rgb: (u8, u8, u8)) -> u32 {
    rgb.0 as u32 | ((rgb.1 as u32) << 8) | ((rgb.2 as u32) << 16)
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}
