//! Single-instance guard.
//!
//! - Windows: named kernel mutex + auto-reset show event.
//! - macOS / Linux: Unix domain socket in `$XDG_RUNTIME_DIR` or `$TMPDIR`.

#[cfg(windows)]
mod imp {
    use std::sync::atomic::{AtomicIsize, Ordering};

    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent,
        WaitForSingleObject,
    };

    const MUTEX_NAME: &str = r"Local\RYZDimmer.SingleInstance.v2";
    const EVENT_NAME: &str = r"Local\RYZDimmer.ShowDashboard.v2";

    static EVENT_HANDLE: AtomicIsize = AtomicIsize::new(0);

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn acquire() -> bool {
        unsafe {
            let name = wide(MUTEX_NAME);
            let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if handle.is_null() {
                return true;
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                return false;
            }

            let event_name = wide(EVENT_NAME);
            let event = CreateEventW(std::ptr::null(), 0, 0, event_name.as_ptr());
            if !event.is_null() {
                EVENT_HANDLE.store(event as isize, Ordering::SeqCst);
            }
            true
        }
    }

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
}

#[cfg(unix)]
mod imp {
    use std::io::Write;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::sync::Mutex;

    static LISTENER: Mutex<Option<UnixListener>> = Mutex::new(None);

    fn socket_path() -> PathBuf {
        let dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        dir.join("ryz-dimmer.sock")
    }

    pub fn acquire() -> bool {
        let path = socket_path();
        if path.exists() {
            if UnixStream::connect(&path).is_ok() {
                return false;
            }
            // Stale socket from an unclean exit.
            let _ = std::fs::remove_file(&path);
        }
        match UnixListener::bind(&path) {
            Ok(listener) => {
                if let Ok(mut slot) = LISTENER.lock() {
                    *slot = Some(listener);
                }
                true
            }
            Err(_) => true,
        }
    }

    pub fn notify_primary() {
        let path = socket_path();
        if let Ok(mut stream) = UnixStream::connect(path) {
            let _ = stream.write_all(b"show");
        }
    }

    pub fn spawn_listener<F>(on_show: F)
    where
        F: Fn() + Send + 'static,
    {
        let listener = LISTENER.lock().ok().and_then(|mut s| s.take());
        let Some(listener) = listener else {
            return;
        };
        std::thread::Builder::new()
            .name("ryz-single-instance".into())
            .spawn(move || {
                for incoming in listener.incoming() {
                    if incoming.is_ok() {
                        on_show();
                    }
                }
            })
            .ok();
    }
}

pub fn acquire() -> bool {
    imp::acquire()
}

pub fn notify_primary() {
    imp::notify_primary()
}

pub fn spawn_listener<F>(on_show: F)
where
    F: Fn() + Send + 'static,
{
    imp::spawn_listener(on_show)
}
