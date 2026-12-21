//! A color picker for the settings: a square of shades (saturation and brightness) and a bar of
//! hues, both clickable and draggable. It replaces typing a hex code, which is still possible.

use gpui::{
    AnyElement, Bounds, Context, Pixels, Point, Rgba, canvas, div, linear_color_stop,
    linear_gradient, prelude::*, px, relative, rgb,
};

use super::{Root, slider};
use crate::theme;

const FIELD_H: f32 = 150.;
const HUE_H: f32 = 16.;
const KNOB: f32 = 16.;

/// Which color the picker is changing.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Accent,
    Background,
}

/// The part of the picker the mouse is holding.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Held {
    Field,
    Hue,
}

/// The open picker. The color is kept as hue, saturation and brightness so that dragging to
/// black or white does not lose the hue.
#[derive(Clone, Copy)]
pub struct Picker {
    pub target: Target,
    /// 0 to 360.
    pub hue: f32,
    /// 0 to 1.
    pub sat: f32,
    /// 0 to 1.
    pub val: f32,
    pub held: Option<Held>,
}

pub fn hsv_to_rgb(hue: f32, sat: f32, val: f32) -> u32 {
    let hue = hue.rem_euclid(360.) / 60.;
    let chroma = val * sat;
    let x = chroma * (1. - (hue % 2. - 1.).abs());
    let (r, g, b) = match hue as u32 {
        0 => (chroma, x, 0.),
        1 => (x, chroma, 0.),
        2 => (0., chroma, x),
        3 => (0., x, chroma),
        4 => (x, 0., chroma),
        _ => (chroma, 0., x),
    };
    let m = val - chroma;
    let byte = |c: f32| (((c + m) * 255.).round().clamp(0., 255.)) as u32;
    byte(r) << 16 | byte(g) << 8 | byte(b)
}

pub fn rgb_to_hsv(color: u32) -> (f32, f32, f32) {
    let channel = |shift: u32| ((color >> shift) & 0xff) as f32 / 255.;
    let (r, g, b) = (channel(16), channel(8), channel(0));
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta == 0. {
        0.
    } else if max == r {
        60. * ((g - b) / delta).rem_euclid(6.)
    } else if max == g {
        60. * ((b - r) / delta + 2.)
    } else {
        60. * ((r - g) / delta + 4.)
    };
    let sat = if max == 0. { 0. } else { delta / max };
    (hue, sat, max)
}

fn fraction(position: f32, start: Pixels, length: Pixels) -> f32 {
    let length = f32::from(length);
    if length <= 0. {
        return 0.;
    }
    ((position - f32::from(start)) / length).clamp(0., 1.)
}

impl Root {
    /// Opens the picker for `target`, or closes it when it is already open for it.
    pub(super) fn toggle_picker(&mut self, target: Target, cx: &mut Context<Self>) {
        if self.picker.is_some_and(|picker| picker.target == target) {
            self.picker = None;
        } else {
            let look = &self.settings.appearance;
            let color = match target {
                Target::Accent => look.accent.unwrap_or(theme::ORANGE),
                Target::Background => look.bg_color,
            };
            let (hue, sat, val) = rgb_to_hsv(color);
            self.picker = Some(Picker {
                target,
                hue,
                sat,
                val,
                held: None,
            });
        }
        cx.notify();
    }

    pub(super) fn picker_press(&mut self, held: Held, at: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(picker) = self.picker.as_mut() {
            picker.held = Some(held);
        }
        self.picker_move(at, cx);
    }

    pub(super) fn picker_move(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(mut picker) = self.picker else {
            return;
        };
        match picker.held {
            Some(Held::Field) => {
                let bounds = self.picker_field.get();
                picker.sat = fraction(f32::from(at.x), bounds.left(), bounds.size.width);
                picker.val = 1. - fraction(f32::from(at.y), bounds.top(), bounds.size.height);
            }
            Some(Held::Hue) => {
                let bounds = self.picker_hue.get();
                // Just under 360 so the far end of the bar is red again, not a jump back to 0.
                picker.hue =
                    fraction(f32::from(at.x), bounds.left(), bounds.size.width) * 359.99;
            }
            None => return,
        }
        self.picker = Some(picker);
        let color = hsv_to_rgb(picker.hue, picker.sat, picker.val);
        match picker.target {
            Target::Accent => self.set_accent(color, cx),
            Target::Background => self.set_bg_color(color, cx),
        }
        cx.notify();
    }

    pub(super) fn picker_release(&mut self, cx: &mut Context<Self>) {
        if let Some(picker) = self.picker.as_mut() {
            picker.held = None;
        }
        cx.notify();
    }
}

/// The picker panel for `target`, or nothing while it is closed.
pub fn panel(target: Target, root: &Root, cx: &mut Context<Root>) -> Option<AnyElement> {
    let picker = root.picker.filter(|picker| picker.target == target)?;
    let entity = cx.weak_entity();
    let held = picker.held.is_some();
    let field_store = root.picker_field.clone();
    let hue_store = root.picker_hue.clone();
    let pure = rgb(hsv_to_rgb(picker.hue, 1., 1.));
    let white = |alpha: f32| Rgba { r: 1., g: 1., b: 1., a: alpha };
    let black = |alpha: f32| Rgba { r: 0., g: 0., b: 0., a: alpha };

    let field = div()
        .id("picker-field")
        .relative()
        .w_full()
        .h(px(FIELD_H))
        .rounded(px(8.))
        .overflow_hidden()
        .cursor_crosshair()
        .bg(pure)
        .border_1()
        .border_color(theme::stroke())
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                this.picker_press(Held::Field, event.position, cx)
            }),
        )
        .child(canvas(
            move |bounds: Bounds<Pixels>, _, _| field_store.set(bounds),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0())
        .child(div().absolute().inset_0().bg(linear_gradient(
            90.,
            linear_color_stop(white(1.), 0.),
            linear_color_stop(white(0.), 1.),
        )))
        .child(div().absolute().inset_0().bg(linear_gradient(
            180.,
            linear_color_stop(black(0.), 0.),
            linear_color_stop(black(1.), 1.),
        )))
        .child(
            div()
                .absolute()
                .left(relative(picker.sat))
                .top(relative(1. - picker.val))
                .ml(px(-KNOB / 2.))
                .mt(px(-KNOB / 2.))
                .size(px(KNOB))
                .rounded_full()
                .border_2()
                .border_color(rgb(0xffffff))
                .shadow_sm()
                .bg(rgb(hsv_to_rgb(picker.hue, picker.sat, picker.val))),
        );

    // The hue bar is six two-color gradients side by side: red, yellow, green, cyan, blue,
    // magenta and back to red.
    let segments = (0..6).map(|index| {
        let from = rgb(hsv_to_rgb(index as f32 * 60., 1., 1.));
        let to = rgb(hsv_to_rgb((index + 1) as f32 * 60., 1., 1.));
        div().flex_1().h_full().bg(linear_gradient(
            90.,
            linear_color_stop(from, 0.),
            linear_color_stop(to, 1.),
        ))
    });
    let hue = div()
        .id("picker-hue")
        .relative()
        .w_full()
        .h(px(HUE_H))
        .cursor_pointer()
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                this.picker_press(Held::Hue, event.position, cx)
            }),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .rounded_full()
                .overflow_hidden()
                .border_1()
                .border_color(theme::stroke())
                .children(segments),
        )
        .child(canvas(
            move |bounds: Bounds<Pixels>, _, _| hue_store.set(bounds),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0())
        .child(
            div()
                .absolute()
                .top_0()
                .left(relative(picker.hue / 360.))
                .ml(px(-HUE_H / 2.))
                .size(px(HUE_H))
                .rounded_full()
                .border_2()
                .border_color(rgb(0xffffff))
                .shadow_sm()
                .bg(pure),
        );

    // Mouse listeners last one frame, so they are added again on every paint while the
    // picker is held, as the sliders do.
    let watcher = canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            if held {
                slider::follow(
                    window,
                    entity.clone(),
                    |this, at, cx| this.picker_move(at, cx),
                    |this, cx| this.picker_release(cx),
                );
            }
        },
    )
    .absolute()
    .inset_0();

    Some(
        div()
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(12.))
            .rounded(px(12.))
            .bg(theme::glass())
            .child(field)
            .child(hue)
            .child(watcher)
            .into_any_element(),
    )
}

/// A round button showing `color` that opens the picker for `target`.
pub fn button(
    id: &'static str,
    color: u32,
    open: bool,
    target: Target,
    root: &Root,
    cx: &mut Context<Root>,
) -> AnyElement {
    let hover = root.fades.value(id);
    root.fades
        .pressable(div().id(id), id)
        .flex_none()
        .size(px(34.))
        .rounded(px(10.))
        .p(px(3.))
        .border_2()
        .border_color(theme::mix(
            theme::fade(theme::fg(), if open { 1. } else { 0. }),
            theme::fg(),
            hover * 0.6,
        ))
        .cursor_pointer()
        .opacity(root.fades.dim(id))
        .on_hover(root.fades.hover(id))
        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
            this.toggle_picker(target, cx)
        }))
        .child(
            div()
                .size_full()
                .rounded(px(6.))
                .bg(rgb(color & 0xffffff))
                .border_1()
                .border_color(theme::stroke()),
        )
        .into_any_element()
}
