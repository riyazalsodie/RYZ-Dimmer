//! Main frameless OLED dashboard view (Displays + Settings).

use std::collections::{HashMap, HashSet};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, App, BoxShadow, Context, CursorStyle, ElementId, Entity, FontWeight,
    ImageSource, InteractiveElement, IntoElement, MouseButton, ParentElement, Radians, Render,
    RenderImage, SharedString, SpringAnimation, StatefulInteractiveElement, Styled, Subscription,
    Task, Transformation, Window, div, ease_out_quint, hsla, img, point, prelude::*, px, rgb,
    size, svg,
};

use crate::assets;
use crate::capture;
use crate::monitors::MonitorInfo;
use crate::state::{AppController, Snapshot, WindowRegistry};
use crate::ui::motion::{
    self, BUTTON_SPRING, CARD_SPRING, PRESS_SPRING, SLIDER_SPRING, SPIN_SPRING, lerp_clamped,
    lerp_rgba,
};
use crate::ui::slider::NeonSlider;
use crate::ui::switch::render_switch;
use crate::ui::theme::{self, TINTS, window_size_for};
use crate::win32_window;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Displays,
    Settings,
}

pub struct DashboardView {
    controller: Arc<AppController>,
    snapshot: Snapshot,
    view: ViewMode,
    view_gen: u64,
    refreshing: bool,
    refresh_spins: u32,
    reset_spins: u32,
    hovered_id: Option<SharedString>,
    pressed_id: Option<SharedString>,
    logo: Option<Arc<RenderImage>>,
    previews: HashMap<String, Arc<RenderImage>>,
    monitor_sliders: HashMap<String, Entity<NeonSlider>>,
    master_slider: Entity<NeonSlider>,
    cap_slider: Entity<NeonSlider>,
    last_width: f32,
    last_height: f32,
    _preview_task: Task<()>,
    _bounds_subscription: Subscription,
}

impl DashboardView {
    pub fn new(
        controller: Arc<AppController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let snapshot = controller.snapshot();
        let max_limit = snapshot.config.max_dim_limit;
        let master = snapshot.config.master_dimmer.min(max_limit);

        let master_controller = Arc::clone(&controller);
        let master_slider = cx.new(move |_| {
            NeonSlider::new("master-slider", master, 0, max_limit, {
                let c = Arc::clone(&master_controller);
                move |level, _window, _cx| {
                    c.set_all_dims(level);
                }
            })
        });

        let cap_controller = Arc::clone(&controller);
        let cap_slider = cx.new(move |_| {
            NeonSlider::new("cap-slider", max_limit, 50, 95, {
                let c = Arc::clone(&cap_controller);
                move |limit, _window, _cx| {
                    c.set_max_limit(limit);
                }
            })
        });

        let mut monitor_sliders = HashMap::new();
        for monitor in &snapshot.monitors {
            let dim = snapshot.config.monitors.get(&monitor.name).copied().unwrap_or(0);
            monitor_sliders.insert(
                monitor.name.clone(),
                Self::make_monitor_slider(&controller, &monitor.name, dim, max_limit, cx),
            );
        }

        let (last_width, last_height) =
            window_size_for(snapshot.config.compact_mode, snapshot.monitors.len());

        // Save outer position when the user drags the window.
        let bounds_controller = Arc::clone(&controller);
        let bounds_subscription = cx.observe_window_bounds(window, move |_this, window, _cx| {
            if let Some(hwnd) = win32_window::hwnd_from_window(window) {
                if let Some((x, y)) = win32_window::outer_position(hwnd) {
                    bounds_controller.store_window_position(x, y);
                }
            }
        });

        // Respect `minimize_to_tray` on window close.
        let close_controller = Arc::clone(&controller);
        window.on_window_should_close(cx, move |window, cx| {
            if let Some(hwnd) = win32_window::hwnd_from_window(window) {
                if let Some((x, y)) = win32_window::outer_position(hwnd) {
                    close_controller.store_window_position(x, y);
                }
            }
            close_controller.save_now();
            close_controller.overlay.set_dashboard(0);

            if cx.has_global::<WindowRegistry>() {
                let reg = cx.global_mut::<WindowRegistry>();
                reg.dashboard = None;
                reg.dashboard_hwnd = None;
            }

            if !close_controller.config().minimize_to_tray {
                cx.quit();
            }
            true
        });

        let preview_task = cx.spawn(Self::run_preview_loop);

        Self {
            controller,
            snapshot,
            view: ViewMode::Displays,
            view_gen: 0,
            refreshing: false,
            refresh_spins: 0,
            reset_spins: 0,
            hovered_id: None,
            pressed_id: None,
            logo: assets::load_logo_image(),
            previews: HashMap::new(),
            monitor_sliders,
            master_slider,
            cap_slider,
            last_width,
            last_height,
            _preview_task: preview_task,
            _bounds_subscription: bounds_subscription,
        }
    }

    fn is_hovered(&self, id: &str) -> bool {
        self.hovered_id.as_deref() == Some(id)
    }

    fn is_pressed(&self, id: &str) -> bool {
        self.pressed_id.as_deref() == Some(id)
    }

    fn set_hovered(&mut self, id: impl Into<SharedString>, hovered: bool, cx: &mut Context<Self>) {
        let id = id.into();
        let next = if hovered {
            Some(id.clone())
        } else if self.hovered_id.as_deref() == Some(id.as_ref()) {
            None
        } else {
            self.hovered_id.clone()
        };
        let mut changed = next != self.hovered_id;
        self.hovered_id = next;
        if !hovered && self.pressed_id.as_deref() == Some(id.as_ref()) {
            self.pressed_id = None;
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    fn set_pressed(&mut self, id: impl Into<SharedString>, pressed: bool, cx: &mut Context<Self>) {
        let id = id.into();
        let next = if pressed {
            Some(id)
        } else if self.pressed_id.as_deref() == Some(id.as_ref()) {
            None
        } else {
            self.pressed_id.clone()
        };
        if next != self.pressed_id {
            self.pressed_id = next;
            cx.notify();
        }
    }

    fn make_monitor_slider(
        controller: &Arc<AppController>,
        monitor_name: &str,
        dim: i32,
        max_limit: i32,
        cx: &mut Context<Self>,
    ) -> Entity<NeonSlider> {
        let c = Arc::clone(controller);
        let name = monitor_name.to_string();
        let slider_id = format!("monitor-slider-{name}");
        cx.new(move |_| {
            NeonSlider::new(slider_id, dim, 0, max_limit, {
                let c = Arc::clone(&c);
                let name = name.clone();
                move |level, _window, _cx| {
                    c.set_monitor_dim(&name, level);
                }
            })
        })
    }

    async fn run_preview_loop(this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp) {
        cx.background_executor()
            .timer(Duration::from_millis(200))
            .await;

        loop {
            let result = this.update(cx, |view, _cx| {
                if view.view == ViewMode::Displays && !view.snapshot.config.compact_mode {
                    Some(view.snapshot.monitors.clone())
                } else {
                    None
                }
            });

            let monitors = match result {
                Ok(Some(monitors)) => monitors,
                Ok(None) => {
                    cx.background_executor()
                        .timer(Duration::from_secs(1))
                        .await;
                    continue;
                }
                Err(_) => break,
            };

            if !monitors.is_empty() {
                let captured: Vec<(String, Arc<RenderImage>)> = cx
                    .background_executor()
                    .spawn(async move {
                        let mut results = Vec::new();
                        for monitor in monitors {
                            if let Some(image) = capture::capture_monitor(&monitor) {
                                results.push((monitor.name, image));
                            }
                        }
                        results
                    })
                    .await;

                if this
                    .update(cx, |view, cx| {
                        for (name, frame) in captured {
                            if let Some(old) = view.previews.insert(name, frame) {
                                cx.drop_image(old, None);
                            }
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }

            cx.background_executor()
                .timer(Duration::from_secs(4))
                .await;
        }
    }

    pub fn sync_from_controller(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prev_compact = self.snapshot.config.compact_mode;
        self.snapshot = self.controller.snapshot();
        if self.snapshot.config.compact_mode != prev_compact {
            if self.snapshot.config.compact_mode {
                self.view = ViewMode::Displays;
            }
            self.view_gen = self.view_gen.wrapping_add(1);
        }
        let max_limit = self.snapshot.config.max_dim_limit;
        let master = self.snapshot.config.master_dimmer.min(max_limit);

        self.master_slider.update(cx, |slider, cx| {
            slider.set_range(0, max_limit, master);
            cx.notify();
        });
        self.cap_slider.update(cx, |slider, cx| {
            slider.set_value(max_limit);
            cx.notify();
        });

        let live: HashSet<String> = self
            .snapshot
            .monitors
            .iter()
            .map(|m| m.name.clone())
            .collect();
        self.monitor_sliders.retain(|k, _| live.contains(k));
        let stale_previews: Vec<String> = self
            .previews
            .keys()
            .filter(|k| !live.contains(*k))
            .cloned()
            .collect();
        for key in stale_previews {
            if let Some(old) = self.previews.remove(&key) {
                cx.drop_image(old, Some(window));
            }
        }

        for monitor in &self.snapshot.monitors {
            let dim = self
                .snapshot
                .config
                .monitors
                .get(&monitor.name)
                .copied()
                .unwrap_or(0)
                .min(max_limit);
            if let Some(slider) = self.monitor_sliders.get(&monitor.name) {
                slider.update(cx, |s, cx| {
                    s.set_range(0, max_limit, dim);
                    cx.notify();
                });
            } else {
                let slider = Self::make_monitor_slider(
                    &self.controller,
                    &monitor.name,
                    dim,
                    max_limit,
                    cx,
                );
                self.monitor_sliders.insert(monitor.name.clone(), slider);
            }
        }

        let (target_w, target_h) =
            window_size_for(self.snapshot.config.compact_mode, self.snapshot.monitors.len());
        if (target_w - self.last_width).abs() > 0.5 || (target_h - self.last_height).abs() > 0.5 {
            self.last_width = target_w;
            self.last_height = target_h;
            window.resize(size(px(target_w), px(target_h)));
            if let Some(hwnd) = win32_window::hwnd_from_window(window) {
                win32_window::ensure_on_screen(hwnd);
            }
        }

        cx.notify();
    }

    fn toggle_compact_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = !self.snapshot.config.compact_mode;
        self.controller.set_flag("compact_mode", next, None);
        if next {
            self.view = ViewMode::Displays;
        }
        self.view_gen = self.view_gen.wrapping_add(1);
        self.sync_from_controller(window, cx);
    }

    fn toggle_topmost(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = !self.snapshot.config.always_on_top;
        let hwnd = win32_window::hwnd_from_window(window);
        self.controller.set_always_on_top(next, hwnd);
        self.sync_from_controller(window, cx);
    }

    fn refresh_monitors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refreshing = true;
        self.refresh_spins = self.refresh_spins.wrapping_add(1);
        self.controller.refresh_monitors();
        self.sync_from_controller(window, cx);
        let spin_id = self.refresh_spins;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(480))
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.refresh_spins == spin_id {
                    view.refreshing = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    #[allow(clippy::too_many_arguments)]
    fn title_icon_button(
        &self,
        id: &'static str,
        icon_path: &'static str,
        icon_size: f32,
        active: bool,
        danger: bool,
        rotate_rad: f32,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let hover_target = if self.is_hovered(id) { 1.0_f32 } else { 0.0_f32 };
        let press_target = if self.is_pressed(id) { 1.0_f32 } else { 0.0_f32 };
        let spr_hover = ElementId::Name(SharedString::from(format!("{id}-hover")));
        let spr_press = ElementId::Name(SharedString::from(format!("{id}-press")));
        let spr_rot = ElementId::Name(SharedString::from(format!("{id}-rot")));
        let spr_active = ElementId::Name(SharedString::from(format!("{id}-active")));
        let active_target = if active { 1.0_f32 } else { 0.0_f32 };

        div()
            .id(ElementId::Name(SharedString::new_static(id)))
            .flex()
            .items_center()
            .justify_center()
            .w(px(26.0))
            .h(px(26.0))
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
                div().with_spring(
                    spr_active,
                    SpringAnimation::new(BUTTON_SPRING).to(active_target),
                    move |active_wrap, raw_a| {
                        let a = raw_a.clamp(0.0, 1.0);
                        active_wrap.child(
                            div().with_spring(
                                spr_hover,
                                SpringAnimation::new(BUTTON_SPRING).to(hover_target),
                                move |hover_wrap, raw_h| {
                                    let h = raw_h.clamp(0.0, 1.0);
                                    hover_wrap.child(
                                        div().with_spring(
                                            spr_press,
                                            SpringAnimation::new(PRESS_SPRING).to(press_target),
                                            move |btn, raw_p| {
                                                let p = raw_p.clamp(0.0, 1.0);
                                                let size_px = lerp_clamped(26.0, 22.5, p);

                                                let bg = if danger {
                                                    lerp_rgba(
                                                        theme::white_alpha(0x00),
                                                        theme::danger_red(),
                                                        h,
                                                    )
                                                } else {
                                                    let inactive_bg = lerp_rgba(
                                                        theme::white_alpha(0x00),
                                                        theme::white_alpha(0x1C),
                                                        h,
                                                    );
                                                    let active_bg = lerp_rgba(
                                                        theme::neon_alpha(0x1A),
                                                        theme::neon_alpha(0x33),
                                                        h,
                                                    );
                                                    lerp_rgba(inactive_bg, active_bg, a)
                                                };

                                                let icon_color = if danger {
                                                    lerp_rgba(theme::text_subtle(), theme::white(), h)
                                                } else {
                                                    let inactive_fg = lerp_rgba(
                                                        theme::text_subtle(),
                                                        theme::white(),
                                                        h,
                                                    );
                                                    lerp_rgba(inactive_fg, theme::neon(), a)
                                                };

                                                let mut btn = btn
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .w(px(size_px))
                                                    .h(px(size_px))
                                                    .rounded(px(lerp_clamped(6.0, 7.0, p)))
                                                    .bg(bg);

                                                if danger && h > 0.04 {
                                                    btn = btn.shadow(vec![motion::danger_glow(
                                                        0.45 * h,
                                                        lerp_clamped(2.0, 10.0, h),
                                                    )]);
                                                } else if !danger && a * 0.8 + h * 0.4 > 0.08 && a > 0.05 {
                                                    btn = btn.shadow(vec![motion::neon_glow(
                                                        0.28 * a + 0.16 * a * h,
                                                        lerp_clamped(4.0, 10.0, (a + h) * 0.5),
                                                        0.0,
                                                    )]);
                                                }

                                                btn.child(
                                                    div().flex().items_center().justify_center().with_spring(
                                                        spr_rot,
                                                        SpringAnimation::new(BUTTON_SPRING).to(rotate_rad),
                                                        move |rot_wrap, angle| {
                                                            rot_wrap.child(
                                                                svg()
                                                                    .path(icon_path)
                                                                    .w(px(icon_size))
                                                                    .h(px(icon_size))
                                                                    .text_color(icon_color)
                                                                    .with_transformation(
                                                                        Transformation::rotate(
                                                                            Radians(angle),
                                                                        ),
                                                                    ),
                                                            )
                                                        },
                                                    ),
                                                )
                                            },
                                        ),
                                    )
                                },
                            ),
                        )
                    },
                ),
            )
    }

    fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let always_on_top = self.snapshot.config.always_on_top;
        let compact_mode = self.snapshot.config.compact_mode;
        let settings_open = self.view == ViewMode::Settings;
        let logo = self.logo.clone();

        let dot_glow = vec![BoxShadow {
            color: hsla(144.0 / 360.0, 1.0, 0.5, 0.85),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(6.0),
            spread_radius: px(0.0),
            inset: false,
        }];

        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .h(px(48.0))
            .px(px(10.0))
            .gap(px(8.0))
            .border_b_1()
            .border_color(theme::border_header())
            .rounded_t(px(19.0))
            .child(
                div()
                    .id("drag-region")
                    .flex()
                    .flex_1()
                    .h_full()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(4.0))
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                        window.start_window_move();
                    })
                    .when_some(logo, |el, image| {
                        el.child(img(ImageSource::Render(image)).w(px(20.0)).h(px(20.0)))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .font_family("Nasalization")
                            .text_size(px(11.0))
                            .text_color(theme::neon())
                            .child("RYZ DIMMER")
                            .child(
                                div()
                                    .w(px(6.0))
                                    .h(px(6.0))
                                    .rounded_full()
                                    .bg(theme::neon())
                                    .shadow(dot_glow),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .when(!compact_mode, |row| {
                        row.child(self.title_icon_button(
                            "btn-pin",
                            if always_on_top {
                                "icons/pin.svg"
                            } else {
                                "icons/pin-off.svg"
                            },
                            12.0,
                            always_on_top,
                            false,
                            if always_on_top { 0.0 } else { -0.35 },
                            |this, window, cx| {
                                this.toggle_topmost(window, cx);
                            },
                            cx,
                        ))
                        .child(self.title_icon_button(
                            "btn-settings",
                            "icons/settings.svg",
                            14.0,
                            settings_open,
                            false,
                            if settings_open { FRAC_PI_2 } else { 0.0 },
                            |this, _window, cx| {
                                this.view = if this.view == ViewMode::Settings {
                                    ViewMode::Displays
                                } else {
                                    ViewMode::Settings
                                };
                                this.view_gen = this.view_gen.wrapping_add(1);
                                cx.notify();
                            },
                            cx,
                        ))
                    })
                    .child({
                        let hovered = self.is_hovered("btn-compact");
                        let pressed = self.is_pressed("btn-compact");
                        let icon_path = if compact_mode {
                            "icons/maximize.svg"
                        } else {
                            "icons/minimize.svg"
                        };
                        let label = if compact_mode { "Full" } else { "Compact" };
                        div()
                            .id("btn-compact")
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(24.0))
                            .mx(px(2.0))
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                                this.set_hovered("btn-compact", *hovered, cx);
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _window, cx| {
                                    this.set_pressed("btn-compact", true, cx);
                                }),
                            )
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(|this, _, _window, cx| {
                                    this.set_pressed("btn-compact", false, cx);
                                }),
                            )
                            .on_mouse_up_out(
                                MouseButton::Left,
                                cx.listener(|this, _, _window, cx| {
                                    this.set_pressed("btn-compact", false, cx);
                                }),
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_compact_mode(window, cx);
                            }))
                            .child(
                                div().with_spring(
                                    "btn-compact-hover",
                                    SpringAnimation::new(BUTTON_SPRING)
                                        .to(if hovered { 1.0_f32 } else { 0.0_f32 }),
                                    move |hw, raw_h| {
                                        let h = raw_h.clamp(0.0, 1.0);
                                        hw.child(
                                            div().with_spring(
                                                "btn-compact-press",
                                                SpringAnimation::new(PRESS_SPRING)
                                                    .to(if pressed { 1.0_f32 } else { 0.0_f32 }),
                                                move |btn, raw_p| {
                                                    let p = raw_p.clamp(0.0, 1.0);
                                                    let fg = lerp_rgba(
                                                        theme::text_light(),
                                                        theme::neon(),
                                                        h,
                                                    );
                                                    let bg = lerp_rgba(
                                                        theme::white_alpha(0x0A),
                                                        theme::neon_alpha(0x1F),
                                                        h,
                                                    );
                                                    let border = lerp_rgba(
                                                        theme::border_subtle(),
                                                        theme::neon_alpha(0x80),
                                                        h,
                                                    );
                                                    let mut btn = btn
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .gap(px(4.0))
                                                        .h(px(lerp_clamped(22.0, 20.0, p)))
                                                        .px(px(lerp_clamped(7.0, 6.0, p)))
                                                        .rounded(px(6.0))
                                                        .border_1()
                                                        .border_color(border)
                                                        .bg(bg)
                                                        .text_size(px(9.5))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(fg);
                                                    if h > 0.05 {
                                                        btn = btn.shadow(vec![motion::neon_glow(
                                                            0.20 * h,
                                                            lerp_clamped(2.0, 9.0, h),
                                                            0.0,
                                                        )]);
                                                    }
                                                    btn.child(
                                                        svg()
                                                            .path(icon_path)
                                                            .w(px(11.0))
                                                            .h(px(11.0))
                                                            .flex_shrink_0()
                                                            .text_color(fg),
                                                    )
                                                    .child(label)
                                                },
                                            ),
                                        )
                                    },
                                ),
                            )
                    })
                    .child(self.title_icon_button(
                        "btn-minimize",
                        "icons/minus.svg",
                        14.0,
                        false,
                        false,
                        0.0,
                        |_this, window, _cx| {
                            window.minimize_window();
                        },
                        cx,
                    ))
                    .child(self.title_icon_button(
                        "btn-close",
                        "icons/x.svg",
                        14.0,
                        false,
                        true,
                        0.0,
                        |this, window, cx| {
                            if let Some(hwnd) = win32_window::hwnd_from_window(window) {
                                if let Some((x, y)) = win32_window::outer_position(hwnd) {
                                    this.controller.store_window_position(x, y);
                                }
                            }
                            this.controller.save_now();
                            this.controller.overlay.set_dashboard(0);
                            let minimize_to_tray = this.controller.config().minimize_to_tray;
                            if cx.has_global::<WindowRegistry>() {
                                let reg = cx.global_mut::<WindowRegistry>();
                                reg.dashboard = None;
                                reg.dashboard_hwnd = None;
                            }
                            window.remove_window();
                            if !minimize_to_tray {
                                cx.quit();
                            }
                        },
                        cx,
                    )),
            )
    }

    fn render_monitor_preview(
        &self,
        monitor_name: &str,
        dim: i32,
        tint_hex: &str,
    ) -> impl IntoElement + use<> {
        let target_alpha = ((dim as f32 / 100.0) * 0.92).clamp(0.0, 0.92);
        let preview = self.previews.get(monitor_name).cloned();
        let has_live = preview.is_some();
        let tint_owned = tint_hex.to_string();
        let spr_id = ElementId::Name(SharedString::from(format!("preview-dim-{monitor_name}")));

        div()
            .relative()
            .w(px(160.0))
            .h(px(80.0))
            .mx_auto()
            .with_spring(
                spr_id,
                SpringAnimation::new(SLIDER_SPRING).to(target_alpha),
                move |box_el, raw_alpha| {
                    let alpha = raw_alpha.clamp(0.0, 0.92);
                    let border_t = (alpha / 0.12).clamp(0.0, 1.0);
                    box_el
                        .overflow_hidden()
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(lerp_rgba(
                            theme::border_subtle(),
                            theme::neon_alpha(0x73),
                            border_t,
                        ))
                        .bg(theme::bg_preview())
                        .child(
                            // Stylized wallpaper fallback when no live capture has arrived yet.
                            div()
                                .absolute()
                                .inset_0()
                                .bg(rgb(0x0A1018))
                                .child(
                                    div()
                                        .absolute()
                                        .left(px(10.0))
                                        .top(px(10.0))
                                        .w(px(44.0))
                                        .h(px(16.0))
                                        .rounded(px(2.0))
                                        .bg(theme::neon_alpha(0xD8)),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .right(px(10.0))
                                        .top(px(8.0))
                                        .w(px(64.0))
                                        .h(px(28.0))
                                        .rounded(px(2.0))
                                        .border_1()
                                        .border_color(theme::white_alpha(0x1A))
                                        .bg(theme::white_alpha(0x0F)),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .left(px(10.0))
                                        .top(px(38.0))
                                        .w(px(48.0))
                                        .h(px(3.0))
                                        .rounded_full()
                                        .bg(theme::white_alpha(0x26)),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .left(px(10.0))
                                        .top(px(45.0))
                                        .w(px(32.0))
                                        .h(px(3.0))
                                        .rounded_full()
                                        .bg(theme::white_alpha(0x1A)),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .bottom_0()
                                        .left_0()
                                        .right_0()
                                        .h(px(6.0))
                                        .bg(gpui::rgba(0x000000B3)),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .bottom(px(1.5))
                                        .left(px(8.0))
                                        .w(px(20.0))
                                        .h(px(2.0))
                                        .rounded_full()
                                        .bg(theme::neon_alpha(0x80)),
                                ),
                        )
                        .when_some(preview, |el, image| {
                            el.child(
                                img(ImageSource::Render(image))
                                    .absolute()
                                    .inset_0()
                                    .w_full()
                                    .h_full()
                                    .object_fit(gpui::ObjectFit::Cover),
                            )
                        })
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .bg(theme::hex_rgba(&tint_owned, alpha)),
                        )
                        .child(
                            div()
                                .absolute()
                                .bottom(px(4.0))
                                .right(px(6.0))
                                .text_size(px(7.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::white_alpha(0x40))
                                .child(if has_live { "LIVE" } else { "PREVIEW" }),
                        )
                },
            )
    }

    fn render_monitor_card(
        &self,
        monitor: &MonitorInfo,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let max_limit = self.snapshot.config.max_dim_limit;
        let dim = self
            .snapshot
            .config
            .monitors
            .get(&monitor.name)
            .copied()
            .unwrap_or(0)
            .min(max_limit);
        let active = dim > 0;
        let tint_hex = &self.snapshot.config.overlay_color;

        let mut presets: Vec<i32> = [0, 25, 50, 75, max_limit]
            .into_iter()
            .filter(|&p| p <= max_limit)
            .collect();
        presets.sort_unstable();
        presets.dedup();

        let slider = self.monitor_sliders.get(&monitor.name).cloned();

        let card_id = SharedString::from(format!("card-{}", monitor.name));
        let card_hover_id = card_id.clone();
        let card_spr_id = ElementId::Name(SharedString::from(format!("card-spr-{}", monitor.name)));
        let card_hovered = self.is_hovered(card_id.as_ref());
        let monitor_name = monitor.name.clone();
        let preview_el = self.render_monitor_preview(&monitor.name, dim, tint_hex);

        let preset_els: Vec<_> = presets
            .into_iter()
            .map(|preset| {
                let selected = dim == preset;
                let label = if preset == 0 {
                    "OFF".to_string()
                } else if preset == max_limit && preset != 75 {
                    "MAX".to_string()
                } else {
                    format!("{preset}%")
                };
                let name = monitor_name.clone();
                let pid = SharedString::from(format!("preset-{name}-{preset}"));
                let pid_hover = pid.clone();
                let pid_down = pid.clone();
                let pid_up = pid.clone();
                let pid_out = pid.clone();
                let spr_sel = ElementId::Name(SharedString::from(format!("{pid}-sel")));
                let spr_hov = ElementId::Name(SharedString::from(format!("{pid}-hov")));
                let spr_prs = ElementId::Name(SharedString::from(format!("{pid}-prs")));
                let sel_target = if selected { 1.0_f32 } else { 0.0_f32 };
                let hov_target = if self.is_hovered(pid.as_ref()) {
                    1.0_f32
                } else {
                    0.0_f32
                };
                let prs_target = if self.is_pressed(pid.as_ref()) {
                    1.0_f32
                } else {
                    0.0_f32
                };

                div()
                    .id(pid)
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .h(px(18.0))
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(cx.listener(move |this, hovered: &bool, _window, cx| {
                        this.set_hovered(pid_hover.clone(), *hovered, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _window, cx| {
                            this.set_pressed(pid_down.clone(), true, cx);
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |this, _, _window, cx| {
                            this.set_pressed(pid_up.clone(), false, cx);
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(move |this, _, _window, cx| {
                            this.set_pressed(pid_out.clone(), false, cx);
                        }),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.controller.set_monitor_dim(&name, preset);
                        this.sync_from_controller(window, cx);
                    }))
                    .child(
                        div().size_full().with_spring(
                            spr_sel,
                            SpringAnimation::new(BUTTON_SPRING).to(sel_target),
                            move |sel_wrap, raw_s| {
                                let s = raw_s.clamp(0.0, 1.0);
                                sel_wrap.flex().items_center().justify_center().child(
                                    div().size_full().with_spring(
                                        spr_hov,
                                        SpringAnimation::new(BUTTON_SPRING).to(hov_target),
                                        move |hov_wrap, raw_h| {
                                            let h = raw_h.clamp(0.0, 1.0);
                                            hov_wrap.flex().items_center().justify_center().child(
                                                div().with_spring(
                                                    spr_prs,
                                                    SpringAnimation::new(PRESS_SPRING)
                                                        .to(prs_target),
                                                    move |pill, raw_p| {
                                                        let p = raw_p.clamp(0.0, 1.0);
                                                        let idle_border = lerp_rgba(
                                                            theme::border_subtle(),
                                                            theme::neon_alpha(0x88),
                                                            h,
                                                        );
                                                        let border_col = lerp_rgba(
                                                            idle_border,
                                                            theme::neon(),
                                                            s,
                                                        );
                                                        let idle_bg = lerp_rgba(
                                                            theme::bg_surface_alt(),
                                                            theme::neon_alpha(0x16),
                                                            h,
                                                        );
                                                        let bg = lerp_rgba(
                                                            lerp_rgba(idle_bg, theme::neon(), s),
                                                            theme::neon_hover(),
                                                            p * s * 0.5,
                                                        );
                                                        let idle_fg = lerp_rgba(
                                                            theme::text_muted(),
                                                            theme::neon(),
                                                            h,
                                                        );
                                                        let fg = lerp_rgba(
                                                            idle_fg,
                                                            theme::bg_black(),
                                                            s,
                                                        );

                                                        let mut pill = pill
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .w_full()
                                                            .h(px(lerp_clamped(18.0, 15.5, p)))
                                                            .rounded(px(4.0))
                                                            .border_1()
                                                            .border_color(border_col)
                                                            .bg(bg)
                                                            .text_size(px(7.5))
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(fg);
                                                        if s > 0.05 || h > 0.2 {
                                                            let ga = 0.30 * s + 0.14 * h * (1.0 - s);
                                                            pill = pill.shadow(vec![
                                                                motion::neon_glow(
                                                                    ga,
                                                                    lerp_clamped(
                                                                        3.0,
                                                                        8.0,
                                                                        (s + h * 0.5).clamp(0.0, 1.0),
                                                                    ),
                                                                    0.0,
                                                                ),
                                                            ]);
                                                        }
                                                        pill.child(label)
                                                    },
                                                ),
                                            )
                                        },
                                    ),
                                )
                            },
                        ),
                    )
            })
            .collect();

        let monitor_index = monitor.index;
        let is_primary = monitor.is_primary;
        let model_name = monitor.model_name.clone();
        let meta_line = format!(
            "{} × {} @ {}Hz · ({}, {})",
            monitor.width, monitor.height, monitor.refresh_rate, monitor.x, monitor.y
        );

        div()
            .id(card_id)
            .flex_shrink_0()
            .w(px(245.0))
            .h(px(250.0))
            .on_hover(cx.listener(move |this, hovered: &bool, _window, cx| {
                this.set_hovered(card_hover_id.clone(), *hovered, cx);
            }))
            .child(
                div().size_full().with_spring(
                    card_spr_id,
                    SpringAnimation::new(CARD_SPRING).to(if card_hovered { 1.0_f32 } else { 0.0_f32 }),
                    move |card, raw_h| {
                        let h = raw_h.clamp(0.0, 1.0);
                        let mut card = card
                            .flex()
                            .flex_col()
                            .size_full()
                            .p(px(12.0))
                            .rounded(px(18.0))
                            .bg(lerp_rgba(theme::bg_card(), rgb(0x070B09), h * 0.65))
                            .border_1()
                            .border_color(lerp_rgba(
                                theme::border_main(),
                                theme::neon_alpha(0x99),
                                h,
                            ));
                        if h > 0.03 {
                            card = card.shadow(vec![motion::neon_glow(
                                0.16 * h,
                                lerp_clamped(0.0, 14.0, h),
                                0.0,
                            )]);
                        }

                        card.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::EXTRA_BOLD)
                                        .text_color(theme::white())
                                        .child(format!("Display {monitor_index}")),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .px(px(6.0))
                                                .py(px(1.5))
                                                .rounded(px(5.0))
                                                .border_1()
                                                .border_color(if is_primary {
                                                    theme::neon_alpha(0x66)
                                                } else {
                                                    theme::border_main()
                                                })
                                                .bg(if is_primary {
                                                    theme::neon_alpha(0x1F)
                                                } else {
                                                    theme::bg_surface_alt()
                                                })
                                                .text_size(px(7.5))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(if is_primary {
                                                    theme::neon()
                                                } else {
                                                    theme::text_muted()
                                                })
                                                .child(if is_primary { "PRIMARY" } else { "DISPLAY" }),
                                        )
                                        .child(
                                            svg()
                                                .path("icons/monitor.svg")
                                                .w(px(12.0))
                                                .h(px(12.0))
                                                .text_color(if active {
                                                    theme::neon()
                                                } else {
                                                    theme::text_dim()
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .mt(px(3.0))
                                .truncate()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::neon())
                                .child(model_name),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(9.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text_muted())
                                .child(meta_line),
                        )
                        .child(div().mt(px(10.0)).child(preview_el))
                        .child(
                            div()
                                .mt_auto()
                                .flex()
                                .items_end()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_baseline()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(26.0))
                                                .line_height(px(26.0))
                                                .font_weight(FontWeight::EXTRA_BOLD)
                                                .text_color(if active {
                                                    theme::neon()
                                                } else {
                                                    theme::text_muted()
                                                })
                                                .child(format!("{dim}")),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(theme::text_muted())
                                                .child("%"),
                                        ),
                                )
                                .child(
                                    div()
                                        .pb(px(2.0))
                                        .text_size(px(7.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if active {
                                            theme::neon_alpha(0xB3)
                                        } else {
                                            theme::text_dim()
                                        })
                                        .child(if active { "DIMMED" } else { "FULL BRIGHT" }),
                                ),
                        )
                        .when_some(slider, |el, slider| el.child(div().mt(px(2.0)).child(slider)))
                        .child(div().mt(px(6.0)).flex().gap(px(4.0)).children(preset_els))
                    },
                ),
            )
    }

    fn render_displays_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.snapshot.monitors.len();
        let max_limit = self.snapshot.config.max_dim_limit;
        let master = self.snapshot.config.master_dimmer.min(max_limit);

        let refresh_hovered = self.refreshing || self.is_hovered("btn-refresh");
        let refresh_pressed = self.is_pressed("btn-refresh");
        let refresh_angle = self.refresh_spins as f32 * TAU;

        let scan_hovered = self.is_hovered("btn-scan-empty");
        let scan_pressed = self.is_pressed("btn-scan-empty");
        let view_anim_id = SharedString::from(format!("view-displays-{}", self.view_gen));

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(16.0))
            .pt(px(12.0))
            .pb(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::EXTRA_BOLD)
                                    .text_color(theme::white())
                                    .child("Connected Monitors"),
                            )
                            .child(
                                div()
                                    .px(px(6.0))
                                    .py(px(1.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(theme::neon_alpha(0x4D))
                                    .bg(theme::neon_alpha(0x1A))
                                    .text_size(px(8.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::neon())
                                    .child(format!("{count}")),
                            ),
                    )
                    .child(
                        div()
                            .id("btn-refresh")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(24.0))
                            .h(px(24.0))
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                                this.set_hovered("btn-refresh", *hovered, cx);
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _window, cx| {
                                    this.set_pressed("btn-refresh", true, cx);
                                }),
                            )
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(|this, _, _window, cx| {
                                    this.set_pressed("btn-refresh", false, cx);
                                }),
                            )
                            .on_mouse_up_out(
                                MouseButton::Left,
                                cx.listener(|this, _, _window, cx| {
                                    this.set_pressed("btn-refresh", false, cx);
                                }),
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.refresh_monitors(window, cx);
                            }))
                            .child(
                                div().with_spring(
                                    "btn-refresh-hover",
                                    SpringAnimation::new(BUTTON_SPRING)
                                        .to(if refresh_hovered { 1.0_f32 } else { 0.0_f32 }),
                                    move |hw, raw_h| {
                                        let h = raw_h.clamp(0.0, 1.0);
                                        hw.child(
                                            div().with_spring(
                                                "btn-refresh-press",
                                                SpringAnimation::new(PRESS_SPRING).to(
                                                    if refresh_pressed { 1.0_f32 } else { 0.0_f32 },
                                                ),
                                                move |btn, raw_p| {
                                                    let p = raw_p.clamp(0.0, 1.0);
                                                    let sz = lerp_clamped(24.0, 21.0, p);
                                                    let mut btn = btn
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .w(px(sz))
                                                        .h(px(sz))
                                                        .rounded(px(6.0))
                                                        .bg(lerp_rgba(
                                                            theme::white_alpha(0x00),
                                                            theme::white_alpha(0x12),
                                                            h,
                                                        ));
                                                    if h > 0.08 {
                                                        btn = btn.shadow(vec![motion::neon_glow(
                                                            0.18 * h,
                                                            lerp_clamped(2.0, 8.0, h),
                                                            0.0,
                                                        )]);
                                                    }
                                                    btn.child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .with_spring(
                                                                "btn-refresh-spin",
                                                                SpringAnimation::new(SPIN_SPRING)
                                                                    .to(refresh_angle),
                                                                move |spin, angle| {
                                                                    spin.child(
                                                                        svg()
                                                                            .path(
                                                                                "icons/refresh.svg",
                                                                            )
                                                                            .w(px(12.0))
                                                                            .h(px(12.0))
                                                                            .text_color(lerp_rgba(
                                                                                theme::text_muted(),
                                                                                theme::neon(),
                                                                                h,
                                                                            ))
                                                                            .with_transformation(
                                                                                Transformation::rotate(
                                                                                    Radians(angle),
                                                                                ),
                                                                            ),
                                                                    )
                                                                },
                                                            ),
                                                    )
                                                },
                                            ),
                                        )
                                    },
                                ),
                            ),
                    ),
            )
            .child(if count == 0 {
                div()
                    .mt(px(8.0))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .rounded(px(18.0))
                    .border_1()
                    .border_dashed()
                    .border_color(theme::white_alpha(0x1A))
                    .p(px(24.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text_light())
                            .child("No displays detected"),
                    )
                    .child(
                        div()
                            .mt(px(4.0))
                            .text_size(px(9.5))
                            .text_color(theme::text_muted())
                            .child("Connect a monitor and rescan."),
                    )
                    .child(
                        div()
                            .id("btn-scan-empty")
                            .mt(px(12.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(28.0))
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                                this.set_hovered("btn-scan-empty", *hovered, cx);
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _window, cx| {
                                    this.set_pressed("btn-scan-empty", true, cx);
                                }),
                            )
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(|this, _, _window, cx| {
                                    this.set_pressed("btn-scan-empty", false, cx);
                                }),
                            )
                            .on_mouse_up_out(
                                MouseButton::Left,
                                cx.listener(|this, _, _window, cx| {
                                    this.set_pressed("btn-scan-empty", false, cx);
                                }),
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.refresh_monitors(window, cx);
                            }))
                            .child(
                                div().with_spring(
                                    "btn-scan-hover",
                                    SpringAnimation::new(BUTTON_SPRING)
                                        .to(if scan_hovered { 1.0_f32 } else { 0.0_f32 }),
                                    move |hw, raw_h| {
                                        let h = raw_h.clamp(0.0, 1.0);
                                        hw.child(
                                            div().with_spring(
                                                "btn-scan-press",
                                                SpringAnimation::new(PRESS_SPRING).to(
                                                    if scan_pressed { 1.0_f32 } else { 0.0_f32 },
                                                ),
                                                move |btn, raw_p| {
                                                    let p = raw_p.clamp(0.0, 1.0);
                                                    btn.px(px(lerp_clamped(12.0, 14.5, h) - 1.5 * p))
                                                        .h(px(lerp_clamped(28.0, 25.0, p)))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .rounded(px(8.0))
                                                        .bg(lerp_rgba(
                                                            theme::neon(),
                                                            theme::neon_hover(),
                                                            (h * 0.65 + p * 0.35).clamp(0.0, 1.0),
                                                        ))
                                                        .text_size(px(10.0))
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(theme::bg_black())
                                                        .shadow(vec![motion::neon_glow(
                                                            lerp_clamped(0.22, 0.55, h),
                                                            lerp_clamped(6.0, 14.0, h),
                                                            0.0,
                                                        )])
                                                        .child("Scan displays")
                                                },
                                            ),
                                        )
                                    },
                                ),
                            ),
                    )
                    .into_any_element()
            } else {
                let mut cards = Vec::with_capacity(self.snapshot.monitors.len());
                for monitor in &self.snapshot.monitors {
                    cards.push(self.render_monitor_card(monitor, cx));
                }
                div()
                    .id("cards-scroll")
                    .mt(px(8.0))
                    .flex()
                    .flex_1()
                    .items_start()
                    .gap(px(14.0))
                    .overflow_x_scroll()
                    .children(cards)
                    .into_any_element()
            })
            .child(
                div()
                    .mt(px(8.0))
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .h(px(44.0))
                    .px(px(14.0))
                    .gap(px(10.0))
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(theme::border_main())
                    .bg(theme::bg_card())
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .text_color(theme::neon())
                            .child("Master Control:"),
                    )
                    .child(
                        div()
                            .w(px(34.0))
                            .flex_shrink_0()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .text_color(theme::neon())
                            .child(format!("{master}%")),
                    )
                    .child(div().flex_1().min_w_0().child(self.master_slider.clone())),
            )
            .with_animation(
                view_anim_id,
                Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
                |el, t| el.opacity(t).mt(px(8.0 * (1.0 - t))),
            )
    }

    fn render_setting_row(
        &self,
        id: &'static str,
        label: &'static str,
        checked: bool,
        on_toggle: impl Fn(bool, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let hovered = self.is_hovered(id);
        let pressed = self.is_pressed(id);
        let row_id = SharedString::from(format!("row-{id}"));
        let row_spr = ElementId::Name(SharedString::from(format!("row-spr-{id}")));
        let switch_el = render_switch(
            id,
            checked,
            hovered,
            pressed,
            cx.listener(move |this, is_hovered: &bool, _window, cx| {
                this.set_hovered(id, *is_hovered, cx);
            }),
            cx.listener(move |this, is_pressed: &bool, _window, cx| {
                this.set_pressed(id, *is_pressed, cx);
            }),
            on_toggle,
        );

        div()
            .id(row_id)
            .rounded(px(8.0))
            .with_spring(
                row_spr,
                SpringAnimation::new(BUTTON_SPRING).to(if hovered { 1.0_f32 } else { 0.0_f32 }),
                move |row, raw_h| {
                    let h = raw_h.clamp(0.0, 1.0);
                    row.flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .px(px(4.0))
                        .py(px(5.5))
                        .bg(lerp_rgba(
                            theme::white_alpha(0x00),
                            theme::white_alpha(0x06),
                            h,
                        ))
                        .child(
                            div()
                                .min_w_0()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(lerp_rgba(theme::text_light(), theme::white(), h))
                                .child(label),
                        )
                        .child(switch_el)
                },
            )
    }

    fn render_settings_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg = &self.snapshot.config;
        let autostart = self.snapshot.autostart;
        let cap = cfg.max_dim_limit;
        let version = self.snapshot.version.clone();

        let c_auto = Arc::clone(&self.controller);
        let c_tray = Arc::clone(&self.controller);
        let c_start = Arc::clone(&self.controller);
        let c_top = Arc::clone(&self.controller);
        let c_compact = Arc::clone(&self.controller);

        let reset_hovered = self.is_hovered("btn-reset-dims");
        let reset_pressed = self.is_pressed("btn-reset-dims");
        let reset_angle = -(self.reset_spins as f32) * TAU;
        let author_hovered = self.is_hovered("link-author");
        let github_hovered = self.is_hovered("link-github");
        let view_anim_id = SharedString::from(format!("view-settings-{}", self.view_gen));

        let tint_els: Vec<_> = TINTS
            .iter()
            .map(|tint| {
                let selected = cfg.overlay_color.eq_ignore_ascii_case(tint.hex);
                let hex = tint.hex;
                let tid = SharedString::from(format!("tint-{}", tint.label));
                let tid_hov = tid.clone();
                let tid_down = tid.clone();
                let tid_up = tid.clone();
                let tid_out = tid.clone();
                let spr_sel = ElementId::Name(SharedString::from(format!("{tid}-sel")));
                let spr_hov = ElementId::Name(SharedString::from(format!("{tid}-hov")));
                let spr_prs = ElementId::Name(SharedString::from(format!("{tid}-prs")));
                let sel_target = if selected { 1.0_f32 } else { 0.0_f32 };
                let hov_target = if self.is_hovered(tid.as_ref()) {
                    1.0_f32
                } else {
                    0.0_f32
                };
                let prs_target = if self.is_pressed(tid.as_ref()) {
                    1.0_f32
                } else {
                    0.0_f32
                };
                let label = tint.label;
                let swatch_color = theme::hex_rgba(tint.hex, 1.0);

                div()
                    .id(tid)
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .h(px(38.0))
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(cx.listener(move |this, hovered: &bool, _window, cx| {
                        this.set_hovered(tid_hov.clone(), *hovered, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _window, cx| {
                            this.set_pressed(tid_down.clone(), true, cx);
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |this, _, _window, cx| {
                            this.set_pressed(tid_up.clone(), false, cx);
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(move |this, _, _window, cx| {
                            this.set_pressed(tid_out.clone(), false, cx);
                        }),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.controller.set_overlay_color(hex);
                        this.sync_from_controller(window, cx);
                    }))
                    .child(
                        div().size_full().with_spring(
                            spr_sel,
                            SpringAnimation::new(CARD_SPRING).to(sel_target),
                            move |sw, raw_s| {
                                let s = raw_s.clamp(0.0, 1.0);
                                sw.flex().items_center().justify_center().child(
                                    div().size_full().with_spring(
                                        spr_hov,
                                        SpringAnimation::new(BUTTON_SPRING).to(hov_target),
                                        move |hw, raw_h| {
                                            let h = raw_h.clamp(0.0, 1.0);
                                            hw.flex().items_center().justify_center().child(
                                                div().with_spring(
                                                    spr_prs,
                                                    SpringAnimation::new(PRESS_SPRING)
                                                        .to(prs_target),
                                                    move |card, raw_p| {
                                                        let p = raw_p.clamp(0.0, 1.0);
                                                        let idle_border = lerp_rgba(
                                                            theme::white_alpha(0x14),
                                                            theme::white_alpha(0x40),
                                                            h,
                                                        );
                                                        let border_col = lerp_rgba(
                                                            idle_border,
                                                            theme::neon_alpha(0x99),
                                                            s,
                                                        );
                                                        let idle_bg = lerp_rgba(
                                                            theme::white_alpha(0x05),
                                                            theme::white_alpha(0x0D),
                                                            h,
                                                        );
                                                        let bg = lerp_rgba(
                                                            idle_bg,
                                                            theme::neon_alpha(0x1C),
                                                            s,
                                                        );
                                                        let dot_sz = lerp_clamped(
                                                            12.0,
                                                            14.5,
                                                            (s * 0.65 + h * 0.35 - p * 0.4)
                                                                .clamp(0.0, 1.0),
                                                        );
                                                        let label_fg = lerp_rgba(
                                                            lerp_rgba(
                                                                theme::text_muted(),
                                                                theme::text_light(),
                                                                h,
                                                            ),
                                                            theme::neon(),
                                                            s,
                                                        );

                                                        let mut card = card
                                                            .flex()
                                                            .flex_col()
                                                            .w_full()
                                                            .items_center()
                                                            .justify_center()
                                                            .h(px(lerp_clamped(38.0, 34.0, p)))
                                                            .gap(px(3.0))
                                                            .rounded(px(8.0))
                                                            .border_1()
                                                            .border_color(border_col)
                                                            .bg(bg);
                                                        if s > 0.05 {
                                                            card = card.shadow(vec![
                                                                motion::neon_glow(
                                                                    0.20 * s,
                                                                    lerp_clamped(2.0, 9.0, s),
                                                                    0.0,
                                                                ),
                                                            ]);
                                                        }

                                                        card.child(
                                                            div()
                                                                .w(px(dot_sz))
                                                                .h(px(dot_sz))
                                                                .rounded_full()
                                                                .border_1()
                                                                .border_color(theme::white_alpha(
                                                                    0x40,
                                                                ))
                                                                .bg(swatch_color),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(7.0))
                                                                .font_weight(FontWeight::BOLD)
                                                                .text_color(label_fg)
                                                                .child(label),
                                                        )
                                                    },
                                                ),
                                            )
                                        },
                                    ),
                                )
                            },
                        ),
                    )
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(16.0))
            .pt(px(10.0))
            .pb(px(4.0))
            .child(
                div()
                    .flex_shrink_0()
                    .child(
                        div()
                            .text_size(px(17.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::white())
                            .child("Application Settings"),
                    )
                    .child(
                        div()
                            .text_size(px(9.5))
                            .text_color(theme::text_muted())
                            .child("Startup, tray behaviour and dimming safety."),
                    ),
            )
            .child(
                div()
                    .mt(px(8.0))
                    .flex_shrink_0()
                    .rounded(px(18.0))
                    .border_1()
                    .border_color(theme::border_main())
                    .bg(theme::bg_card())
                    .px(px(10.0))
                    .py(px(4.0))
                    .child(self.render_setting_row(
                        "sw-autostart",
                        "Run RYZ Dimmer automatically when Windows starts",
                        autostart,
                        move |next, _, _| {
                            c_auto.set_autostart(next);
                        },
                        cx,
                    ))
                    .child(div().mx(px(4.0)).h(px(1.0)).bg(theme::divider()))
                    .child(self.render_setting_row(
                        "sw-tray",
                        "Minimize to system tray when closing window",
                        cfg.minimize_to_tray,
                        move |next, _, _| {
                            c_tray.set_flag("minimize_to_tray", next, None);
                        },
                        cx,
                    ))
                    .child(div().mx(px(4.0)).h(px(1.0)).bg(theme::divider()))
                    .child(self.render_setting_row(
                        "sw-start-min",
                        "Minimize to tray on startup",
                        cfg.start_minimized,
                        move |next, _, _| {
                            c_start.set_flag("start_minimized", next, None);
                        },
                        cx,
                    ))
                    .child(div().mx(px(4.0)).h(px(1.0)).bg(theme::divider()))
                    .child(self.render_setting_row(
                        "sw-topmost",
                        "Keep the dashboard always on top",
                        cfg.always_on_top,
                        move |next, window, _| {
                            let hwnd = win32_window::hwnd_from_window(window);
                            c_top.set_always_on_top(next, hwnd);
                        },
                        cx,
                    ))
                    .child(div().mx(px(4.0)).h(px(1.0)).bg(theme::divider()))
                    .child(self.render_setting_row(
                        "sw-compact",
                        "Use compact mode (slim slider card)",
                        cfg.compact_mode,
                        move |next, _, _| {
                            c_compact.set_flag("compact_mode", next, None);
                        },
                        cx,
                    ))
                    .child(div().mx(px(4.0)).h(px(1.0)).bg(theme::divider()))
                    .child(
                        div()
                            .px(px(4.0))
                            .py(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                svg()
                                                    .path("icons/shield.svg")
                                                    .w(px(12.0))
                                                    .h(px(12.0))
                                                    .text_color(theme::neon()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme::white())
                                                    .child("Maximum dimming safety cap"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::EXTRA_BOLD)
                                            .text_color(theme::neon())
                                            .child(format!("{cap}%")),
                                    ),
                            )
                            .child(div().mt(px(2.0)).child(self.cap_slider.clone())),
                    )
                    .child(div().mx(px(4.0)).h(px(1.0)).bg(theme::divider()))
                    .child(
                        div()
                            .px(px(4.0))
                            .py(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                svg()
                                                    .path("icons/palette.svg")
                                                    .w(px(12.0))
                                                    .h(px(12.0))
                                                    .text_color(theme::neon()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(10.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(theme::text_light())
                                                    .child("OVERLAY TINT"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("btn-reset-dims")
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .h(px(20.0))
                                            .cursor(CursorStyle::PointingHand)
                                            .on_hover(cx.listener(
                                                |this, hovered: &bool, _window, cx| {
                                                    this.set_hovered("btn-reset-dims", *hovered, cx);
                                                },
                                            ))
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _window, cx| {
                                                    this.set_pressed("btn-reset-dims", true, cx);
                                                }),
                                            )
                                            .on_mouse_up(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _window, cx| {
                                                    this.set_pressed("btn-reset-dims", false, cx);
                                                }),
                                            )
                                            .on_mouse_up_out(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _window, cx| {
                                                    this.set_pressed("btn-reset-dims", false, cx);
                                                }),
                                            )
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.reset_spins = this.reset_spins.wrapping_add(1);
                                                this.controller.set_all_dims(0);
                                                this.sync_from_controller(window, cx);
                                            }))
                                            .child(
                                                div().with_spring(
                                                    "btn-reset-hover",
                                                    SpringAnimation::new(BUTTON_SPRING).to(
                                                        if reset_hovered {
                                                            1.0_f32
                                                        } else {
                                                            0.0_f32
                                                        },
                                                    ),
                                                    move |hw, raw_h| {
                                                        let h = raw_h.clamp(0.0, 1.0);
                                                        hw.child(
                                                            div().with_spring(
                                                                "btn-reset-press",
                                                                SpringAnimation::new(PRESS_SPRING)
                                                                    .to(if reset_pressed {
                                                                        1.0_f32
                                                                    } else {
                                                                        0.0_f32
                                                                    }),
                                                                move |btn, raw_p| {
                                                                    let p = raw_p.clamp(0.0, 1.0);
                                                                    let fg = lerp_rgba(
                                                                        theme::text_muted(),
                                                                        theme::neon(),
                                                                        h,
                                                                    );
                                                                    btn.flex()
                                                                        .items_center()
                                                                        .gap(px(4.0))
                                                                        .px(px(6.0))
                                                                        .h(px(lerp_clamped(
                                                                            20.0, 17.5, p,
                                                                        )))
                                                                        .rounded(px(6.0))
                                                                        .bg(lerp_rgba(
                                                                            theme::white_alpha(0x00),
                                                                            theme::white_alpha(0x10),
                                                                            h,
                                                                        ))
                                                                        .text_size(px(9.0))
                                                                        .font_weight(
                                                                            FontWeight::SEMIBOLD,
                                                                        )
                                                                        .text_color(fg)
                                                                        .child(
                                                                            div()
                                                                                .flex()
                                                                                .items_center()
                                                                                .justify_center()
                                                                                .with_spring(
                                                                                    "btn-reset-spin",
                                                                                    SpringAnimation::new(
                                                                                        SPIN_SPRING,
                                                                                    )
                                                                                    .to(reset_angle),
                                                                                    move |sw, angle| {
                                                                                        sw.child(
                                                                                            svg()
                                                                                                .path("icons/rotate-ccw.svg")
                                                                                                .w(px(10.0))
                                                                                                .h(px(10.0))
                                                                                                .text_color(fg)
                                                                                                .with_transformation(
                                                                                                    Transformation::rotate(
                                                                                                        Radians(angle),
                                                                                                    ),
                                                                                                ),
                                                                                        )
                                                                                    },
                                                                                ),
                                                                        )
                                                                        .child("Reset")
                                                                },
                                                            ),
                                                        )
                                                    },
                                                ),
                                            ),
                                    ),
                            )
                            .child(div().mt(px(6.0)).flex().gap(px(6.0)).children(tint_els)),
                    ),
            )
            .child(div().flex_1().min_h_0())
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .gap(px(6.0))
                    .py(px(4.0))
                    .text_size(px(8.5))
                    .child(
                        div()
                            .text_color(theme::text_dim())
                            .child("DEVELOPED BY"),
                    )
                    .child(
                        div()
                            .id("link-author")
                            .font_family("Nasalization")
                            .text_size(px(9.0))
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                                this.set_hovered("link-author", *hovered, cx);
                            }))
                            .on_click(|_, _, _| {
                                win32_window::open_url("https://riyazz.dev");
                            })
                            .with_spring(
                                "link-author-hover",
                                SpringAnimation::new(BUTTON_SPRING)
                                    .to(if author_hovered { 1.0_f32 } else { 0.0_f32 }),
                                |el, h| el.text_color(lerp_rgba(theme::neon(), theme::white(), h)),
                            )
                            .child("R ! Y 4 Z"),
                    )
                    .child(div().text_color(theme::text_faint()).child("·"))
                    .child(
                        div()
                            .id("link-github")
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                                this.set_hovered("link-github", *hovered, cx);
                            }))
                            .on_click(|_, _, _| {
                                win32_window::open_url("https://github.com/riyazalsodie/RYZ-Dimmer");
                            })
                            .with_spring(
                                "link-github-hover",
                                SpringAnimation::new(BUTTON_SPRING)
                                    .to(if github_hovered { 1.0_f32 } else { 0.0_f32 }),
                                |el, h| {
                                    el.text_color(lerp_rgba(
                                        theme::text_dim(),
                                        theme::text_light(),
                                        h,
                                    ))
                                },
                            )
                            .child("GitHub"),
                    )
                    .child(div().text_color(theme::text_faint()).child("·"))
                    .child(
                        div()
                            .text_color(theme::text_faint())
                            .child(format!("v{version}")),
                    ),
            )
            .with_animation(
                view_anim_id,
                Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
                |el, t| el.opacity(t).mt(px(8.0 * (1.0 - t))),
            )
    }

    fn render_compact_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.snapshot.monitors.len();
        let max_limit = self.snapshot.config.max_dim_limit;
        let view_anim_id = SharedString::from(format!("view-compact-{}", self.view_gen));
        let all_hovered = self.is_hovered("compact-all-displays");
        let connected_label = if count == 1 {
            "Connected: 1 monitor".to_string()
        } else {
            format!("Connected: {count} monitors")
        };

        let mut rows = Vec::with_capacity(count);
        for monitor in &self.snapshot.monitors {
            let dim = self
                .snapshot
                .config
                .monitors
                .get(&monitor.name)
                .copied()
                .unwrap_or(0)
                .min(max_limit);
            let active = dim > 0;
            let slider = self.monitor_sliders.get(&monitor.name).cloned();

            rows.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::white())
                                    .child(format!("Display {}", monitor.index)),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if active {
                                        theme::white()
                                    } else {
                                        theme::text_muted()
                                    })
                                    .child(format!("{dim}%")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                svg()
                                    .path("icons/sun.svg")
                                    .w(px(14.0))
                                    .h(px(14.0))
                                    .flex_shrink_0()
                                    .text_color(if active {
                                        theme::text_subtle()
                                    } else {
                                        theme::text_dim()
                                    }),
                            )
                            .when_some(slider, |el, s| el.child(div().flex_1().min_w_0().child(s))),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(16.0))
            .pt(px(10.0))
            .pb(px(10.0))
            .child(if count == 0 {
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.0))
                    .text_color(theme::text_muted())
                    .child("No displays detected")
                    .into_any_element()
            } else {
                div()
                    .id("compact-rows-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(px(10.0))
                    .overflow_y_scroll()
                    .children(rows)
                    .into_any_element()
            })
            .child(div().mt(px(8.0)).h(px(1.0)).bg(theme::border_header()))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .pt(px(8.0))
                    .child(
                        div()
                            .id("compact-all-displays")
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                                this.set_hovered("compact-all-displays", *hovered, cx);
                            }))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_compact_mode(window, cx);
                            }))
                            .with_spring(
                                "compact-all-hover",
                                SpringAnimation::new(BUTTON_SPRING)
                                    .to(if all_hovered { 1.0_f32 } else { 0.0_f32 }),
                                |el, h| {
                                    let fg = lerp_rgba(theme::text_muted(), theme::neon(), h);
                                    el.child(
                                        svg()
                                            .path("icons/monitor.svg")
                                            .w(px(12.0))
                                            .h(px(12.0))
                                            .flex_shrink_0()
                                            .text_color(fg),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(fg)
                                            .child("All Displays"),
                                    )
                                },
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme::text_muted())
                            .child(connected_label),
                    ),
            )
            .with_animation(
                view_anim_id,
                Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
                |el, t| el.opacity(t).mt(px(6.0 * (1.0 - t))),
            )
    }
}

impl Render for DashboardView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .rounded(px(20.0))
            .border_1()
            .border_color(theme::border_main())
            .bg(theme::bg_black())
            .text_color(theme::white())
            .child(self.render_title_bar(cx))
            .child(if self.snapshot.config.compact_mode {
                self.render_compact_view(cx).into_any_element()
            } else {
                match self.view {
                    ViewMode::Displays => self.render_displays_view(cx).into_any_element(),
                    ViewMode::Settings => self.render_settings_view(cx).into_any_element(),
                }
            })
    }
}
