//! The speed and pitch panel, opened from the button beside the equalizer: a slider for each,
//! set apart from one another, and a few presets.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, Bounds, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, Pixels,
    Point, SharedString, canvas, div, point, prelude::*, px,
};

use super::Root;
use super::slider::{self, Track};
use crate::tempo::{MAX_SEMITONES, MAX_SPEED, MIN_SPEED};
use crate::theme;

const WIDTH: f32 = 372.;
const PAD: f32 = 20.;
const ROW: f32 = 28.;
const KNOB: f32 = 16.;
const THICKNESS: f32 = 6.;
const SHOW: Duration = Duration::from_millis(220);
const HIDE: Duration = Duration::from_millis(150);
const DRIFT: f32 = 6.;
const OPEN: &str = "tempo-open";

/// Name, speed, semitones.
const PRESETS: [(&str, f32, f32); 3] = [
    ("Normal", 1., 0.),
    ("Slowed", 0.85, -3.),
    ("Nightcore", 1.25, 4.),
];

#[derive(Clone, Copy, PartialEq)]
enum Knob {
    Speed,
    Pitch,
}

#[derive(Default)]
pub struct View {
    pub open: bool,
    drag: Option<Knob>,
    speed: Rc<Cell<Bounds<Pixels>>>,
    pitch: Rc<Cell<Bounds<Pixels>>>,
    pub button: Rc<Cell<Bounds<Pixels>>>,
}

/// The speed scale is logarithmic, so slowing down and speeding up get equal room and normal
/// sits in the middle.
fn speed_at(position: f32) -> f32 {
    let raw = 2f32.powf(position.clamp(0., 1.) * 2. - 1.);
    let stepped = (raw / 0.05).round() * 0.05;
    // A little pull toward normal.
    if (stepped - 1.).abs() < 0.04 {
        1.
    } else {
        crate::tempo::clean_speed(stepped)
    }
}

fn speed_position(speed: f32) -> f32 {
    ((speed.clamp(MIN_SPEED, MAX_SPEED).log2() + 1.) / 2.).clamp(0., 1.)
}

fn pitch_at(position: f32) -> f32 {
    let raw = (position.clamp(0., 1.) * 2. - 1.) * MAX_SEMITONES;
    ((raw / 0.5).round() * 0.5).clamp(-MAX_SEMITONES, MAX_SEMITONES)
}

fn pitch_position(semitones: f32) -> f32 {
    ((semitones.clamp(-MAX_SEMITONES, MAX_SEMITONES) / MAX_SEMITONES + 1.) / 2.).clamp(0., 1.)
}

fn speed_text(speed: f32) -> String {
    format!("{speed:.2}x")
}

fn pitch_text(semitones: f32) -> String {
    if semitones == 0. {
        "0 st".into()
    } else if semitones.fract() == 0. {
        format!("{:+} st", semitones as i32)
    } else {
        format!("{semitones:+.1} st")
    }
}

impl Root {
    pub(super) fn toggle_tempo_panel(&mut self, cx: &mut Context<Self>) {
        self.tempo_view.open = !self.tempo_view.open;
        if self.tempo_view.open {
            self.eq_view.open = false;
        }
        cx.notify();
    }

    fn close_tempo_panel(&mut self, cx: &mut Context<Self>) {
        if self.tempo_view.open && self.tempo_view.drag.is_none() {
            self.tempo_view.open = false;
            cx.notify();
        }
    }

    fn set_tempo(&mut self, speed: f32, pitch: f32, save: bool, cx: &mut Context<Self>) {
        let tempo = &mut self.settings.tempo;
        tempo.speed = crate::tempo::clean_speed(speed);
        tempo.pitch = crate::tempo::clean_pitch(pitch);
        crate::tempo::set(tempo.speed, tempo.pitch);
        if save {
            self.save_settings(cx);
        }
        cx.notify();
    }

    fn press_tempo(&mut self, knob: Knob, at: Point<Pixels>, clicks: usize, cx: &mut Context<Self>) {
        self.tempo_view.drag = Some(knob);
        let tempo = self.settings.tempo;
        if clicks >= 2 {
            // A double click puts it back to normal.
            match knob {
                Knob::Speed => self.set_tempo(1., tempo.pitch, false, cx),
                Knob::Pitch => self.set_tempo(tempo.speed, 0., false, cx),
            }
            return;
        }
        self.move_tempo(at, cx);
    }

    fn move_tempo(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(knob) = self.tempo_view.drag else {
            return;
        };
        let bounds = match knob {
            Knob::Speed => self.tempo_view.speed.get(),
            Knob::Pitch => self.tempo_view.pitch.get(),
        };
        let width = f32::from(bounds.size.width).max(1.);
        let position = ((f32::from(at.x) - f32::from(bounds.origin.x)) / width).clamp(0., 1.);
        let tempo = self.settings.tempo;
        match knob {
            Knob::Speed => self.set_tempo(speed_at(position), tempo.pitch, false, cx),
            Knob::Pitch => self.set_tempo(tempo.speed, pitch_at(position), false, cx),
        }
    }

    fn release_tempo(&mut self, cx: &mut Context<Self>) {
        if self.tempo_view.drag.take().is_some() {
            self.save_settings(cx);
            cx.notify();
        }
    }
}

pub fn button_icon(root: &Root) -> Option<gpui::Rgba> {
    (root.tempo_view.open || root.settings.tempo != crate::settings::TempoSettings::default())
        .then(theme::accent)
}

#[allow(clippy::too_many_arguments)]
fn slider_row(
    id: &'static str,
    title: &'static str,
    value: String,
    position: f32,
    normal: f32,
    changed: bool,
    knob: Knob,
    store: Rc<Cell<Bounds<Pixels>>>,
    cx: &mut Context<Root>,
) -> AnyElement {
    let inner = WIDTH - 2. * PAD;
    let center = (ROW - KNOB) / 2.;
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(13.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(crate::i18n::tr(title)),
                )
                .child(
                    div()
                        .font_weight(if changed {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if changed {
                            theme::accent()
                        } else {
                            theme::fg_2()
                        })
                        .child(value),
                ),
        )
        .child(
            div()
                .id(id)
                .relative()
                .w_full()
                .h(px(ROW))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.press_tempo(knob, event.position, event.click_count.max(1), cx);
                    }),
                )
                .child(slider::track(
                    Track {
                        progress: position,
                        thickness: THICKNESS,
                        offset: 0.,
                        base: theme::glass_hover(),
                        fill: theme::accent(),
                        vertical: false,
                    },
                    store,
                ))
                // The mark for normal.
                .child(
                    div()
                        .absolute()
                        .top(px(center + 2.))
                        .left(px(normal * inner - 1.))
                        .w(px(2.))
                        .h(px(KNOB - 4.))
                        .rounded_full()
                        .bg(theme::dim_3()),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(center))
                        .left(px(position * inner - KNOB / 2.))
                        .size(px(KNOB))
                        .rounded_full()
                        .bg(gpui::rgb(0xffffff))
                        .shadow(vec![gpui::BoxShadow {
                            color: gpui::hsla(0., 0., 0., 0.25),
                            offset: point(px(0.), px(1.)),
                            blur_radius: px(3.),
                            spread_radius: px(0.),
                            inset: false,
                        }]),
                ),
        )
        .into_any_element()
}

fn chip(
    name: &'static str,
    speed: f32,
    pitch: f32,
    root: &Root,
    cx: &mut Context<Root>,
) -> AnyElement {
    let tempo = root.settings.tempo;
    let active = tempo.speed == speed && tempo.pitch == pitch;
    let key = SharedString::from(format!("tempo-chip-{name}"));
    let hover = root.fades.value(&key);
    let target = if active { 1. } else { 0. };
    let pick = format!("{key}-on");
    root.fades
        .glide(pick.clone(), target, Duration::from_millis(220), target);
    let picked = root.fades.value_or(&pick, target);
    let idle = theme::mix(theme::glass(), theme::glass_hover(), hover);
    root.fades
        .pressable(div().id(key.clone()), &key)
        .h(px(30.))
        .px(px(13.))
        .flex()
        .items_center()
        .rounded_full()
        .cursor_pointer()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .bg(theme::mix(idle, theme::fg(), picked))
        .text_color(theme::mix(theme::fg(), theme::bg(), picked))
        .on_hover(root.fades.hover(key))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.set_tempo(speed, pitch, true, cx)
        }))
        .child(crate::i18n::tr(name))
        .into_any_element()
}

pub fn render(root: &Root, cx: &mut Context<Root>) -> Option<AnyElement> {
    let open = root.tempo_view.open;
    root.fades.glide(
        OPEN,
        if open { 1. } else { 0. },
        if open { SHOW } else { HIDE },
        0.,
    );
    let shown = root.fades.value_or(OPEN, 0.);
    if !open && shown <= 0.01 {
        return None;
    }
    let eased = 1. - (1. - shown).powi(3);
    let tempo = root.settings.tempo;
    let normal = tempo == crate::settings::TempoSettings::default();

    let button = root.tempo_view.button.get();
    let corner = point(
        button.right(),
        button.top() - px(12. - DRIFT * (1. - eased)),
    );

    let subtitle = if normal {
        crate::i18n::tr("Normal").to_owned()
    } else {
        format!("{} · {}", speed_text(tempo.speed), pitch_text(tempo.pitch))
    };

    let header = div()
        .flex()
        .flex_col()
        .child(
            div()
                .text_size(px(17.))
                .line_height(px(22.))
                .font_weight(FontWeight::BOLD)
                .child(crate::i18n::tr("Speed & pitch")),
        )
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(theme::fg_2())
                .truncate()
                .child(subtitle),
        );

    let rows = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(slider_row(
            "tempo-speed",
            "Speed",
            speed_text(tempo.speed),
            speed_position(tempo.speed),
            speed_position(1.),
            tempo.speed != 1.,
            Knob::Speed,
            root.tempo_view.speed.clone(),
            cx,
        ))
        .child(slider_row(
            "tempo-pitch",
            "Pitch",
            pitch_text(tempo.pitch),
            pitch_position(tempo.pitch),
            pitch_position(0.),
            tempo.pitch != 0.,
            Knob::Pitch,
            root.tempo_view.pitch.clone(),
            cx,
        ));

    let chips = div()
        .flex()
        .flex_wrap()
        .gap(px(8.))
        .children(
            PRESETS
                .iter()
                .map(|(name, speed, pitch)| chip(*name, *speed, *pitch, root, cx)),
        );

    // Mouse listeners last one frame, so they are added again on every paint while a slider
    // is held, as the equalizer and the volume do.
    let held = root.tempo_view.drag.is_some();
    let entity = cx.weak_entity();
    let watcher = canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            if held {
                slider::follow(
                    window,
                    entity.clone(),
                    |this, at, cx| this.move_tempo(at, cx),
                    |this, cx| this.release_tempo(cx),
                );
            }
        },
    )
    .absolute()
    .inset_0();

    Some(
        gpui::deferred(
            gpui::anchored()
                .position(corner)
                .anchor(gpui::Anchor::BottomRight)
                .snap_to_window_with_margin(px(12.))
                .child(
                    div()
                        .id("tempo-panel")
                        .occlude()
                        .relative()
                        .w(px(WIDTH))
                        .p(px(PAD))
                        .rounded(px(22.))
                        .overflow_hidden()
                        .opacity(eased)
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                            // The button toggles it itself.
                            if !this.tempo_view.button.get().contains(&event.position) {
                                this.close_tempo_panel(cx)
                            }
                        }))
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(px(22.))
                                .bg(theme::player())
                                .border_1()
                                .border_color(theme::stroke())
                                .shadow_lg(),
                        )
                        .child(watcher)
                        .child(header)
                        .child(rows)
                        .child(chips),
                ),
        )
        .with_priority(2)
        .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_round_trip_and_snap_to_normal() {
        assert_eq!(speed_at(speed_position(1.)), 1.);
        assert_eq!(speed_at(0.), MIN_SPEED);
        assert_eq!(speed_at(1.), MAX_SPEED);
        assert_eq!(speed_at(speed_position(1.25)), 1.25);
        assert_eq!(pitch_at(pitch_position(0.)), 0.);
        assert_eq!(pitch_at(pitch_position(-3.)), -3.);
        assert_eq!(pitch_at(0.), -MAX_SEMITONES);
        assert_eq!(pitch_text(4.), "+4 st");
        assert_eq!(pitch_text(-2.5), "-2.5 st");
        assert_eq!(speed_text(1.), "1.00x");
    }
}
