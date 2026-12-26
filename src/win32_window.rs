//! Win32 window utilities replacing Tauri's window management layer.

use std::time::Duration;

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GetCursorPos, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
    HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow, SetWindowPos, ShowWindow,
};

use crate::monitors;

pub fn hwnd_from_window(window: &Window) -> Option<isize> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Some(win32.hwnd.get()),
        _ => None,
    }
}

pub fn set_always_on_top(hwnd: isize, enabled: bool) {
    if hwnd == 0 {
        return;
    }
    let insert_after = if enabled {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    unsafe {
        SetWindowPos(
            hwnd as HWND,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

pub fn outer_rect(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    if hwnd == 0 {
        return None;
    }
    let mut rect: RECT = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetWindowRect(hwnd as HWND, &mut rect) };
    if ok == 0 {
        return None;
    }
    Some((
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
    ))
}

pub fn outer_position(hwnd: isize) -> Option<(i32, i32)> {
    let (x, y, _, _) = outer_rect(hwnd)?;
    Some((x, y))
}

pub fn set_outer_position(hwnd: isize, x: i32, y: i32) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        SetWindowPos(
            hwnd as HWND,
            std::ptr::null_mut(),
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

pub fn is_window_minimized(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    unsafe { IsIconic(hwnd as HWND) != 0 }
}

pub fn restore_and_clamp_position(hwnd: isize, saved_x: Option<i32>, saved_y: Option<i32>) {
    if let (Some(x), Some(y)) = (saved_x, saved_y) {
        if x > -30_000 && y > -30_000 {
            set_outer_position(hwnd, x, y);
        }
    }
    ensure_on_screen(hwnd);
}

/// Pull the dashboard fully into a monitor's work area (screen minus taskbar)
/// after a monitor is unplugged, rearranged, or the saved position goes stale.
pub fn ensure_on_screen(hwnd: isize) {
    let Some((pos_x, pos_y, width, height)) = outer_rect(hwnd) else {
        return;
    };
    let monitor_list = monitors::enumerate();
    if monitor_list.is_empty() {
        return;
    }

    let rect = (pos_x, pos_y, width, height);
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

    if best_area <= 0 {
        let x = target.work_x + ((target.work_width - width) / 2).max(0);
        let y = target.work_y + ((target.work_height - height) / 2).max(0);
        set_outer_position(hwnd, x, y);
        return;
    }

    let min_x = target.work_x;
    let max_x = (target.work_x + target.work_width - width).max(min_x);
    let min_y = target.work_y;
    let max_y = (target.work_y + target.work_height - height).max(min_y);
    let x = pos_x.clamp(min_x, max_x);
    let y = pos_y.clamp(min_y, max_y);

    if x != pos_x || y != pos_y {
        set_outer_position(hwnd, x, y);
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
/// login; retry briefly just like the previous build.
pub fn schedule_foreground(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(120));
        force_foreground(hwnd);
        std::thread::sleep(Duration::from_millis(420));
        force_foreground(hwnd);
    });
}

pub fn force_foreground(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        let target = hwnd as HWND;
        ShowWindow(
            target,
            if IsIconic(target) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );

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

pub fn cursor_position() -> (i32, i32) {
    let mut point: POINT = unsafe { std::mem::zeroed() };
    unsafe {
        if GetCursorPos(&mut point) != 0 {
            (point.x, point.y)
        } else {
            (0, 0)
        }
    }
}

pub fn open_url(url: &str) {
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

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}
