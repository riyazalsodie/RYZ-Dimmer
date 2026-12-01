//! Windows startup (Run key) integration.
//!
//! The entry is self-healing: on every release launch it is rewritten to the
//! current executable so an app update or move cannot leave a dead autostart
//! command behind, and a leftover entry is removed when the user disables it.

use winreg::enums::*;
use winreg::RegKey;

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const APP_NAME: &str = "RYZDimmer";

pub fn command_line() -> String {
    match std::env::current_exe() {
        Ok(exe) => format!("\"{}\" --autostart", exe.to_string_lossy()),
        Err(_) => String::new(),
    }
}

pub fn is_enabled() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_SUBKEY, KEY_READ)
        .ok()
        .and_then(|key| key.get_value::<String, _>(APP_NAME).ok())
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false)
}

/// `true` when the registered command points at this exact executable.
pub fn is_current() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_SUBKEY, KEY_READ)
        .ok()
        .and_then(|key| key.get_value::<String, _>(APP_NAME).ok())
        .map(|value| normalize(&value) == normalize(&command_line()))
        .unwrap_or(false)
}

pub fn set_enabled(enabled: bool) -> bool {
    // Never point the Run key at a debug binary: `cargo clean` would leave a
    // broken startup entry behind.
    if cfg!(debug_assertions) {
        return true;
    }

    let attempt = (|| -> std::io::Result<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu.create_subkey(RUN_SUBKEY)?;
        if enabled {
            let cmd = command_line();
            if cmd.is_empty() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "unable to resolve executable path",
                ));
            }
            key.set_value(APP_NAME, &cmd)?;
        } else if let Err(err) = key.delete_value(APP_NAME) {
            if err.kind() != std::io::ErrorKind::NotFound {
                return Err(err);
            }
        }
        Ok(())
    })();

    attempt.is_ok()
}

/// Repair the Run key after an update: create it, rewrite a stale path, or
/// delete a leftover entry whose setting was turned off.
pub fn sync(enabled: bool) {
    if cfg!(debug_assertions) {
        return;
    }
    if enabled {
        if !is_current() {
            set_enabled(true);
        }
    } else if is_enabled() {
        set_enabled(false);
    }
}

fn normalize(command: &str) -> String {
    command
        .trim()
        .replace('"', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}
