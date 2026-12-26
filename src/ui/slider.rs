//! Custom-painted neon slider with glowing cyber-green fill and thumb halo.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, BoxShadow, Context, CursorStyle, ElementId, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Render,
    SharedString, Styled, Window, canvas, div, hsla, point, prelude::*, px, relative,
};

use crate::ui::theme;

pub struct NeonSlider {
    id: SharedString,
    value: i32,
    min: i32,
    max: i32,
    dragging: bool,
    hovered: bool,
    track_bounds: Rc<Cell<Bounds<Pixels>>>,
    on_change: Rc<dyn Fn(i32, &mut Window, &mut App)>,
}

impl NeonSlider {
    pub fn new(
        id: impl Into<SharedString>,
        value: i32,
        min: i32,
        max: i32,
        on_change: impl Fn(i32, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            value: value.clamp(min, max),
            min,
            max,
            dragging: false,
            hovered: false,
            track_bounds: Rc::new(Cell::new(Bounds::default())),
            on_change: Rc::new(on_change),
        }
    }

    pub fn set_value(&mut self, value: i32) {
        if !self.dragging {
            self.value = value.clamp(self.min, self.max);
        }
    }

    pub fn set_range(&mut self, min: i32, max: i32, value: i32) {
        self.min = min;
        self.max = max.max(min);
        self.value = value.clamp(self.min, self.max);
    }

    fn value_for_x(&self, x: Pixels) -> i32 {
        let bounds = self.track_bounds.get();
        let width: f32 = bounds.size.width.into();
        if width <= 0.0 || self.max <= self.min {
            return self.min;
        }
        let left: f32 = bounds.origin.x.into();
        let mouse_x: f32 = x.into();
        let ratio = ((mouse_x - left) / width).clamp(0.0, 1.0);
        let raw = self.min as f32 + ratio * (self.max - self.min) as f32;
        (raw.round() as i32).clamp(self.min, self.max)
    }

    fn commit(&mut self, x: Pixels, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.value_for_x(x);
        if next != self.value {
            self.value = next;
            let cb = Rc::clone(&self.on_change);
            cb(next, window, cx);
            cx.notify();
        }
    }
}

impl Render for NeonSlider {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fraction = if self.max > self.min {
            ((self.value - self.min) as f32 / (self.max - self.min) as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let raised = self.dragging || self.hovered;
        let thumb_size = if self.dragging {
            15.0
        } else if self.hovered {
            13.0
        } else {
            10.0
        };
        let half_thumb = thumb_size * 0.5;
        let halo_spread = if self.dragging {
            6.0
        } else if self.hovered {
            4.0
        } else {
            0.0
        };

        let track_bounds_cell = Rc::clone(&self.track_bounds);

        let fill_glow = vec![BoxShadow {
            color: hsla(144.0 / 360.0, 1.0, 0.5, if raised { 0.55 } else { 0.30 }),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(if raised { 12.0 } else { 8.0 }),
            spread_radius: px(0.0),
            inset: false,
        }];

        let mut thumb_shadows = vec![BoxShadow {
            color: hsla(144.0 / 360.0, 1.0, 0.5, if raised { 0.55 } else { 0.30 }),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(12.0),
            spread_radius: px(0.0),
            inset: false,
        }];
        if halo_spread > 0.0 {
            thumb_shadows.push(BoxShadow {
                color: hsla(144.0 / 360.0, 1.0, 0.5, 0.22),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(halo_spread),
                inset: false,
            });
        }

        let is_dragging = self.dragging;
        let entity = cx.entity().downgrade();

        div()
            .id(ElementId::Name(self.id.clone()))
            .relative()
            .flex()
            .items_center()
            .h(px(26.0))
            .w_full()
            .px(px(7.0))
            .cursor(CursorStyle::PointingHand)
            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                this.hovered = *hovered;
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.dragging = true;
                    this.commit(event.position.x, window, cx);
                    cx.notify();
                }),
            )
            .child(
                // Window-level drag tracking so dragging continues smoothly
                // even if the pointer drifts vertically off the 4px track.
                canvas(
                    move |bounds, _window, _cx| {
                        track_bounds_cell.set(bounds);
                    },
                    move |_bounds, _, window, _cx| {
                        if !is_dragging {
                            return;
                        }
                        let weak_move = entity.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                            if phase == gpui::DispatchPhase::Bubble {
                                let _ = weak_move.update(cx, |this, cx| {
                                    if this.dragging {
                                        this.commit(event.position.x, window, cx);
                                    }
                                });
                            }
                        });
                        let weak_up = entity.clone();
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                            if phase == gpui::DispatchPhase::Bubble
                                && event.button == MouseButton::Left
                            {
                                let _ = weak_up.update(cx, |this, cx| {
                                    if this.dragging {
                                        this.commit(event.position.x, window, cx);
                                        this.dragging = false;
                                        cx.notify();
                                    }
                                });
                            }
                        });
                    },
                )
                .absolute()
                .top(px(11.0))
                .left(px(7.0))
                .right(px(7.0))
                .h(px(4.0)),
            )
            .child(
                // 4px track + filled neon bar + circular thumb.
                div()
                    .relative()
                    .h(px(4.0))
                    .w_full()
                    .rounded_full()
                    .bg(theme::bg_track())
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left_0()
                            .w(relative(fraction))
                            .rounded_full()
                            .bg(theme::neon())
                            .shadow(fill_glow),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(2.0 - half_thumb))
                            .left(relative(fraction))
                            .ml(px(-half_thumb))
                            .w(px(thumb_size))
                            .h(px(thumb_size))
                            .rounded_full()
                            .bg(theme::neon())
                            .border(px(1.5))
                            .border_color(theme::bg_black())
                            .shadow(thumb_shadows),
                    ),
            )
            .into_element()
            .tap(|_| {
                let _ = window;
            })
    }
}

trait Tap: Sized {
    fn tap(self, f: impl FnOnce(&Self)) -> Self {
        f(&self);
        self
    }
}

impl<T> Tap for T {}
