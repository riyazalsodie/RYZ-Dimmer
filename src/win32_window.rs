//! Cross-platform native window helpers.
//!
//! Keeps the existing Windows implementation untouched in `win32_window_win.rs`
//! and provides matching macOS (AppKit) and Linux (X11/Wayland) implementations.

#[cfg(windows)]
#[path = "win32_window_win.rs"]
mod imp;

#[cfg(windows)]
pub use imp::*;

#[cfg(target_os = "macos")]
mod imp {
    use std::process::Command;

    use gpui::Window;
    use objc2_app_kit::{NSEvent, NSScreen, NSWindow, NSWindowLevel};
    use objc2_foundation::{MainThreadMarker, NSPoint};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    use crate::monitors;

    pub fn hwnd_from_window(window: &Window) -> Option<isize> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        match handle.as_raw() {
            RawWindowHandle::AppKit(appkit) => Some(appkit.ns_view.as_ptr() as isize),
            _ => None,
        }
    }

    pub fn remove_window_frame(_hwnd: isize) {
        // GPUI already renders a borderless transparent title bar on macOS.
    }

    fn nswindow_from_view(view_ptr: isize) -> Option<objc2::rc::Retained<NSWindow>> {
        if view_ptr == 0 {
            return None;
        }
        unsafe {
            let view = view_ptr as *mut objc2_app_kit::NSView;
            (*view).window()
        }
    }

    pub fn set_always_on_top(hwnd: isize, enabled: bool) {
        if let Some(win) = nswindow_from_view(hwnd) {
            // Keep above normal apps (and slightly above NSScreenSaverWindowLevel overlays).
            let level: NSWindowLevel = if enabled { 1001 } else { 0 };
            win.setLevel(level);
        }
    }

    fn primary_height() -> f64 {
        let Some(mtm) = MainThreadMarker::new() else {
            return 0.0;
        };
        let screens = NSScreen::screens(mtm);
        screens
            .firstObject()
            .map(|s| s.frame().size.height)
            .unwrap_or(0.0)
    }

    pub fn outer_rect(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        let win = nswindow_from_view(hwnd)?;
        let frame = win.frame();
        let main_h = primary_height();
        let top_y = (main_h - (frame.origin.y + frame.size.height)).round() as i32;
        Some((
            frame.origin.x.round() as i32,
            top_y,
            frame.size.width.round() as i32,
            frame.size.height.round() as i32,
        ))
    }

    pub fn outer_position(hwnd: isize) -> Option<(i32, i32)> {
        let (x, y, _, _) = outer_rect(hwnd)?;
        Some((x, y))
    }

    pub fn set_outer_position(hwnd: isize, x: i32, y: i32) {
        if let Some(win) = nswindow_from_view(hwnd) {
            let frame = win.frame();
            let main_h = primary_height();
            let cocoa_y = main_h - (y as f64 + frame.size.height);
            win.setFrameOrigin(NSPoint::new(x as f64, cocoa_y));
        }
    }

    pub fn is_window_minimized(hwnd: isize) -> bool {
        nswindow_from_view(hwnd).is_some_and(|w| w.isMiniaturized())
    }

    pub fn restore_and_clamp_position(hwnd: isize, saved_x: Option<i32>, saved_y: Option<i32>) {
        if let (Some(x), Some(y)) = (saved_x, saved_y) {
            if x > -30_000 && y > -30_000 {
                set_outer_position(hwnd, x, y);
            }
        }
        ensure_on_screen(hwnd);
    }

    pub fn ensure_on_screen(hwnd: isize) {
        let Some((pos_x, pos_y, width, height)) = outer_rect(hwnd) else {
            return;
        };
        let list = monitors::enumerate();
        if list.is_empty() {
            return;
        }
        let target = list
            .iter()
            .find(|m| m.is_primary)
            .unwrap_or(&list[0]);
        let max_x = (target.work_x + target.work_width - width).max(target.work_x);
        let max_y = (target.work_y + target.work_height - height).max(target.work_y);
        let x = pos_x.clamp(target.work_x, max_x);
        let y = pos_y.clamp(target.work_y, max_y);
        if x != pos_x || y != pos_y {
            set_outer_position(hwnd, x, y);
        }
    }

    pub fn schedule_foreground(hwnd: isize) {
        force_foreground(hwnd);
    }

    pub fn force_foreground(hwnd: isize) {
        if let Some(win) = nswindow_from_view(hwnd) {
            if win.isMiniaturized() {
                win.deminiaturize(None);
            }
            win.makeKeyAndOrderFront(None);
        }
    }

    pub fn cursor_position() -> (i32, i32) {
        let pt = NSEvent::mouseLocation();
        let main_h = primary_height();
        (pt.x.round() as i32, (main_h - pt.y).round() as i32)
    }

    pub fn open_url(url: &str) {
        let _ = Command::new("open").arg(url).spawn();
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::process::Command;

    use gpui::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{
        ClientMessageEvent, ConnectionExt, EventMask, Window as XWindow,
    };

    pub fn hwnd_from_window(window: &Window) -> Option<isize> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        match handle.as_raw() {
            RawWindowHandle::Xlib(xlib) => Some(xlib.window as isize),
            RawWindowHandle::Xcb(xcb) => Some(xcb.window.get() as isize),
            _ => None,
        }
    }

    pub fn remove_window_frame(_hwnd: isize) {
        // GPUI creates frameless client-side-decorated transparent windows on Linux.
    }

    pub fn set_always_on_top(hwnd: isize, enabled: bool) {
        if hwnd == 0 || std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return;
        }
        let Ok((conn, screen_num)) = x11rb::connect(None) else {
            return;
        };
        let root = conn.setup().roots[screen_num].root;
        let (Ok(state_atom), Ok(above_atom)) = (
            conn.intern_atom(false, b"_NET_WM_STATE"),
            conn.intern_atom(false, b"_NET_WM_STATE_ABOVE"),
        ) else {
            return;
        };
        let (Ok(state_reply), Ok(above_reply)) = (state_atom.reply(), above_atom.reply()) else {
            return;
        };
        let action = if enabled { 1u32 } else { 0u32 };
        let event = ClientMessageEvent::new(
            32,
            hwnd as XWindow,
            state_reply.atom,
            [action, above_reply.atom, 0, 1, 0],
        );
        let _ = conn.send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            event,
        );
        let _ = conn.flush();
    }

    pub fn outer_rect(_hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        None
    }

    pub fn outer_position(_hwnd: isize) -> Option<(i32, i32)> {
        None
    }

    pub fn set_outer_position(_hwnd: isize, _x: i32, _y: i32) {}

    pub fn is_window_minimized(_hwnd: isize) -> bool {
        false
    }

    pub fn restore_and_clamp_position(_hwnd: isize, _saved_x: Option<i32>, _saved_y: Option<i32>) {}

    pub fn ensure_on_screen(_hwnd: isize) {}

    pub fn schedule_foreground(_hwnd: isize) {}

    pub fn force_foreground(_hwnd: isize) {}

    pub fn cursor_position() -> (i32, i32) {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return (0, 0);
        }
        let Ok((conn, screen_num)) = x11rb::connect(None) else {
            return (0, 0);
        };
        let root = conn.setup().roots[screen_num].root;
        if let Ok(cookie) = conn.query_pointer(root) {
            if let Ok(reply) = cookie.reply() {
                return (reply.root_x.into(), reply.root_y.into());
            }
        }
        (0, 0)
    }

    pub fn open_url(url: &str) {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

#[cfg(not(windows))]
pub use imp::*;
