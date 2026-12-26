//! Custom-painted neon slider with spring-animated fill, thumb halo, and 1:1 dragging.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnimationExt, App, Bounds, Context, CursorStyle, ElementId, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Render,
    SharedString, SpringAnimation, SpringPlayback, Styled, Window, canvas, div, prelude::*, px,
    relative, rgb,
};

use crate::ui::motion::{self, BUTTON_SPRING, SLIDER_SPRING, lerp_clamped, lerp_rgba};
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fraction = if self.max > self.min {
            ((self.value - self.min) as f32 / (self.max - self.min) as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let feel_target = if self.dragging {
            1.0_f32
        } else if self.hovered {
            0.58_f32
        } else {
            0.0_f32
        };

        let track_bounds_cell = Rc::clone(&self.track_bounds);
        let is_dragging = self.dragging;
        let entity = cx.entity().downgrade();

        let fill_spring_id = ElementId::Name(SharedString::from(format!("{}-fill", self.id)));
        let feel_spring_id = ElementId::Name(SharedString::from(format!("{}-feel", self.id)));
        let fill_playback = if is_dragging {
            SpringPlayback::Completed
        } else {
            SpringPlayback::Running
        };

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
                if this.hovered != *hovered {
                    this.hovered = *hovered;
                    cx.notify();
                }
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
                // even if the pointer drifts vertically off the track.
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
                div().flex().items_center().w_full().with_spring(
                    feel_spring_id,
                    SpringAnimation::new(BUTTON_SPRING).to(feel_target),
                    move |holder, raw_feel| {
                        let feel = raw_feel.clamp(0.0, 1.15);
                        holder.child(
                            div().w_full().with_spring(
                                fill_spring_id,
                                SpringAnimation::new(SLIDER_SPRING)
                                    .to(fraction)
                                    .playback(fill_playback),
                                move |track, raw_pos| {
                                    let pos = raw_pos.clamp(0.0, 1.0);
                                    let track_h = lerp_clamped(4.0, 5.5, feel);
                                    let thumb_size = lerp_clamped(10.0, 15.0, feel);
                                    let half_thumb = thumb_size * 0.5;
                                    let halo_spread = lerp_clamped(0.0, 6.0, feel);
                                    let fill_color =
                                        lerp_rgba(theme::neon(), rgb(0x38FF8C), (feel - 0.55).max(0.0) * 1.4);

                                    let fill_glow = vec![motion::neon_glow(
                                        lerp_clamped(0.28, 0.70, feel),
                                        lerp_clamped(7.0, 15.0, feel),
                                        0.0,
                                    )];
                                    let mut thumb_shadows = vec![motion::neon_glow(
                                        lerp_clamped(0.32, 0.75, feel),
                                        lerp_clamped(9.0, 16.0, feel),
                                        0.0,
                                    )];
                                    if halo_spread > 0.1 {
                                        thumb_shadows.push(motion::neon_glow(
                                            lerp_clamped(0.0, 0.26, feel),
                                            0.0,
                                            halo_spread,
                                        ));
                                    }

                                    track
                                        .relative()
                                        .h(px(track_h))
                                        .w_full()
                                        .rounded_full()
                                        .bg(lerp_rgba(
                                            theme::bg_track(),
                                            rgb(0x212B38),
                                            feel * 0.8,
                                        ))
                                        .child(
                                            div()
                                                .absolute()
                                                .top_0()
                                                .bottom_0()
                                                .left_0()
                                                .w(relative(pos))
                                                .rounded_full()
                                                .bg(fill_color)
                                                .shadow(fill_glow),
                                        )
                                        .child(
                                            div()
                                                .absolute()
                                                .top(px(track_h * 0.5 - half_thumb))
                                                .left(relative(pos))
                                                .ml(px(-half_thumb))
                                                .w(px(thumb_size))
                                                .h(px(thumb_size))
                                                .rounded_full()
                                                .bg(fill_color)
                                                .border(px(1.5))
                                                .border_color(theme::bg_black())
                                                .shadow(thumb_shadows),
                                        )
                                },
                            ),
                        )
                    },
                ),
            )
    }
}
