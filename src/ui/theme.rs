//! RYZ OLED Pitch Black & Cyber Green palette and shared UI constants.

use gpui::{Hsla, Rgba, rgb, rgba};

pub const WINDOW_HEIGHT: f32 = 465.0;
pub const MIN_WINDOW_WIDTH: f32 = 542.0;
pub const MAX_WINDOW_WIDTH: f32 = 1100.0;

pub const TRAY_MENU_WIDTH: f32 = 260.0;
pub const TRAY_MENU_HEIGHT: f32 = 262.0;

pub fn bg_black() -> Rgba {
    rgb(0x000000)
}

pub fn bg_card() -> Rgba {
    rgb(0x050505)
}

pub fn bg_surface_alt() -> Rgba {
    rgb(0x0A0D12)
}

pub fn bg_preview() -> Rgba {
    rgb(0x0A0F16)
}

pub fn bg_track() -> Rgba {
    rgb(0x161D26)
}

pub fn border_main() -> Rgba {
    rgb(0x1E2530)
}

pub fn border_header() -> Rgba {
    rgb(0x181E26)
}

pub fn border_subtle() -> Rgba {
    rgb(0x1C232E)
}

pub fn divider() -> Rgba {
    rgba(0xFFFFFF0D)
}

pub fn neon() -> Rgba {
    rgb(0x00FF66)
}

pub fn neon_hover() -> Rgba {
    rgb(0x00E65C)
}

pub fn neon_alpha(alpha: u8) -> Rgba {
    rgba(0x00FF6600 | u32::from(alpha))
}

pub fn white() -> Rgba {
    rgb(0xFFFFFF)
}

pub fn white_alpha(alpha: u8) -> Rgba {
    rgba(0xFFFFFF00 | u32::from(alpha))
}

pub fn text_muted() -> Rgba {
    rgb(0x737373)
}

pub fn text_dim() -> Rgba {
    rgb(0x525252)
}

pub fn text_faint() -> Rgba {
    rgb(0x404040)
}

pub fn text_light() -> Rgba {
    rgb(0xD4D4D4)
}

pub fn text_subtle() -> Rgba {
    rgb(0xA3A3A3)
}

pub fn danger_red() -> Rgba {
    rgb(0xDC2626)
}

pub fn hex_rgba(hex: &str, alpha: f32) -> Hsla {
    let (r, g, b) = crate::config::parse_hex(hex);
    let color = Rgba {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
        a: alpha.clamp(0.0, 1.0),
    };
    color.into()
}

pub struct TintOption {
    pub hex: &'static str,
    pub label: &'static str,
    pub full_name: &'static str,
}

pub const TINTS: [TintOption; 4] = [
    TintOption {
        hex: "#000000",
        label: "BLACK",
        full_name: "OLED Black",
    },
    TintOption {
        hex: "#1C1000",
        label: "AMBER",
        full_name: "Warm Amber",
    },
    TintOption {
        hex: "#1C0505",
        label: "RED",
        full_name: "Night Red",
    },
    TintOption {
        hex: "#000B1C",
        label: "BLUE",
        full_name: "Deep Blue",
    },
];

pub const COMPACT_WINDOW_WIDTH: f32 = 340.0;

pub fn width_for_monitors(count: usize) -> f32 {
    let needed = (count * 245 + count.saturating_sub(1) * 14 + 38) as f32;
    needed.clamp(MIN_WINDOW_WIDTH, MAX_WINDOW_WIDTH)
}

pub fn compact_height_for_monitors(count: usize) -> f32 {
    // 48px title bar + 20px vertical padding + rows (or empty state) + 38px footer.
    let rows = if count == 0 { 64.0 } else { count as f32 * 56.0 };
    (48.0 + 20.0 + rows + 38.0).clamp(170.0, 440.0)
}

pub fn window_size_for(compact_mode: bool, monitor_count: usize) -> (f32, f32) {
    if compact_mode {
        (COMPACT_WINDOW_WIDTH, compact_height_for_monitors(monitor_count))
    } else {
        (width_for_monitors(monitor_count), WINDOW_HEIGHT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn width_matches_qt_and_tauri_rules() {
        assert_eq!(width_for_monitors(0), 542.0);
        assert_eq!(width_for_monitors(1), 542.0);
        assert_eq!(width_for_monitors(2), 542.0);
        assert_eq!(width_for_monitors(3), 801.0);
        assert_eq!(width_for_monitors(4), 1060.0);
        assert_eq!(width_for_monitors(5), 1100.0);
    }

    #[test]
    fn compact_height_scales_and_clamps() {
        assert_eq!(compact_height_for_monitors(0), 170.0);
        assert_eq!(compact_height_for_monitors(1), 170.0);
        assert_eq!(compact_height_for_monitors(2), 218.0);
        assert_eq!(compact_height_for_monitors(3), 274.0);
        assert_eq!(compact_height_for_monitors(10), 440.0);
    }
}
