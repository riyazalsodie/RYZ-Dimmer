//! Cross-platform autostart integration.
//!
//! - Windows: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\RYZDimmer`
//! - macOS: `~/Library/LaunchAgents/dev.riyazz.ryzdimmer.plist`
//! - Linux: `${XDG_CONFIG_HOME:-$HOME/.config}/autostart/ryz-dimmer.desktop`

pub const APP_NAME: &str = "RYZDimmer";

#[cfg(windows)]
mod imp {
    use winreg::RegKey;
    use winreg::enums::*;

    use super::APP_NAME;

    const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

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

    pub fn is_current() -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN_SUBKEY, KEY_READ)
            .ok()
            .and_then(|key| key.get_value::<String, _>(APP_NAME).ok())
            .map(|value| normalize(&value) == normalize(&command_line()))
            .unwrap_or(false)
    }

    pub fn set_enabled(enabled: bool) -> bool {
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

    fn normalize(command: &str) -> String {
        command
            .trim()
            .replace('"', "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase()
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::path::PathBuf;

    fn plist_path() -> Option<PathBuf> {
        let home = std::env::var_os("HOME")?;
        Some(PathBuf::from(home).join("Library/LaunchAgents/dev.riyazz.ryzdimmer.plist"))
    }

    fn plist_contents() -> Option<String> {
        let exe = std::env::current_exe().ok()?;
        let exe = xml_escape(&exe.to_string_lossy());
        Some(format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>dev.riyazz.ryzdimmer</string>
  <key>ProgramArguments</key>
  <array>
    <string>{exe}</string>
    <string>--autostart</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
</dict>
</plist>
"#
        ))
    }

    fn xml_escape(value: &str) -> String {
        value
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    }

    pub fn is_enabled() -> bool {
        plist_path().is_some_and(|p| p.is_file())
    }

    pub fn is_current() -> bool {
        let (Some(path), Some(expected)) = (plist_path(), plist_contents()) else {
            return false;
        };
        std::fs::read_to_string(path).is_ok_and(|actual| actual == expected)
    }

    pub fn set_enabled(enabled: bool) -> bool {
        if cfg!(debug_assertions) {
            return true;
        }
        let Some(path) = plist_path() else {
            return false;
        };
        if enabled {
            let Some(contents) = plist_contents() else {
                return false;
            };
            if let Some(parent) = path.parent() {
                if std::fs::create_dir_all(parent).is_err() {
                    return false;
                }
            }
            std::fs::write(path, contents).is_ok()
        } else {
            match std::fs::remove_file(path) {
                Ok(()) => true,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
                Err(_) => false,
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::path::PathBuf;

    fn desktop_path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("autostart/ryz-dimmer.desktop"))
    }

    fn desktop_contents() -> Option<String> {
        let exe = std::env::current_exe().ok()?;
        let exe = exe.to_string_lossy().replace('"', "\\\"");
        Some(format!(
            "[Desktop Entry]\nType=Application\nName=RYZ Dimmer\nComment=Multi-monitor screen dimmer\nExec=\"{exe}\" --autostart\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
        ))
    }

    pub fn is_enabled() -> bool {
        desktop_path().is_some_and(|p| p.is_file())
    }

    pub fn is_current() -> bool {
        let (Some(path), Some(expected)) = (desktop_path(), desktop_contents()) else {
            return false;
        };
        std::fs::read_to_string(path).is_ok_and(|actual| actual == expected)
    }

    pub fn set_enabled(enabled: bool) -> bool {
        if cfg!(debug_assertions) {
            return true;
        }
        let Some(path) = desktop_path() else {
            return false;
        };
        if enabled {
            let Some(contents) = desktop_contents() else {
                return false;
            };
            if let Some(parent) = path.parent() {
                if std::fs::create_dir_all(parent).is_err() {
                    return false;
                }
            }
            std::fs::write(path, contents).is_ok()
        } else {
            match std::fs::remove_file(path) {
                Ok(()) => true,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
                Err(_) => false,
            }
        }
    }
}

pub fn is_enabled() -> bool {
    imp::is_enabled()
}

pub fn is_current() -> bool {
    imp::is_current()
}

pub fn set_enabled(enabled: bool) -> bool {
    imp::set_enabled(enabled)
}

/// Repair the autostart entry after an update: create it, rewrite a stale path,
/// or delete a leftover entry whose setting was turned off.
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
