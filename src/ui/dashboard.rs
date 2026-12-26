//! Main frameless OLED dashboard view (Displays + Settings).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    App, BoxShadow, Context, CursorStyle, Entity, FontWeight, ImageSource, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Render, RenderImage, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div, hsla, img, point,
    prelude::*, px, rgb, size, svg,
};

use crate::assets;
use crate::capture;
use crate::monitors::MonitorInfo;
use crate::state::{AppController, Snapshot, WindowRegistry};
use crate::ui::slider::NeonSlider;
use crate::ui::switch::render_switch;
use crate::ui::theme::{self, TINTS, WINDOW_HEIGHT, width_for_monitors};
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
    refreshing: bool,
    hovered_btn: Option<&'static str>,
    logo: Option<Arc<RenderImage>>,
    previews: HashMap<String, Arc<RenderImage>>,
    monitor_sliders: HashMap<String, Entity<NeonSlider>>,
    master_slider: Entity<NeonSlider>,
    cap_slider: Entity<NeonSlider>,
    last_width: f32,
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

        let last_width = width_for_monitors(snapshot.monitors.len());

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
            refreshing: false,
            hovered_btn: None,
            logo: assets::load_logo_image(),
            previews: HashMap::new(),
            monitor_sliders,
            master_slider,
            cap_slider,
            last_width,
            _preview_task: preview_task,
            _bounds_subscription: bounds_subscription,
        }
    }

    fn set_hovered_btn(&mut self, id: &'static str, hovered: bool, cx: &mut Context<Self>) {
        let next = if hovered {
            Some(id)
        } else if self.hovered_btn == Some(id) {
            None
        } else {
            self.hovered_btn
        };
        if next != self.hovered_btn {
            self.hovered_btn = next;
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
                if view.view == ViewMode::Displays {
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
        self.snapshot = self.controller.snapshot();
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

        let target_width = width_for_monitors(self.snapshot.monitors.len());
        if (target_width - self.last_width).abs() > 0.5 {
            self.last_width = target_width;
            window.resize(size(px(target_width), px(WINDOW_HEIGHT)));
        }

        cx.notify();
    }

    fn toggle_topmost(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = !self.snapshot.config.always_on_top;
        let hwnd = win32_window::hwnd_from_window(window);
        self.controller.set_always_on_top(next, hwnd);
        self.sync_from_controller(window, cx);
    }

    fn refresh_monitors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refreshing = true;
        cx.notify();
        self.controller.refresh_monitors();
        self.refreshing = false;
        self.sync_from_controller(window, cx);
    }

    fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let always_on_top = self.snapshot.config.always_on_top;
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
                    .child(
                        div()
                            .id("btn-pin")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(6.0))
                            .cursor(CursorStyle::PointingHand)
                            .bg(if always_on_top {
                                theme::neon_alpha(0x1A)
                            } else {
                                gpui::transparent_black().into()
                            })
                            .text_color(if always_on_top {
                                theme::neon()
                            } else {
                                theme::text_subtle()
                            })
                            .hover(|style| {
                                style
                                    .bg(if always_on_top {
                                        theme::neon_alpha(0x28)
                                    } else {
                                        theme::white_alpha(0x1A)
                                    })
                                    .text_color(if always_on_top {
                                        theme::neon()
                                    } else {
                                        theme::white()
                                    })
                            })
                            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                                this.set_hovered_btn("pin", *hovered, cx);
                            }))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_topmost(window, cx);
                            }))
                            .child(
                                svg()
                                    .path(if always_on_top {
                                        "icons/pin.svg"
                                    } else {
                                        "icons/pin-off.svg"
                                    })
                                    .w(px(12.0))
                                    .h(px(12.0))
                                    .text_color(if always_on_top {
                                        theme::neon()
                                    } else if self.hovered_btn == Some("pin") {
                                        theme::white()
                                    } else {
                                        theme::text_subtle()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("btn-settings")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(6.0))
                            .cursor(CursorStyle::PointingHand)
                            .bg(if settings_open {
                                theme::neon_alpha(0x1A)
                            } else {
                                gpui::transparent_black().into()
                            })
                            .text_color(if settings_open {
                                theme::neon()
                            } else {
                                theme::text_subtle()
                            })
                            .hover(|style| {
                                style
                                    .bg(if settings_open {
                                        theme::neon_alpha(0x28)
                                    } else {
                                        theme::white_alpha(0x1A)
                                    })
                                    .text_color(if settings_open {
                                        theme::neon()
                                    } else {
                                        theme::white()
                                    })
                            })
                            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                                this.set_hovered_btn("settings", *hovered, cx);
                            }))
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.view = if this.view == ViewMode::Settings {
                                    ViewMode::Displays
                                } else {
                                    ViewMode::Settings
                                };
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path("icons/settings.svg")
                                    .w(px(14.0))
                                    .h(px(14.0))
                                    .text_color(if settings_open {
                                        theme::neon()
                                    } else if self.hovered_btn == Some("settings") {
                                        theme::white()
                                    } else {
                                        theme::text_subtle()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("btn-minimize")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(6.0))
                            .cursor(CursorStyle::PointingHand)
                            .text_color(theme::text_subtle())
                            .hover(|style| style.bg(theme::white_alpha(0x1A)).text_color(theme::white()))
                            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                                this.set_hovered_btn("minimize", *hovered, cx);
                            }))
                            .on_click(|_, window, _| {
                                window.minimize_window();
                            })
                            .child(
                                svg()
                                    .path("icons/minus.svg")
                                    .w(px(14.0))
                                    .h(px(14.0))
                                    .text_color(if self.hovered_btn == Some("minimize") {
                                        theme::white()
                                    } else {
                                        theme::text_subtle()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("btn-close")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded(px(6.0))
                            .cursor(CursorStyle::PointingHand)
                            .text_color(theme::text_subtle())
                            .hover(|style| style.bg(theme::danger_red()).text_color(theme::white()))
                            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                                this.set_hovered_btn("close", *hovered, cx);
                            }))
                            .on_click(cx.listener(|this, _, window, cx| {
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
                            }))
                            .child(
                                svg()
                                    .path("icons/x.svg")
                                    .w(px(14.0))
                                    .h(px(14.0))
                                    .text_color(if self.hovered_btn == Some("close") {
                                        theme::white()
                                    } else {
                                        theme::text_subtle()
                                    }),
                            ),
                    ),
            )
    }

    fn render_monitor_preview(
        &self,
        monitor_name: &str,
        dim: i32,
        tint_hex: &str,
    ) -> impl IntoElement {
        let alpha = ((dim as f32 / 100.0) * 0.92).clamp(0.0, 0.92);
        let preview = self.previews.get(monitor_name).cloned();
        let has_live = preview.is_some();

        div()
            .relative()
            .w(px(160.0))
            .h(px(80.0))
            .mx_auto()
            .overflow_hidden()
            .rounded(px(8.0))
            .border_1()
            .border_color(if dim > 0 {
                theme::neon_alpha(0x73)
            } else {
                theme::border_subtle()
            })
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
                    .bg(theme::hex_rgba(tint_hex, alpha)),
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
        let monitor_name = monitor.name.clone();

        div()
            .id(card_id)
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(245.0))
            .h(px(250.0))
            .p(px(12.0))
            .rounded(px(18.0))
            .bg(theme::bg_card())
            .border_1()
            .border_color(theme::border_main())
            .hover(|style| style.border_color(theme::neon_alpha(0x99)))
            .child(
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
                            .child(format!("Display {}", monitor.index)),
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
                                    .border_color(if monitor.is_primary {
                                        theme::neon_alpha(0x66)
                                    } else {
                                        theme::border_main()
                                    })
                                    .bg(if monitor.is_primary {
                                        theme::neon_alpha(0x1F)
                                    } else {
                                        theme::bg_surface_alt()
                                    })
                                    .text_size(px(7.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if monitor.is_primary {
                                        theme::neon()
                                    } else {
                                        theme::text_muted()
                                    })
                                    .child(if monitor.is_primary {
                                        "PRIMARY"
                                    } else {
                                        "DISPLAY"
                                    }),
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
                    .child(monitor.model_name.clone()),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(9.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::text_muted())
                    .child(format!(
                        "{} × {} @ {}Hz · ({}, {})",
                        monitor.width, monitor.height, monitor.refresh_rate, monitor.x, monitor.y
                    )),
            )
            .child(
                div()
                    .mt(px(10.0))
                    .child(self.render_monitor_preview(&monitor.name, dim, tint_hex)),
            )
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
            .child(
                div().mt(px(6.0)).flex().gap(px(4.0)).children(
                    presets.into_iter().map(|preset| {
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
                        div()
                            .id(pid)
                            .flex()
                            .flex_1()
                            .items_center()
                            .justify_center()
                            .h(px(18.0))
                            .rounded(px(4.0))
                            .border_1()
                            .cursor(CursorStyle::PointingHand)
                            .border_color(if selected {
                                theme::neon()
                            } else {
                                theme::border_subtle()
                            })
                            .bg(if selected {
                                theme::neon()
                            } else {
                                theme::bg_surface_alt()
                            })
                            .text_size(px(7.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(if selected {
                                theme::bg_black()
                            } else {
                                theme::text_muted()
                            })
                            .hover(|style| {
                                if selected {
                                    style
                                } else {
                                    style
                                        .border_color(theme::neon_alpha(0x66))
                                        .text_color(theme::neon())
                                }
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.controller.set_monitor_dim(&name, preset);
                                this.sync_from_controller(window, cx);
                            }))
                            .child(label)
                    }),
                ),
            )
    }

    fn render_displays_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.snapshot.monitors.len();
        let max_limit = self.snapshot.config.max_dim_limit;
        let master = self.snapshot.config.master_dimmer.min(max_limit);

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
                            .rounded(px(6.0))
                            .cursor(CursorStyle::PointingHand)
                            .text_color(if self.refreshing {
                                theme::neon()
                            } else {
                                theme::text_muted()
                            })
                            .hover(|style| {
                                style.bg(theme::white_alpha(0x0D)).text_color(theme::neon())
                            })
                            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                                this.set_hovered_btn("refresh", *hovered, cx);
                            }))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.refresh_monitors(window, cx);
                            }))
                            .child(
                                svg()
                                    .path("icons/refresh.svg")
                                    .w(px(12.0))
                                    .h(px(12.0))
                                    .text_color(
                                        if self.refreshing || self.hovered_btn == Some("refresh") {
                                            theme::neon()
                                        } else {
                                            theme::text_muted()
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
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .bg(theme::neon())
                            .text_size(px(10.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::bg_black())
                            .cursor(CursorStyle::PointingHand)
                            .hover(|style| style.bg(theme::neon_hover()))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.refresh_monitors(window, cx);
                            }))
                            .child("Scan displays"),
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
    }

    fn render_setting_row(
        id: &'static str,
        label: &'static str,
        checked: bool,
        on_toggle: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .py(px(8.0))
            .child(
                div()
                    .min_w_0()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::white())
                    .child(label),
            )
            .child(render_switch(id, checked, on_toggle))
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

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(16.0))
            .pt(px(14.0))
            .pb(px(6.0))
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
                    .mt(px(10.0))
                    .flex_shrink_0()
                    .rounded(px(18.0))
                    .border_1()
                    .border_color(theme::border_main())
                    .bg(theme::bg_card())
                    .px(px(14.0))
                    .py(px(4.0))
                    .child(Self::render_setting_row(
                        "sw-autostart",
                        "Run RYZ Dimmer automatically when Windows starts",
                        autostart,
                        move |next, _, _| {
                            c_auto.set_autostart(next);
                        },
                    ))
                    .child(div().h(px(1.0)).bg(theme::divider()))
                    .child(Self::render_setting_row(
                        "sw-tray",
                        "Minimize to system tray when closing window",
                        cfg.minimize_to_tray,
                        move |next, _, _| {
                            c_tray.set_flag("minimize_to_tray", next, None);
                        },
                    ))
                    .child(div().h(px(1.0)).bg(theme::divider()))
                    .child(Self::render_setting_row(
                        "sw-start-min",
                        "Minimize to tray on startup",
                        cfg.start_minimized,
                        move |next, _, _| {
                            c_start.set_flag("start_minimized", next, None);
                        },
                    ))
                    .child(div().h(px(1.0)).bg(theme::divider()))
                    .child(Self::render_setting_row(
                        "sw-topmost",
                        "Keep the dashboard always on top",
                        cfg.always_on_top,
                        move |next, window, _| {
                            let hwnd = win32_window::hwnd_from_window(window);
                            c_top.set_always_on_top(next, hwnd);
                        },
                    ))
                    .child(div().h(px(1.0)).bg(theme::divider()))
                    .child(
                        div()
                            .py(px(8.0))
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
                    .child(div().h(px(1.0)).bg(theme::divider()))
                    .child(
                        div()
                            .py(px(8.0))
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
                                            .gap(px(4.0))
                                            .px(px(6.0))
                                            .py(px(2.0))
                                            .rounded(px(6.0))
                                            .cursor(CursorStyle::PointingHand)
                                            .text_size(px(9.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::text_muted())
                                            .hover(|style| {
                                                style
                                                    .bg(theme::white_alpha(0x0D))
                                                    .text_color(theme::neon())
                                            })
                                            .on_hover(cx.listener(
                                                |this, hovered: &bool, _window, cx| {
                                                    this.set_hovered_btn("reset", *hovered, cx);
                                                },
                                            ))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.controller.set_all_dims(0);
                                                this.sync_from_controller(window, cx);
                                            }))
                                            .child(
                                                svg()
                                                    .path("icons/rotate-ccw.svg")
                                                    .w(px(10.0))
                                                    .h(px(10.0))
                                                    .text_color(
                                                        if self.hovered_btn == Some("reset") {
                                                            theme::neon()
                                                        } else {
                                                            theme::text_muted()
                                                        },
                                                    ),
                                            )
                                            .child("Reset"),
                                    ),
                            )
                            .child(
                                div().mt(px(6.0)).flex().gap(px(6.0)).children(
                                    TINTS.iter().map(|tint| {
                                        let selected = cfg
                                            .overlay_color
                                            .eq_ignore_ascii_case(tint.hex);
                                        let hex = tint.hex;
                                        div()
                                            .id(SharedString::from(format!("tint-{}", tint.label)))
                                            .flex()
                                            .flex_col()
                                            .flex_1()
                                            .items_center()
                                            .justify_center()
                                            .h(px(38.0))
                                            .gap(px(3.0))
                                            .rounded(px(8.0))
                                            .border_1()
                                            .cursor(CursorStyle::PointingHand)
                                            .border_color(if selected {
                                                theme::neon_alpha(0x99)
                                            } else {
                                                theme::white_alpha(0x14)
                                            })
                                            .bg(if selected {
                                                theme::neon_alpha(0x1A)
                                            } else {
                                                theme::white_alpha(0x05)
                                            })
                                            .hover(|style| {
                                                if selected {
                                                    style
                                                } else {
                                                    style.border_color(theme::white_alpha(0x33))
                                                }
                                            })
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.controller.set_overlay_color(hex);
                                                this.sync_from_controller(window, cx);
                                            }))
                                            .child(
                                                div()
                                                    .w(px(12.0))
                                                    .h(px(12.0))
                                                    .rounded_full()
                                                    .border_1()
                                                    .border_color(theme::white_alpha(0x40))
                                                    .bg(theme::hex_rgba(tint.hex, 1.0)),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(7.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(if selected {
                                                        theme::neon()
                                                    } else {
                                                        theme::text_muted()
                                                    })
                                                    .child(tint.label),
                                            )
                                    }),
                                ),
                            ),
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
                            .text_color(theme::neon())
                            .cursor(CursorStyle::PointingHand)
                            .hover(|style| style.text_color(theme::white()))
                            .on_click(|_, _, _| {
                                win32_window::open_url("https://riyazz.dev");
                            })
                            .child("R ! Y 4 Z"),
                    )
                    .child(div().text_color(theme::text_faint()).child("·"))
                    .child(
                        div()
                            .id("link-github")
                            .text_color(theme::text_dim())
                            .cursor(CursorStyle::PointingHand)
                            .hover(|style| style.text_color(theme::text_light()))
                            .on_click(|_, _, _| {
                                win32_window::open_url("https://github.com/riyazalsodie/RYZ-Dimmer");
                            })
                            .child("GitHub"),
                    )
                    .child(div().text_color(theme::text_faint()).child("·"))
                    .child(
                        div()
                            .text_color(theme::text_faint())
                            .child(format!("v{version}")),
                    ),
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
            .child(match self.view {
                ViewMode::Displays => self.render_displays_view(cx).into_any_element(),
                ViewMode::Settings => self.render_settings_view(cx).into_any_element(),
            })
    }
}
