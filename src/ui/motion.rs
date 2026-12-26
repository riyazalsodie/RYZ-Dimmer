//! Shared spring presets and interpolation helpers for smooth, zero-idle UI motion.

use gpui::{BoxShadow, Rgba, SpringConfig, hsla, point, px};

/// Snappy spring for button hover colors, borders, and icon states.
pub const BUTTON_SPRING: SpringConfig = SpringConfig::new(420.0, 32.0, 1.0);

/// Crisp spring for tactile press feedback on buttons and pills.
pub const PRESS_SPRING: SpringConfig = SpringConfig::new(640.0, 30.0, 1.0);

/// Lively spring for toggle switch thumb glide and mid-flight stretch.
pub const SWITCH_SPRING: SpringConfig = SpringConfig::new(440.0, 28.0, 1.0);

/// Smooth spring for slider progress bar and dim-preview transitions.
pub const SLIDER_SPRING: SpringConfig = SpringConfig::new(340.0, 30.0, 1.0);

/// Spring for monitor card border glow and tint swatch selection.
pub const CARD_SPRING: SpringConfig = SpringConfig::new(380.0, 32.0, 1.0);

/// Expressive spring for icon spins (refresh and reset).
pub const SPIN_SPRING: SpringConfig = SpringConfig::new(190.0, 22.0, 1.0);

#[inline]
pub fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn lerp_clamped(a: f32, b: f32, t: f32) -> f32 {
    lerp_f32(a, b, t.clamp(0.0, 1.0))
}

#[inline]
pub fn lerp_rgba(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba {
        r: lerp_f32(a.r, b.r, t),
        g: lerp_f32(a.g, b.g, t),
        b: lerp_f32(a.b, b.b, t),
        a: lerp_f32(a.a, b.a, t),
    }
}

/// Cyber-green outer glow shadow with animated opacity and blur radius.
pub fn neon_glow(alpha: f32, blur: f32, spread: f32) -> BoxShadow {
    BoxShadow {
        color: hsla(144.0 / 360.0, 1.0, 0.5, alpha.clamp(0.0, 1.0)),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(blur.max(0.0)),
        spread_radius: px(spread.max(0.0)),
        inset: false,
    }
}

/// Subtle red glow shadow for the close button hover state.
pub fn danger_glow(alpha: f32, blur: f32) -> BoxShadow {
    BoxShadow {
        color: hsla(0.0, 0.72, 0.51, alpha.clamp(0.0, 1.0)),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(blur.max(0.0)),
        spread_radius: px(0.0),
        inset: false,
    }
}
