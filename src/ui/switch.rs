//! Compact pill toggle switch matching the OLED / Cyber Green theme.

use gpui::{
    App, CursorStyle, ElementId, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::ui::theme;

pub fn render_switch(
    id: impl Into<ElementId>,
    checked: bool,
    on_toggle: impl Fn(bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let track_bg = if checked {
        theme::neon()
    } else {
        theme::bg_track()
    };
    let track_border = if checked {
        theme::neon()
    } else {
        theme::border_main()
    };
    let thumb_bg = if checked {
        theme::bg_black()
    } else {
        theme::text_subtle()
    };

    div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .flex_shrink_0()
        .w(px(36.0))
        .h(px(20.0))
        .rounded_full()
        .bg(track_bg)
        .border_1()
        .border_color(track_border)
        .cursor(CursorStyle::PointingHand)
        .on_click(move |_event, window, cx| {
            on_toggle(!checked, window, cx);
        })
        .child(
            div()
                .w(px(14.0))
                .h(px(14.0))
                .rounded_full()
                .bg(thumb_bg)
                .ml(px(if checked { 18.0 } else { 2.0 })),
        )
}
