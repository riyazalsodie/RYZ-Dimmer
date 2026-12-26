//! Dedicated Win32 system-tray thread forwarding clicks to GPUI via async-channel.

use async_channel::Sender;
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, TranslateMessage,
};

use crate::assets;

#[derive(Debug, Clone, Copy)]
pub enum AppEvent {
    TrayLeftClick,
    TrayRightClick,
    SingleInstanceShow,
    MonitorsChanged,
    StateUpdated,
}

pub fn start(sender: Sender<AppEvent>) {
    std::thread::Builder::new()
        .name("ryz-tray".into())
        .spawn(move || {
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

            let mut builder =
                TrayIconBuilder::new().with_tooltip("RYZ Dimmer — Screen Dimmer Control");
            if let Some(icon) = icon {
                builder = builder.with_icon(icon);
            }
            let _tray = builder.build();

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
