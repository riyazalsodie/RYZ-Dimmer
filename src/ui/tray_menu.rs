//! Custom frameless tray context menu with embedded live dim slider.

use std::sync::Arc;

use gpui::{
    App, Context, CursorStyle, Entity, FontWeight, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, StatefulInteractiveElement, Styled, Subscription, Window, div,
    prelude::*, px, svg,
};

use crate::state::{AppController, Snapshot, WindowRegistry};
use crate::ui::slider::NeonSlider;
use crate::ui::theme;

pub struct TrayMenuView {
    controller: Arc<AppController>,
    snapshot: Snapshot,
    slider: Entity<NeonSlider>,
    hovered_item: Option<&'static str>,
    on_open_dashboard: Box<dyn Fn(&mut App)>,
    on_hide_dashboard: Box<dyn Fn(&mut App)>,
    _activation_subscription: Subscription,
}

impl TrayMenuView {
    pub fn new(
        controller: Arc<AppController>,
        window: &mut Window,
        cx: &mut Context<Self>,
        on_open_dashboard: impl Fn(&mut App) + 'static,
        on_hide_dashboard: impl Fn(&mut App) + 'static,
    ) -> Self {
        let snapshot = controller.snapshot();
        let max_limit = snapshot.config.max_dim_limit;
        let master = snapshot.config.master_dimmer.min(max_limit);

        let slider_controller = Arc::clone(&controller);
        let slider = cx.new(move |_| {
            NeonSlider::new("tray-dim-slider", master, 0, max_limit, {
                let c = Arc::clone(&slider_controller);
                move |level, _window, _cx| {
                    c.set_all_dims(level);
                }
            })
        });

        let activation_subscription =
            cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() {
                    this.close_self(window, cx);
                }
            });

        Self {
            controller,
            snapshot,
            slider,
            hovered_item: None,
            on_open_dashboard: Box::new(on_open_dashboard),
            on_hide_dashboard: Box::new(on_hide_dashboard),
            _activation_subscription: activation_subscription,
        }
    }

    pub fn sync_from_controller(&mut self, cx: &mut Context<Self>) {
        self.snapshot = self.controller.snapshot();
        let max_limit = self.snapshot.config.max_dim_limit;
        let master = self.snapshot.config.master_dimmer.min(max_limit);
        self.slider.update(cx, |s, cx| {
            s.set_range(0, max_limit, master);
            cx.notify();
        });
        cx.notify();
    }

    fn close_self(&self, window: &mut Window, cx: &mut App) {
        self.controller.overlay.set_raise_paused(false);
        if cx.has_global::<WindowRegistry>() {
            cx.global_mut::<WindowRegistry>().tray_menu = None;
        }
        window.remove_window();
    }

    fn set_hovered(&mut self, id: &'static str, hovered: bool, cx: &mut Context<Self>) {
        let next = if hovered {
            Some(id)
        } else if self.hovered_item == Some(id) {
            None
        } else {
            self.hovered_item
        };
        if next != self.hovered_item {
            self.hovered_item = next;
            cx.notify();
        }
    }

    fn menu_item(
        &self,
        id: &'static str,
        icon_path: &'static str,
        label: &'static str,
        show_check: bool,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_hovered = self.hovered_item == Some(id);
        let icon_color = if is_hovered {
            theme::bg_black()
        } else {
            theme::white()
        };
        let check_color = if is_hovered {
            theme::bg_black()
        } else {
            theme::neon()
        };

        div()
            .id(id)
            .flex()
            .items_center()
            .w_full()
            .h(px(30.0))
            .px(px(10.0))
            .gap(px(8.0))
            .rounded(px(6.0))
            .cursor(CursorStyle::PointingHand)
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::white())
            .hover(|style| {
                style
                    .bg(theme::neon())
                    .text_color(theme::bg_black())
                    .font_weight(FontWeight::EXTRA_BOLD)
            })
            .on_hover(cx.listener(move |this, hovered: &bool, _window, cx| {
                this.set_hovered(id, *hovered, cx);
            }))
            .on_click(cx.listener(move |this, _, window, cx| {
                on_click(this, window, cx);
            }))
            .child(
                svg()
                    .path(icon_path)
                    .w(px(12.0))
                    .h(px(12.0))
                    .flex_shrink_0()
                    .text_color(icon_color),
            )
            .child(div().flex_1().truncate().child(label))
            .when(show_check, |el| {
                el.child(
                    svg()
                        .path("icons/check.svg")
                        .w(px(12.0))
                        .h(px(12.0))
                        .text_color(check_color),
                )
            })
    }
}

impl Render for TrayMenuView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let always_on_top = self.snapshot.config.always_on_top;
        let master = self
            .snapshot
            .config
            .master_dimmer
            .min(self.snapshot.config.max_dim_limit);

        div()
            .id("tray-menu-root")
            .flex()
            .flex_col()
            .size_full()
            .p(px(6.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(theme::border_subtle())
            .bg(theme::bg_black())
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.close_self(window, cx);
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(28.0))
                    .px(px(10.0))
                    .gap(px(8.0))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .text_color(theme::neon())
                    .child(
                        svg()
                            .path("icons/zap.svg")
                            .w(px(12.0))
                            .h(px(12.0))
                            .text_color(theme::neon()),
                    )
                    .child("RYZ DIMMER"),
            )
            .child(div().my(px(4.0)).h(px(1.0)).bg(theme::border_header()))
            .child(self.menu_item(
                "tray-open",
                "icons/sliders.svg",
                "Open Dashboard",
                false,
                |this, window, cx| {
                    (this.on_open_dashboard)(cx);
                    this.close_self(window, cx);
                },
                cx,
            ))
            .child(self.menu_item(
                "tray-hide",
                "icons/minus.svg",
                "Minimize to Tray",
                false,
                |this, window, cx| {
                    (this.on_hide_dashboard)(cx);
                    this.close_self(window, cx);
                },
                cx,
            ))
            .child(self.menu_item(
                "tray-topmost",
                "icons/pin.svg",
                "Always on Top",
                always_on_top,
                |this, window, cx| {
                    let next = !this.controller.config().always_on_top;
                    let hwnd = cx
                        .try_global::<WindowRegistry>()
                        .and_then(|r| r.dashboard_hwnd);
                    this.controller.set_always_on_top(next, hwnd);
                    this.close_self(window, cx);
                },
                cx,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(40.0))
                    .px(px(8.0))
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(58.0))
                            .flex_shrink_0()
                            .font_family("Nasalization")
                            .text_size(px(9.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::neon())
                            .child(format!("Dim: {master}%")),
                    )
                    .child(div().flex_1().min_w_0().child(self.slider.clone())),
            )
            .child(div().my(px(4.0)).h(px(1.0)).bg(theme::border_header()))
            .child(self.menu_item(
                "tray-exit",
                "icons/x.svg",
                "Exit RYZ Dimmer",
                false,
                |this, _window, cx| {
                    this.controller.save_now();
                    cx.quit();
                },
                cx,
            ))
    }
}
