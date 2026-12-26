//! Cross-platform system tray integration forwarding clicks to GPUI via async-channel.
//!
//! - Windows: dedicated Win32 message-pump thread (`tray-icon`).
//! - macOS: initialized on the AppKit main thread after GPUI starts NSApplication.
//! - Linux: pure-Rust D-Bus StatusNotifierItem (`tray-icon` with `ksni`).

use async_channel::Sender;
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

use crate::assets;

#[derive(Debug, Clone, Copy)]
pub enum AppEvent {
    TrayLeftClick,
    TrayRightClick,
    SingleInstanceShow,
    MonitorsChanged,
    StateUpdated,
}

fn build_tray(sender: Sender<AppEvent>) -> Option<tray_icon::TrayIcon> {
    TrayIconEvent::set_event_handler(Some(move |event| match event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } => {
            let _ = sender.try_send(AppEvent::TrayLeftClick);
        }
        TrayIconEvent::Click {
            button: MouseButton::Right,
            button_state: MouseButtonState::Up,
            ..
        } => {
            let _ = sender.try_send(AppEvent::TrayRightClick);
        }
        _ => {}
    }));

    let icon = assets::load_tray_icon_rgba()
        .and_then(|(rgba, width, height)| Icon::from_rgba(rgba, width, height).ok());

    let mut builder = TrayIconBuilder::new().with_tooltip("RYZ Dimmer — Screen Dimmer Control");
    if let Some(icon) = icon {
        builder = builder.with_icon(icon);
    }
    builder.build().ok()
}

#[cfg(windows)]
pub fn start(sender: Sender<AppEvent>) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, MSG, TranslateMessage,
    };

    std::thread::Builder::new()
        .name("ryz-tray".into())
        .spawn(move || {
            let _tray = build_tray(sender);
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        })
        .ok();
}

#[cfg(target_os = "macos")]
pub fn start(_sender: Sender<AppEvent>) {
    // On macOS, AppKit requires NSStatusItem creation on the main thread after
    // NSApplication has started; call `start_on_main_thread` inside GPUI's run callback.
}

#[cfg(target_os = "macos")]
pub fn start_on_main_thread(sender: Sender<AppEvent>) {
    if let Some(tray) = build_tray(sender) {
        // Keep the status item alive for the process lifetime.
        Box::leak(Box::new(tray));
    }
}

#[cfg(target_os = "linux")]
pub fn start(sender: Sender<AppEvent>) {
    std::thread::Builder::new()
        .name("ryz-tray".into())
        .spawn(move || {
            // `ksni` runs a D-Bus StatusNotifierItem service without requiring GTK.
            if let Some(_tray) = build_tray(sender) {
                loop {
                    std::thread::park();
                }
            }
        })
        .ok();
}

#[cfg(not(target_os = "macos"))]
pub fn start_on_main_thread(_sender: Sender<AppEvent>) {}
