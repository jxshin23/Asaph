use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    Bounds, CursorStyle, DispatchPhase, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, ScrollEvent, ScrollHandle, canvas, div, point, prelude::*, px,
    svg,
};

use crate::theme;

const STEP: f32 = 36.;
const EASE: f32 = 0.2;
const SETTLE: f32 = 0.5;
const DEAD: f32 = 12.;
const HOLD_MS: u128 = 280;
const SPEED: f32 = 9.;
const MARK: f32 = 30.;
const BAR_WIDTH: f32 = 14.;
const BAR_THUMB: f32 = 6.;
const BAR_MIN: f32 = 40.;
/// Keeps the bar clear of the top bar and the player.
fn bar_top() -> f32 {
    theme::top_bar_height() + 8.
}

fn bar_bottom() -> f32 {
    if theme::is_classic() { theme::player_height() + 8. } else { 100. }
}

#[derive(Clone, Copy)]
struct Auto {
    origin: Point<Pixels>,
    since: Instant,
    frame: Instant,
    sticky: bool,
}

#[derive(Clone, Default)]
pub struct Smooth {
    pub handle: ScrollHandle,
    target: Rc<Cell<Option<f32>>>,
    auto: Rc<Cell<Option<Auto>>>,
    /// Where on the scrollbar thumb it was grabbed, while it is being dragged.
    drag: Rc<Cell<Option<f32>>>,
    /// The page and window heights the scrollbar last drew with, to notice when they change.
    seen: Rc<Cell<(f32, f32)>>,
}

impl Smooth {
    /// A draggable scrollbar on the right edge. Hidden while the page fits.
    pub fn bar(&self) -> impl IntoElement {
        let handle = self.handle.clone();
        let target = self.target.clone();
        let drag = self.drag.clone();
        let seen = self.seen.clone();
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                let max = f32::from(handle.max_offset().y).max(0.);
                let view = f32::from(handle.bounds().size.height).max(1.);
                // The page is measured while it is laid out, so the first frame often still sees
                // a height of zero and nothing asks for another one. Draw once more whenever the
                // measured sizes change, so the bar shows up without needing a click or a scroll.
                let size = (max.round(), view.round());
                if seen.replace(size) != size {
                    window.request_animation_frame();
                }
                if max < 1. {
                    drag.set(None);
                    return;
                }
                let track = f32::from(bounds.size.height).max(1.);
                let thumb = (track * view / (view + max)).clamp(BAR_MIN.min(track), track);
                let free = (track - thumb).max(1.);
                let scrolled = (-f32::from(handle.offset().y)).clamp(0., max);
                let top = free * scrolled / max;
                let active = drag.get().is_some() || hitbox.is_hovered(window);
                let mut color = theme::fg();
                color.a *= if active { 0.55 } else { 0.28 };
                window.paint_quad(
                    gpui::fill(
                        Bounds::new(
                            point(
                                bounds.origin.x + px(BAR_WIDTH - BAR_THUMB - 3.),
                                bounds.origin.y + px(top),
                            ),
                            gpui::size(px(BAR_THUMB), px(thumb)),
                        ),
                        color,
                    )
                    .corner_radii(px(BAR_THUMB / 2.)),
                );
                let origin = bounds.origin.y;
                let jump = {
                    let handle = handle.clone();
                    let target = target.clone();
                    move |y: Pixels, grab: f32| {
                        let along = (f32::from(y - origin) - grab).clamp(0., free);
                        let offset = handle.offset();
                        target.set(None);
                        handle.set_offset(point(offset.x, px(-max * along / free)));
                    }
                };
                let down = drag.clone();
                let hit = hitbox.clone();
                let start = jump.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture
                        || event.button != MouseButton::Left
                        || !hit.is_hovered(window)
                    {
                        return;
                    }
                    let y = f32::from(event.position.y - origin);
                    let grab = if y >= top && y <= top + thumb {
                        y - top
                    } else {
                        thumb / 2.
                    };
                    down.set(Some(grab));
                    start(event.position.y, grab);
                    cx.stop_propagation();
                    window.refresh();
                });
                let moving = drag.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let Some(grab) = moving.get() else {
                        return;
                    };
                    if event.pressed_button != Some(MouseButton::Left) {
                        moving.set(None);
                    } else {
                        jump(event.position.y, grab);
                    }
                    cx.stop_propagation();
                    window.refresh();
                });
                let up = drag.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture
                        && event.button == MouseButton::Left
                        && up.get().is_some()
                    {
                        up.set(None);
                        cx.stop_propagation();
                        window.refresh();
                    }
                });
            },
        )
        .absolute()
        .top(px(bar_top()))
        .bottom(px(bar_bottom()))
        .right_0()
        .w(px(BAR_WIDTH))
    }

    pub fn nudge(&self, dy: f32) {
        let offset = self.handle.offset();
        self.handle.set_offset(point(offset.x, offset.y + px(dy)));
        if let Some(goal) = self.target.get() {
            self.target.set(Some(goal + dy));
        }
    }

    pub fn stop(&self) {
        self.target.set(None);
    }

    pub fn reset(&self) {
        self.target.set(None);
        self.auto.set(None);
        self.handle.set_offset(point(px(0.), px(0.)));
    }

    pub fn driver(&self) -> impl IntoElement {
        let handle = self.handle.clone();
        let target = self.target.clone();
        let auto = self.auto.clone();
        let mark = self.auto.get().map(|state| marker(state.origin));
        let surface = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
            move |_, hitbox, window, _| {
                autoscroll(&handle, &auto, &target, &hitbox, window);
                if let Some(goal) = target.get() {
                    let offset = handle.offset();
                    let y = f32::from(offset.y);
                    let next = y + (goal - y) * EASE;
                    if (goal - next).abs() < SETTLE {
                        handle.set_offset(point(offset.x, px(goal)));
                        target.set(None);
                    } else {
                        handle.set_offset(point(offset.x, px(next)));
                    }
                    window.request_animation_frame();
                }
                let handle = handle.clone();
                let target = target.clone();
                let hitbox = hitbox.clone();
                window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture
                        || !hitbox.is_hovered(window)
                        || event.modifiers.shift
                        || event.modifiers.secondary(cx)
                    {
                        return;
                    }
                    let delta = event.delta.pixel_delta(px(STEP));
                    if delta.y.abs() <= delta.x.abs() {
                        return;
                    }
                    let max = f32::from(handle.max_offset().y).max(0.);
                    let current = target.get().unwrap_or_else(|| f32::from(handle.offset().y));
                    target.set(Some((current + f32::from(delta.y)).clamp(-max, 0.)));
                    cx.stop_propagation();
                    window.refresh();
                });
            },
        )
        .absolute()
        .inset_0();
        div().absolute().inset_0().child(surface).children(mark)
    }
}

fn marker(origin: Point<Pixels>) -> impl IntoElement {
    let arrow = |turn: f32| {
        svg()
            .path("icons/chevron_right.svg")
            .size(px(11.))
            .text_color(theme::fg())
            .with_transformation(gpui::Transformation::rotate(gpui::radians(turn)))
    };
    gpui::deferred(
        gpui::anchored()
            .position(point(origin.x - px(MARK / 2.), origin.y - px(MARK / 2.)))
            .child(
                div()
                    .size(px(MARK))
                    .rounded_full()
                    .bg(theme::fade(theme::card(), 0.92))
                    .border_1()
                    .border_color(theme::stroke())
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(arrow(-std::f32::consts::FRAC_PI_2))
                    .child(arrow(std::f32::consts::FRAC_PI_2)),
            ),
    )
    .with_priority(2)
}

fn autoscroll(
    handle: &ScrollHandle,
    auto: &Rc<Cell<Option<Auto>>>,
    target: &Rc<Cell<Option<f32>>>,
    hitbox: &gpui::Hitbox,
    window: &mut gpui::Window,
) {
    if let Some(mut state) = auto.get() {
        let now = Instant::now();
        let elapsed = now.duration_since(state.frame).as_secs_f32().min(0.05);
        state.frame = now;
        auto.set(Some(state));
        let distance = f32::from(window.mouse_position().y - state.origin.y);
        let reach = (distance.abs() - DEAD).max(0.);
        if reach > 0. {
            let speed = reach.powf(1.25) * SPEED * distance.signum();
            let offset = handle.offset();
            let max = f32::from(handle.max_offset().y).max(0.);
            let next = (f32::from(offset.y) - speed * elapsed).clamp(-max, 0.);
            target.set(None);
            handle.set_offset(point(offset.x, px(next)));
        }
        window.set_cursor_style(CursorStyle::ResizeUpDown, hitbox);
        window.request_animation_frame();
    }
    let down = auto.clone();
    let hit = hitbox.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture {
            return;
        }
        if down.get().is_some() {
            down.set(None);
            cx.stop_propagation();
            window.refresh();
            return;
        }
        if event.button == MouseButton::Middle && hit.is_hovered(window) {
            let now = Instant::now();
            down.set(Some(Auto {
                origin: event.position,
                since: now,
                frame: now,
                sticky: false,
            }));
            cx.stop_propagation();
            window.refresh();
        }
    });
    let up = auto.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture || event.button != MouseButton::Middle {
            return;
        }
        let Some(mut state) = up.get() else {
            return;
        };
        if state.sticky {
            return;
        }
        let moved = f32::from((event.position.y - state.origin.y).abs()) > DEAD;
        if moved || state.since.elapsed().as_millis() > HOLD_MS {
            up.set(None);
        } else {
            state.sticky = true;
            up.set(Some(state));
        }
        cx.stop_propagation();
        window.refresh();
    });
    let key = auto.clone();
    window.on_key_event(move |event: &KeyDownEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture && key.get().is_some() && event.keystroke.key == "escape"
        {
            key.set(None);
            cx.stop_propagation();
            window.refresh();
        }
    });
    let wheel = auto.clone();
    window.on_mouse_event(move |_: &ScrollEvent, phase, window, _| {
        if phase == DispatchPhase::Capture && wheel.get().is_some_and(|state| state.sticky) {
            wheel.set(None);
            window.refresh();
        }
    });
}
