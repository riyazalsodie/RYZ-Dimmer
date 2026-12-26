//! Custom frameless tray context menu with embedded live dim slider and spring animations.

use std::sync::Arc;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, App, Context, CursorStyle, ElementId, Entity, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, Render,
    SharedString, SpringAnimation, StatefulInteractiveElement, Styled, Subscription, Window, div,
    ease_out_quint, prelude::*, px, svg,
};

use crate::state::{AppController, Snapshot, WindowRegistry};
use crate::ui::motion::{self, BUTTON_SPRING, PRESS_SPRING, lerp_clamped, lerp_rgba};
use crate::ui::slider::NeonSlider;
use crate::ui::theme;

pub struct TrayMenuView {
    controller: Arc<AppController>,
    snapshot: Snapshot,
    slider: Entity<NeonSlider>,
    hovered_item: Option<&'static str>,
    pressed_item: Option<&'static str>,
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
            pressed_item: None,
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
        if !hovered && self.pressed_item == Some(id) {
            self.pressed_item = None;
        }
        if next != self.hovered_item {
            self.hovered_item = next;
            cx.notify();
        }
    }

    fn set_pressed(&mut self, id: &'static str, pressed: bool, cx: &mut Context<Self>) {
        let next = if pressed {
            Some(id)
        } else if self.pressed_item == Some(id) {
            None
        } else {
            self.pressed_item
        };
        if next != self.pressed_item {
            self.pressed_item = next;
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
        let hover_target = if self.hovered_item == Some(id) {
            1.0_f32
        } else {
            0.0_f32
        };
        let press_target = if self.pressed_item == Some(id) {
            1.0_f32
        } else {
            0.0_f32
        };
        let spr_hover = ElementId::Name(SharedString::from(format!("{id}-hover")));
        let spr_press = ElementId::Name(SharedString::from(format!("{id}-press")));

        div()
            .id(id)
            .w_full()
            .h(px(30.0))
            .cursor(CursorStyle::PointingHand)
            .on_hover(cx.listener(move |this, hovered: &bool, _window, cx| {
                this.set_hovered(id, *hovered, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _window, cx| {
                    this.set_pressed(id, true, cx);
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, _, _window, cx| {
                    this.set_pressed(id, false, cx);
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(move |this, _, _window, cx| {
                    this.set_pressed(id, false, cx);
                }),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                on_click(this, window, cx);
            }))
            .child(
                div().size_full().with_spring(
                    spr_hover,
                    SpringAnimation::new(BUTTON_SPRING).to(hover_target),
                    move |outer, raw_h| {
                        let h = raw_h.clamp(0.0, 1.0);
                        outer.flex().items_center().justify_center().child(
                            div().with_spring(
                                spr_press,
                                SpringAnimation::new(PRESS_SPRING).to(press_target),
                                move |el, raw_p| {
                                    let p = raw_p.clamp(0.0, 1.0);
                                    let bg_base = lerp_rgba(
                                        theme::neon_alpha(0x00),
                                        theme::neon(),
                                        h,
                                    );
                                    let bg = lerp_rgba(bg_base, theme::neon_hover(), p * 0.65);
                                    let fg = lerp_rgba(theme::white(), theme::bg_black(), h);
                                    let check_fg = lerp_rgba(theme::neon(), theme::bg_black(), h);
                                    let pad_x = lerp_clamped(10.0, 13.0, h);
                                    let item_h = lerp_clamped(30.0, 27.5, p);

                                    let mut el = el
                                        .flex()
                                        .items_center()
                                        .w_full()
                                        .h(px(item_h))
                                        .px(px(pad_x))
                                        .gap(px(8.0))
                                        .rounded(px(6.0))
                                        .bg(bg)
                                        .text_size(px(11.0))
                                        .font_weight(if h > 0.45 {
                                            FontWeight::EXTRA_BOLD
                                        } else {
                                            FontWeight::SEMIBOLD
                                        })
                                        .text_color(fg);
                                    if h > 0.04 {
                                        el = el.shadow(vec![motion::neon_glow(
                                            0.28 * h,
                                            lerp_clamped(0.0, 10.0, h),
                                            0.0,
                                        )]);
                                    }

                                    el.child(
                                        svg()
                                            .path(icon_path)
                                            .w(px(12.0))
                                            .h(px(12.0))
                                            .flex_shrink_0()
                                            .text_color(fg),
                                    )
                                    .child(div().flex_1().truncate().child(label))
                                    .when(show_check, |row| {
                                        row.child(
                                            svg()
                                                .path("icons/check.svg")
                                                .w(px(12.0))
                                                .h(px(12.0))
                                                .text_color(check_fg),
                                        )
                                    })
                                },
                            ),
                        )
                    },
                ),
            )
    }
}

impl Render for TrayMenuView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let always_on_top = self.snapshot.config.always_on_top;
        let compact_mode = self.snapshot.config.compact_mode;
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
                "tray-compact",
                if compact_mode {
                    "icons/maximize.svg"
                } else {
                    "icons/minimize.svg"
                },
                "Compact Mode",
                compact_mode,
                |this, window, cx| {
                    let next = !this.controller.config().compact_mode;
                    this.controller.set_flag("compact_mode", next, None);
                    (this.on_open_dashboard)(cx);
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
            .with_animation(
                "tray-menu-enter",
                Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint()),
                |el, t| el.opacity(t).mt(px(6.0 * (1.0 - t))),
            )
    }
}
