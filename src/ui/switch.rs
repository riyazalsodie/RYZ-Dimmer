//! Compact pill toggle switch with smooth spring glide and mid-flight thumb stretch.

use gpui::{
    AnimationExt, App, CursorStyle, ElementId, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, SpringAnimation, StatefulInteractiveElement, Styled, Window, div,
    px,
};

use crate::ui::motion::{self, BUTTON_SPRING, SWITCH_SPRING, lerp_clamped, lerp_rgba};
use crate::ui::theme;

pub fn render_switch(
    id: &'static str,
    checked: bool,
    hovered: bool,
    pressed: bool,
    on_hover: impl Fn(&bool, &mut Window, &mut App) + 'static,
    on_press: impl Fn(&bool, &mut Window, &mut App) + 'static,
    on_toggle: impl Fn(bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let target = if checked { 1.0_f32 } else { 0.0_f32 };
    let hover_target = if pressed {
        1.0_f32
    } else if hovered {
        0.7_f32
    } else {
        0.0_f32
    };

    let spr_state_id = SharedString::from(format!("{id}-state"));
    let spr_hover_id = SharedString::from(format!("{id}-hover"));
    let on_press = std::rc::Rc::new(on_press);
    let on_down = std::rc::Rc::clone(&on_press);
    let on_up = std::rc::Rc::clone(&on_press);
    let on_up_out = on_press;

    div()
        .id(ElementId::Name(SharedString::new_static(id)))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .w(px(36.0))
        .h(px(20.0))
        .cursor(CursorStyle::PointingHand)
        .on_hover(on_hover)
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            on_down(&true, window, cx);
        })
        .on_mouse_up(MouseButton::Left, move |_, window, cx| {
            on_up(&false, window, cx);
        })
        .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
            on_up_out(&false, window, cx);
        })
        .on_click(move |_event, window, cx| {
            on_toggle(!checked, window, cx);
        })
        .child(
            div().size_full().with_spring(
                ElementId::Name(spr_hover_id),
                SpringAnimation::new(BUTTON_SPRING).to(hover_target),
                move |wrap, h| {
                    let h = h.clamp(0.0, 1.0);
                    wrap.flex().items_center().justify_center().child(
                        div().with_spring(
                            ElementId::Name(spr_state_id),
                            SpringAnimation::new(SWITCH_SPRING).to(target),
                            move |track, raw_t| {
                                let t = raw_t.clamp(0.0, 1.0);
                                let flight = (1.0 - (2.0 * t - 1.0).abs()).clamp(0.0, 1.0);

                                let off_border = lerp_rgba(
                                    theme::border_main(),
                                    theme::neon_alpha(0x80),
                                    h * 0.85,
                                );
                                let track_bg = lerp_rgba(theme::bg_track(), theme::neon(), t);
                                let track_border = lerp_rgba(off_border, theme::neon(), t);
                                let thumb_bg = lerp_rgba(
                                    lerp_rgba(theme::text_subtle(), theme::white(), h * 0.55),
                                    theme::bg_black(),
                                    t,
                                );

                                // Stretch the thumb smoothly mid-glide while staying inside the 34px inner track.
                                let thumb_h = lerp_clamped(14.0, 12.5, (h - 0.65).max(0.0) * 1.4);
                                let thumb_w = 14.0 + 4.5 * flight + (if pressed { 1.5 } else { 0.0 });
                                let thumb_ml = (2.0 + 16.0 * t - (thumb_w - 14.0) * t)
                                    .clamp(1.5, (34.0 - thumb_w - 1.5).max(1.5));

                                let glow_alpha = 0.42 * t + 0.14 * h;
                                let mut track = track
                                    .flex()
                                    .items_center()
                                    .w(px(36.0))
                                    .h(px(20.0))
                                    .rounded_full()
                                    .bg(track_bg)
                                    .border_1()
                                    .border_color(track_border);
                                if glow_alpha > 0.02 {
                                    track = track.shadow(vec![motion::neon_glow(
                                        glow_alpha,
                                        lerp_clamped(4.0, 11.0, (t + h * 0.5).clamp(0.0, 1.0)),
                                        0.0,
                                    )]);
                                }

                                track.child(
                                    div()
                                        .w(px(thumb_w))
                                        .h(px(thumb_h))
                                        .rounded_full()
                                        .bg(thumb_bg)
                                        .ml(px(thumb_ml)),
                                )
                            },
                        ),
                    )
                },
            ),
        )
}
