//! Single-instance guard.
//!
//! A named kernel mutex makes exactly one process primary. Secondary launches
//! set a named auto-reset event and exit immediately; the primary listens on
//! that event and raises the dashboard instead of spawning a duplicate tray.

use std::sync::atomic::{AtomicIsize, Ordering};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
    INFINITE,
};

const MUTEX_NAME: &str = r"Local\RYZDimmer.SingleInstance.v2";
const EVENT_NAME: &str = r"Local\RYZDimmer.ShowDashboard.v2";

static EVENT_HANDLE: AtomicIsize = AtomicIsize::new(0);

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Returns `true` when this process owns the instance mutex.
pub fn acquire() -> bool {
    unsafe {
        let name = wide(MUTEX_NAME);
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if handle.is_null() {
            // If the kernel refuses to create the mutex, prefer running over
            // silently refusing to start.
            return true;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return false;
        }

        // The kernel object stays alive until the process exits; the handle
        // value itself does not need further cleanup.
        let event_name = wide(EVENT_NAME);
        let event = CreateEventW(std::ptr::null(), 0, 0, event_name.as_ptr());
        if !event.is_null() {
            EVENT_HANDLE.store(event as isize, Ordering::SeqCst);
        }
        true
    }
}

/// Secondary process: ask the running instance to show its dashboard.
pub fn notify_primary() {
    unsafe {
        let name = wide(EVENT_NAME);
        let event = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
        if !event.is_null() {
            SetEvent(event);
            let _ = CloseHandle(event);
        }
    }
}

/// Primary process: block on the show event and invoke `on_show` each time a
/// second launch happens.
pub fn spawn_listener<F>(on_show: F)
where
    F: Fn() + Send + 'static,
{
    let raw = EVENT_HANDLE.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }

    std::thread::Builder::new()
        .name("ryz-single-instance".into())
        .spawn(move || unsafe {
            let event = raw as HANDLE;
            loop {
                if WaitForSingleObject(event, INFINITE) == 0 {
                    on_show();
                }
            }
        })
        .ok();
}
