//! The Winamp-style mini player: a small borderless window drawn from a classic Winamp 2 skin
//! (.wsz). It controls the same playback as the main window, can be dragged anywhere and pinned
//! above other windows. The D button of the clutter bar goes round the sizes, 1x to 4x the
//! original Winamp size. The EQ and PL buttons stack the skin's equalizer and playlist under the
//! player, inside the same window, which grows to hold them. The skin can be swapped in
//! Settings > Mini player.
//!
//! Layout and sprite positions follow Winamp 2 skins (the same coordinates Webamp uses). Every
//! window here does its own hit testing in skin pixels, so the buttons keep working at any size.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, Context, Entity, Global, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ObjectFit, Pixels, Point, Render, ScrollEvent, StyledImage, WeakEntity, Window,
    CursorStyle, WindowBackgroundAppearance, WindowBounds, WindowControlArea, WindowHandle, WindowKind,
    WindowOptions, canvas, div, fill, img, point, prelude::*, px, size,
};

use super::Root;
use crate::scope::{self, BARS};
use crate::skin::{self, Skin};

const WIDTH: f32 = 275.;
const HEIGHT: f32 = 116.;
const SHADE: f32 = 14.;
/// The playlist window's default height; Winamp's is a bit more than twice the player's.
const LIST_HEIGHT: f32 = 232.;
/// The playlist grows and shrinks a row of the frame's side tiles at a time, 29 skin pixels.
const LIST_MIN: f32 = 116.;
const LIST_STEP: f32 = 29.;
const LIST_MAX: f32 = 116. + 29. * 20.;
/// The corner of the playlist that is dragged to resize it.
const GRIP: f32 = 20.;
const MAX_SCALE: u32 = 4;
/// Where the position bar and the volume slider sit in the skin, and how big their knobs are.
const POS: (f32, f32, f32) = (16., 72., 248.);
const POS_KNOB: f32 = 29.;
const VOL: (f32, f32, f32) = (107., 57., 68.);
const VOL_KNOB: f32 = 14.;
const ROW: f32 = 13.;

/// Playlist rows that fit between the title bar and the bottom frame of a playlist `height` skin
/// pixels tall.
fn rows_for(height: f32) -> usize {
    (((height - 61.) / ROW).floor() as usize).max(1)
}

/// A height snapped to the playlist's steps and kept within its limits.
fn snap_list(height: f32) -> f32 {
    let steps = ((height - LIST_MIN) / LIST_STEP).round();
    (LIST_MIN + steps * LIST_STEP).clamp(LIST_MIN, LIST_MAX)
}
/// The rolled-up equalizer's volume slider along its title bar, and how wide its knob is.
const SHADE_VOLUME: (f32, f32, f32, f32) = (61., 4., 97., 7.);
const SHADE_THUMB: f32 = 3.;
/// Where its balance slider is. The app has no balance, so the knob only sits in the middle.
const SHADE_BALANCE: (f32, f32, f32, f32) = (164., 4., 43., 7.);

/// Where the equalizer's ten Winamp slots hold the app's eight bands (the other two are drawn
/// in between, for show).
const SLOTS: [Option<usize>; 10] = [
    Some(0),
    Some(1),
    Some(2),
    None,
    Some(3),
    Some(4),
    Some(5),
    Some(6),
    None,
    Some(7),
];

struct MiniWindow(WindowHandle<MiniPlayer>);

impl Global for MiniWindow {}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Btn {
    Prev,
    Play,
    Pause,
    Stop,
    Next,
    Eject,
    Shuffle,
    Repeat,
    Equalizer,
    Playlist,
    Menu,
    Minimize,
    Shade,
    Close,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Drag {
    Seek,
    Volume,
}

#[derive(Default)]
struct Snap {
    text: String,
    has: bool,
    playing: bool,
    position: u64,
    duration: u64,
    volume: f32,
    shuffle: bool,
    repeat: bool,
}

/// One clickable sprite button, in skin pixels.
#[derive(Clone, Copy)]
struct Spec {
    button: Btn,
    at: (f32, f32),
    size: (f32, f32),
    sheet: &'static str,
    up: (u32, u32),
    down: (u32, u32),
    /// Drawn pressed while it is switched on (pin, shuffle, repeat, EQ, PL).
    lit: bool,
}

fn inside(rect: (f32, f32, f32, f32), x: f32, y: f32) -> bool {
    x >= rect.0 && x < rect.0 + rect.2 && y >= rect.1 && y < rect.1 + rect.3
}

/// One sprite cut from the skin, drawn at a position given in skin pixels.
fn sprite(
    skin: &Skin,
    scale: u32,
    sheet: &'static str,
    source: (u32, u32, u32, u32),
    at: (f32, f32),
) -> Option<AnyElement> {
    let k = scale as f32;
    let image = skin.sprite_at(sheet, source.0, source.1, source.2, source.3, scale)?;
    Some(
        img(image)
            .absolute()
            .left(px(at.0 * k))
            .top(px(at.1 * k))
            .w(px(source.2 as f32 * k))
            .h(px(source.3 as f32 * k))
            .object_fit(ObjectFit::Fill)
            .into_any_element(),
    )
}

/// Text in the skin's own bitmap font (5 by 6 pixels per character).
fn bitmap_text(skin: &Skin, scale: u32, text: &[char], at: (f32, f32)) -> Vec<AnyElement> {
    text.iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let (column, row) = glyph(*c);
            sprite(
                skin,
                scale,
                "text",
                (column * 5, row * 6, 5, 6),
                (at.0 + i as f32 * 5., at.1),
            )
        })
        .collect()
}

/// Where a character sits in the skin's text.bmp (5 by 6 pixels per character). Characters the
/// font does not have are drawn as a space, which has the font's own background.
fn glyph(c: char) -> (u32, u32) {
    let c = c.to_uppercase().next().unwrap_or(c);
    match c {
        'A'..='Z' => (c as u32 - 'A' as u32, 0),
        '"' => (26, 0),
        '@' => (27, 0),
        '0'..='9' => (c as u32 - '0' as u32, 1),
        '.' => (11, 1),
        ':' => (12, 1),
        '…' => (10, 1),
        '(' => (13, 1),
        ')' => (14, 1),
        '-' => (15, 1),
        '\'' | '`' => (16, 1),
        '!' => (17, 1),
        '_' => (18, 1),
        '+' => (19, 1),
        '\\' => (20, 1),
        '/' => (21, 1),
        '[' | '{' | '<' => (22, 1),
        ']' | '}' | '>' => (23, 1),
        '^' => (24, 1),
        '&' => (25, 1),
        '%' => (26, 1),
        ',' => (27, 1),
        '=' => (28, 1),
        '$' => (29, 1),
        '#' => (30, 1),
        'Å' => (0, 2),
        'Ö' => (1, 2),
        'Ä' => (2, 2),
        '?' => (3, 2),
        '*' => (4, 2),
        _ => (30, 0),
    }
}

fn color(rgb: [u8; 3]) -> Hsla {
    Hsla::from(gpui::rgb(
        ((rgb[0] as u32) << 16) | ((rgb[1] as u32) << 8) | rgb[2] as u32,
    ))
}

fn clock(ms: u64) -> String {
    let seconds = ms / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// What a button does to playback. Shared by the player and the playlist's little buttons.
fn drive(root: &mut Root, button: Btn, cx: &mut Context<Root>) {
    match button {
        Btn::Prev => root.previous(cx),
        Btn::Next => root.next(cx),
        Btn::Play => {
            if !root.status.playing || root.status.ended {
                root.toggle(cx);
            }
        }
        Btn::Pause => root.toggle(cx),
        Btn::Stop => {
            if root.status.playing {
                root.toggle(cx);
            }
            root.seek(0., cx);
        }
        Btn::Shuffle => root.toggle_shuffle(cx),
        Btn::Repeat => root.cycle_repeat(cx),
        Btn::Eject => {
            if let Some(hwnd) = root.hwnd {
                crate::native::show(hwnd);
            }
        }
        _ => {}
    }
}

/// Keeps the window at a whole multiple of the skin's size. The window is as tall as the player
/// plus the equalizer and the playlist when they are open, like Winamp's docked stack, and it is
/// not resized by hand: the size changes with the D button in the clutter bar.
struct Sizing {
    scale: u32,
    seen: (i32, i32),
    changed: Instant,
    /// The last size asked of the window and when, so a refused request is not repeated every frame.
    asked: Option<((i32, i32), Instant)>,
    /// The display scale the window was last on (0 before the first frame), and the one before
    /// it with the moment it changed. See `follow`.
    factor: f32,
    before: Option<(f32, Instant)>,
    held: Option<Held>,
}

/// What a window parked across two displays was holding when it stopped resizing.
#[derive(Clone, Copy)]
struct Held {
    factor: f32,
    target: (i32, i32),
    origin: Point<Pixels>,
}

/// A display scale change that undoes the one before within this long is the window's own resize
/// carrying it over the seam between two displays, not the user.
const FLIP: Duration = Duration::from_secs(1);

impl Sizing {
    fn new(scale: u32) -> Self {
        Self {
            scale: scale.clamp(1, MAX_SCALE),
            seen: (0, 0),
            changed: Instant::now(),
            asked: None,
            factor: 0.,
            before: None,
            held: None,
        }
    }

    fn settled(&self) -> bool {
        self.changed.elapsed() > Duration::from_millis(600)
    }

    /// Makes the next frame fit the window to the stack at once.
    fn fit_now(&mut self) {
        self.changed = Instant::now()
            .checked_sub(Duration::from_secs(1))
            .unwrap_or_else(Instant::now);
        self.asked = None;
    }

    /// Goes round the sizes, 1x to 4x.
    fn next(&mut self) {
        self.scale = self.scale % MAX_SCALE + 1;
        self.changed = Instant::now();
        self.fit_now();
    }

    /// Call every frame with the size of the whole stack in skin pixels. Fits the window to it
    /// and returns the scale to draw at.
    ///
    /// A window lying across two displays of different scale must not be resized back and forth.
    /// Fitting it can carry most of it over to the other display, which changes the scale, which
    /// asks for another fit, and so on forever. When a scale change undoes the previous one that
    /// quickly, the window keeps the size it has until it is moved, the scale changes again or
    /// the size it should have changes.
    fn follow(&mut self, window: &mut Window, base: (f32, f32)) -> u32 {
        let factor = window.scale_factor();
        let origin = window.bounds().origin;
        let same = |a: f32, b: f32| (a - b).abs() < 1e-3;
        let (want_w, want_h) = (base.0 * self.scale as f32, base.1 * self.scale as f32);
        let target = (want_w.round() as i32, want_h.round() as i32);
        if let Some(held) = self.held {
            let moved = f32::from(origin.x - held.origin.x).abs() > 2.
                || f32::from(origin.y - held.origin.y).abs() > 2.;
            if !moved && same(factor, held.factor) && target == held.target {
                return self.scale;
            }
            self.held = None;
            self.before = None;
        }
        if self.factor == 0. {
            self.factor = factor;
        } else if !same(factor, self.factor) {
            let flipped = self
                .before
                .is_some_and(|(before, at)| same(before, factor) && at.elapsed() < FLIP);
            if flipped {
                self.held = Some(Held {
                    factor,
                    target,
                    origin,
                });
                self.factor = factor;
                return self.scale;
            }
            self.before = Some((self.factor, Instant::now()));
            self.factor = factor;
        }
        let view = window.viewport_size();
        let (width, height) = (f32::from(view.width), f32::from(view.height));
        let seen = (width.round() as i32, height.round() as i32);
        if seen != self.seen {
            self.seen = seen;
            self.changed = Instant::now();
        }
        if ((width - want_w).abs() > 1.5 || (height - want_h).abs() > 1.5)
            && self
                .asked
                .is_none_or(|(old, at)| old != target || at.elapsed() > Duration::from_millis(500))
        {
            window.resize(size(px(want_w), px(want_h)));
            self.asked = Some((target, Instant::now()));
        }
        self.scale
    }
}

pub struct MiniPlayer {
    root: WeakEntity<Root>,
    pub(super) skin: Arc<Skin>,
    hwnd: Option<isize>,
    pinned: bool,
    /// Whether the window is left out of screen captures (streamer mode).
    concealed: bool,
    shaded: bool,
    pressed: Option<Btn>,
    drag: Option<Drag>,
    /// Where the position knob is while it is being dragged (0 to 1).
    seek: Option<f32>,
    /// Where the volume knob is while it is being dragged (0 to 1).
    level: Option<f32>,
    started: Instant,
    origin: Point<Pixels>,
    moved: Option<Instant>,
    size: Sizing,
    /// The equalizer and the playlist: views stacked under the player inside this same window.
    eq: Option<Entity<Panel>>,
    pl: Option<Entity<Panel>>,
    /// Whether each is rolled up to its title bar, and the playlist's height in skin pixels when
    /// it is not.
    eq_shaded: bool,
    pl_shaded: bool,
    pl_height: f32,
    /// What the window was last cut to, so the shape is only rebuilt when it would change.
    shape: Option<ShapeKey>,
    /// The analyser's bars and the peaks that fall after them, 0 to 1.
    bars: [f32; BARS],
    peaks: [f32; BARS],
    /// How much had been played at the analyser's last step.
    heard: usize,
}

/// Everything the window's cut-out shape depends on.
#[derive(Clone, Copy, PartialEq, Eq)]
struct ShapeKey {
    skin: usize,
    scale: u32,
    /// The display scale, in thousandths.
    factor: u32,
    shaded: bool,
    /// `Some(rolled up)` for each panel that is open.
    eq: Option<bool>,
    pl: Option<bool>,
    list: u32,
}

impl MiniPlayer {
    fn new(
        root: WeakEntity<Root>,
        skin: Arc<Skin>,
        hwnd: Option<isize>,
        pinned: bool,
        scale: u32,
        panels: (bool, bool, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_window_bounds(window, |this, window, _| {
            let origin = window.bounds().origin;
            if origin != this.origin {
                this.origin = origin;
                this.moved = Some(Instant::now());
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let mut wait = Duration::from_millis(100);
            loop {
                cx.background_executor().timer(wait).await;
                let Ok(next) = this.update(cx, |this, cx| this.tick(cx)) else {
                    break;
                };
                wait = next;
            }
        })
        .detach();
        Self {
            root,
            skin,
            hwnd,
            pinned,
            concealed: false,
            shaded: false,
            pressed: None,
            drag: None,
            seek: None,
            level: None,
            started: Instant::now(),
            origin: window.bounds().origin,
            moved: None,
            size: Sizing::new(scale),
            eq: None,
            pl: None,
            eq_shaded: panels.0,
            pl_shaded: panels.1,
            pl_height: snap_list(panels.2),
            shape: None,
            bars: [0.; BARS],
            peaks: [0.; BARS],
            heard: 0,
        }
    }

    /// Moves the analyser on a step. It stays as it is while paused.
    fn animate(&mut self) {
        let written = scope::written();
        let fresh = if written != self.heard { scope::bars() } else { [0.; BARS] };
        self.heard = written;
        for ((bar, peak), new) in self.bars.iter_mut().zip(&mut self.peaks).zip(fresh) {
            *bar = new.max(*bar - 0.09);
            *peak = bar.max(*peak - 0.025);
        }
    }

    /// Winamp's spectrum analyser, 76 by 16 skin pixels, in the skin's colors.
    fn analyser(&self, scale: u32) -> AnyElement {
        let colors = self.skin.vis;
        let (bars, peaks) = (self.bars, self.peaks);
        let k = scale as f32;
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let mut block = |x: usize, y: usize, w: usize, h: usize, rgb: [u8; 3]| {
                    let from = point(
                        bounds.origin.x + px(x as f32 * k),
                        bounds.origin.y + px(y as f32 * k),
                    );
                    let area = Bounds::new(from, size(px(w as f32 * k), px(h as f32 * k)));
                    window.paint_quad(fill(area, color(rgb)));
                };
                block(0, 0, 76, 16, colors[0]);
                for y in (1..16).step_by(2) {
                    for x in (0..76).step_by(2) {
                        block(x, y, 1, 1, colors[1]);
                    }
                }
                for (i, (bar, peak)) in bars.iter().zip(peaks).enumerate() {
                    for row in 16 - (bar * 16.).round() as usize..16 {
                        block(i * 4, row, 3, 1, colors[2 + row]);
                    }
                    let top = (peak * 16.).round() as usize;
                    if top > 0 {
                        block(i * 4, 16 - top, 3, 1, colors[23]);
                    }
                }
            },
        )
        .absolute()
        .left(px(24. * k))
        .top(px(43. * k))
        .w(px(76. * k))
        .h(px(16. * k))
        .into_any_element()
    }

    /// Redraws a few times a second for the clock and the title, follows the "Always on top"
    /// setting, and remembers where the window was left and how big it is.
    /// Returns how long to wait before the next step: shorter while the analyser is moving.
    fn tick(&mut self, cx: &mut Context<Self>) -> Duration {
        let idle = Duration::from_millis(100);
        let Some(root) = self.root.upgrade() else {
            return idle;
        };
        // Streamer mode can be switched while this window is open. A refused change is retried.
        let streamer = root.read(cx).settings.general.streamer_mode;
        if streamer != self.concealed
            && let Some(hwnd) = self.hwnd
            && crate::native::protect(hwnd, streamer)
        {
            self.concealed = streamer;
        }
        let moving = root.read(cx).status.playing && !self.shaded;
        if moving {
            self.animate();
        }
        let pinned = root.read(cx).settings.mini.pinned;
        if pinned != self.pinned {
            self.pinned = pinned;
            if let Some(hwnd) = self.hwnd {
                crate::native::set_topmost(hwnd, pinned);
            }
        }
        let scale = self.size.scale;
        if self.size.settled() && root.read(cx).settings.mini.scale != scale {
            root.update(cx, |root, cx| {
                root.settings.mini.scale = scale;
                root.save_settings(cx);
            });
        }
        let panels = (self.eq_shaded, self.pl_shaded, self.pl_height as u32);
        let saved = {
            let mini = &root.read(cx).settings.mini;
            (mini.eq_shaded, mini.playlist_shaded, mini.playlist_height)
        };
        if self.size.settled() && panels != saved {
            root.update(cx, |root, cx| {
                let mini = &mut root.settings.mini;
                mini.eq_shaded = panels.0;
                mini.playlist_shaded = panels.1;
                mini.playlist_height = panels.2;
                root.save_settings(cx);
            });
        }
        if let Some(at) = self.moved
            && at.elapsed() > Duration::from_millis(600)
        {
            self.moved = None;
            let (x, y) = (f32::from(self.origin.x), f32::from(self.origin.y));
            root.update(cx, |root, cx| {
                root.settings.mini.x = Some(x);
                root.settings.mini.y = Some(y);
                root.save_settings(cx);
            });
        }
        cx.notify();
        if moving { Duration::from_millis(40) } else { idle }
    }

    fn snapshot(&self, cx: &App) -> Snap {
        let Some(root) = self.root.upgrade() else {
            return Snap::default();
        };
        let root = root.read(cx);
        let item = root
            .now
            .as_ref()
            .and_then(|now| now.queue.get(now.index));
        let text = item
            .map(|item| {
                if item.subtitle.is_empty() {
                    item.title.clone()
                } else {
                    format!("{} - {}", item.subtitle, item.title)
                }
            })
            .unwrap_or_default();
        let status = root.status;
        let elapsed = root.status_at.elapsed().as_millis() as u64;
        let position = if status.playing {
            (status.position_ms + elapsed).min(status.duration_ms.max(status.position_ms))
        } else {
            status.position_ms
        };
        Snap {
            text,
            has: item.is_some(),
            playing: status.playing,
            position,
            duration: status.duration_ms,
            volume: root.volume.level().clamp(0., 1.),
            shuffle: root.shuffle,
            repeat: root.repeat != super::Repeat::Off,
        }
    }

    /// A mouse position in skin pixels.
    fn local(&self, at: Point<Pixels>) -> (f32, f32) {
        let k = self.size.scale as f32;
        (f32::from(at.x) / k, f32::from(at.y) / k)
    }

    /// Every button in the window, in skin pixels. Used for drawing and for clicking.
    fn specs(&self, snap: &Snap, eq_open: bool, pl_open: bool) -> Vec<Spec> {
        let mut list = Vec::new();
        if !self.shaded {
            let transport = |button, at: f32, x: u32| Spec {
                button,
                at: (at, 88.),
                size: (23., 18.),
                sheet: "cbuttons",
                up: (x, 0),
                down: (x, 18),
                lit: false,
            };
            list.push(transport(Btn::Prev, 16., 0));
            list.push(transport(Btn::Play, 39., 23));
            list.push(transport(Btn::Pause, 62., 46));
            list.push(transport(Btn::Stop, 85., 69));
            let mut next = transport(Btn::Next, 108., 92);
            next.size.0 = 22.;
            list.push(next);
            list.push(Spec {
                button: Btn::Eject,
                at: (136., 89.),
                size: (22., 16.),
                sheet: "cbuttons",
                up: (114, 0),
                down: (114, 16),
                lit: false,
            });
            // Shuffle and repeat show their lit sprites while they are on.
            let (up, down) = if snap.shuffle { (30, 45) } else { (0, 15) };
            list.push(Spec {
                button: Btn::Shuffle,
                at: (164., 89.),
                size: (47., 15.),
                sheet: "shufrep",
                up: (28, up),
                down: (28, down),
                lit: false,
            });
            let (up, down) = if snap.repeat { (30, 45) } else { (0, 15) };
            list.push(Spec {
                button: Btn::Repeat,
                at: (210., 89.),
                size: (28., 15.),
                sheet: "shufrep",
                up: (0, up),
                down: (0, down),
                lit: false,
            });
            // The equalizer and playlist buttons stay lit while their windows are open.
            let (up, down) = if eq_open { (73, 73) } else { (61, 61) };
            list.push(Spec {
                button: Btn::Equalizer,
                at: (219., 58.),
                size: (23., 12.),
                sheet: "shufrep",
                up: (0, up),
                down: (46, down),
                lit: false,
            });
            let (up, down) = if pl_open { (73, 73) } else { (61, 61) };
            list.push(Spec {
                button: Btn::Playlist,
                at: (242., 58.),
                size: (23., 12.),
                sheet: "shufrep",
                up: (23, up),
                down: (69, down),
                lit: false,
            });
        }
        let bar = |button, x: f32, up: (u32, u32), down: (u32, u32), lit| Spec {
            button,
            at: (x, 3.),
            size: (9., 9.),
            sheet: "titlebar",
            up,
            down,
            lit,
        };
        // The menu button doubles as the pin: it stays pressed while the window is pinned.
        list.push(bar(Btn::Menu, 6., (0, 0), (0, 9), self.pinned));
        list.push(bar(Btn::Minimize, 244., (9, 0), (9, 9), false));
        list.push(bar(Btn::Shade, 254., (0, 18), (9, 18), false));
        list.push(bar(Btn::Close, 264., (18, 0), (18, 9), false));
        list
    }

    fn button_at(&self, x: f32, y: f32, snap: &Snap) -> Option<Btn> {
        self.specs(snap, false, false)
            .into_iter()
            .find(|spec| inside((spec.at.0, spec.at.1, spec.size.0, spec.size.1), x, y))
            .map(|spec| spec.button)
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let (x, y) = self.local(event.position);
        // The D of the clutter bar goes round the sizes, 1x to 4x.
        if !self.shaded && inside((10., 47., 8., 8.), x, y) {
            self.size.next();
            cx.notify();
            return;
        }
        // Its A keeps the window on top.
        if !self.shaded && inside((10., 33., 8., 7.), x, y) {
            self.toggle_pin(cx);
            return;
        }
        let snap = self.snapshot(cx);
        if let Some(button) = self.button_at(x, y, &snap) {
            self.pressed = Some(button);
            cx.notify();
            return;
        }
        if self.shaded {
            return;
        }
        if inside((POS.0, POS.1, POS.2, 10.), x, y) {
            if snap.has {
                self.drag = Some(Drag::Seek);
                self.track(x, cx);
            }
        } else if inside((VOL.0, VOL.1, VOL.2, 13.), x, y) {
            self.drag = Some(Drag::Volume);
            self.track(x, cx);
        }
    }

    /// A button fires when the mouse is let go while still over the button it went down on.
    fn mouse_up(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(button) = self.pressed.take() {
            let (x, y) = self.local(event.position);
            let snap = self.snapshot(cx);
            if self.button_at(x, y, &snap) == Some(button) {
                self.press(button, window, cx);
            }
        }
        self.release(cx);
    }

    fn press(&mut self, button: Btn, window: &mut Window, cx: &mut Context<Self>) {
        match button {
            Btn::Menu => self.toggle_pin(cx),
            Btn::Minimize => window.minimize_window(),
            Btn::Shade => {
                self.shaded = !self.shaded;
                self.size.fit_now();
                cx.notify();
            }
            Btn::Close => window.remove_window(),
            Btn::Equalizer => self.toggle_panel(Kind::Equalizer, cx),
            Btn::Playlist => self.toggle_panel(Kind::Playlist, cx),
            other => {
                let Some(root) = self.root.upgrade() else {
                    return;
                };
                root.update(cx, |root, cx| drive(root, other, cx));
            }
        }
    }

    fn toggle_pin(&mut self, cx: &mut Context<Self>) {
        self.pinned = !self.pinned;
        let pinned = self.pinned;
        if let Some(hwnd) = self.hwnd {
            crate::native::set_topmost(hwnd, pinned);
        }
        if let Some(root) = self.root.upgrade() {
            root.update(cx, |root, cx| {
                root.settings.mini.pinned = pinned;
                root.save_settings(cx);
            });
        }
        cx.notify();
    }

    /// Opens the equalizer or the playlist under the player, or closes it when it is open. They
    /// are part of this window, which grows to hold them.
    fn toggle_panel(&mut self, kind: Kind, cx: &mut Context<Self>) {
        let open = match kind {
            Kind::Equalizer => self.eq.is_some(),
            Kind::Playlist => self.pl.is_some(),
        };
        if open {
            self.close_panel(kind, cx);
            return;
        }
        let root = self.root.clone();
        let mini = cx.entity().downgrade();
        let panel = cx.new(|cx| Panel::new(kind, root, mini, cx));
        match kind {
            Kind::Equalizer => self.eq = Some(panel),
            Kind::Playlist => self.pl = Some(panel),
        }
        self.size.fit_now();
        cx.notify();
    }

    fn close_panel(&mut self, kind: Kind, cx: &mut Context<Self>) {
        match kind {
            Kind::Equalizer => self.eq = None,
            Kind::Playlist => self.pl = None,
        }
        self.size.fit_now();
        cx.notify();
    }

    /// Whether a panel is rolled up to its title bar.
    fn panel_shaded(&self, kind: Kind) -> bool {
        match kind {
            Kind::Equalizer => self.eq_shaded,
            Kind::Playlist => self.pl_shaded,
        }
    }

    /// A panel's height in skin pixels as it is now.
    fn panel_height(&self, kind: Kind) -> f32 {
        match (kind, self.panel_shaded(kind)) {
            (_, true) => SHADE,
            (Kind::Equalizer, false) => HEIGHT,
            (Kind::Playlist, false) => self.pl_height,
        }
    }

    /// Rolls the equalizer or the playlist up to its title bar, or back down.
    fn toggle_shade(&mut self, kind: Kind, cx: &mut Context<Self>) {
        match kind {
            Kind::Equalizer => self.eq_shaded = !self.eq_shaded,
            Kind::Playlist => self.pl_shaded = !self.pl_shaded,
        }
        self.size.fit_now();
        cx.notify();
    }

    /// Sets the playlist's height, snapped to its steps.
    fn set_list_height(&mut self, height: f32, cx: &mut Context<Self>) {
        let height = snap_list(height);
        if height != self.pl_height {
            self.pl_height = height;
            self.size.fit_now();
            cx.notify();
        }
    }

    /// The player's height in skin pixels, and the whole stack's with the open panels.
    fn heights(&self) -> (f32, f32) {
        let main = if self.shaded { SHADE } else { HEIGHT };
        let mut stack = main;
        if self.eq.is_some() {
            stack += self.panel_height(Kind::Equalizer);
        }
        if self.pl.is_some() {
            stack += self.panel_height(Kind::Playlist);
        }
        (main, stack)
    }

    /// Where a panel starts in the window, in skin pixels.
    fn panel_top(&self, kind: Kind) -> f32 {
        let (main, _) = self.heights();
        match kind {
            Kind::Equalizer => main,
            Kind::Playlist if self.eq.is_some() => main + self.panel_height(Kind::Equalizer),
            Kind::Playlist => main,
        }
    }

    /// Cuts the window to the skin's shape. A skin with a region.txt is not a rectangle: what its
    /// regions leave out is see-through and clicks fall through it. The player and the equalizer
    /// have their own shapes, the playlist is always a whole rectangle.
    fn apply_shape(&mut self, window: &Window, scale: u32) {
        let Some(hwnd) = self.hwnd else {
            return;
        };
        let factor = window.scale_factor();
        let key = ShapeKey {
            skin: Arc::as_ptr(&self.skin) as usize,
            scale,
            factor: (factor * 1000.).round() as u32,
            shaded: self.shaded,
            eq: self.eq.is_some().then_some(self.eq_shaded),
            pl: self.pl.is_some().then_some(self.pl_shaded),
            list: self.pl_height as u32,
        };
        if self.shape == Some(key) {
            return;
        }
        self.shape = Some(key);
        let regions = &self.skin.regions;
        // The windows from the top down: where each starts, how tall it is and its shape.
        let mut stack: Vec<(f32, f32, Option<&skin::Mask>)> = Vec::new();
        let main = if self.shaded { SHADE } else { HEIGHT };
        let mask = if self.shaded { &regions.shade } else { &regions.normal };
        stack.push((0., main, mask.as_ref()));
        let mut top = main;
        if self.eq.is_some() {
            let height = self.panel_height(Kind::Equalizer);
            let mask = if self.eq_shaded {
                &regions.equalizer_shade
            } else {
                &regions.equalizer
            };
            stack.push((top, height, mask.as_ref()));
            top += height;
        }
        if self.pl.is_some() {
            stack.push((top, self.panel_height(Kind::Playlist), None));
        }
        if stack.iter().all(|(_, _, mask)| mask.is_none()) {
            crate::native::set_window_shape(hwnd, &[]);
            return;
        }
        let unit = scale as f32 * factor;
        let at = |value: f32| (value * unit).round() as i32;
        let mut rects: Vec<(i32, i32, i32, i32)> = Vec::new();
        for (top, height, mask) in stack {
            let Some(mask) = mask else {
                rects.push((0, at(top), at(WIDTH), at(top + height)));
                continue;
            };
            // Rows with the same visible spans go together as one rectangle each.
            let rows = (height as u32).min(mask.height);
            let mut y = 0;
            while y < rows {
                let spans = mask.spans(y);
                let mut end = y + 1;
                while end < rows && mask.spans(end) == spans {
                    end += 1;
                }
                for &(from, to) in spans {
                    rects.push((
                        at(from as f32),
                        at(top + y as f32),
                        at(to as f32),
                        at(top + end as f32),
                    ));
                }
                y = end;
            }
        }
        crate::native::set_window_shape(hwnd, &rects);
    }

    /// Follows the mouse while the position bar or the volume slider is held. `x` is in skin
    /// pixels.
    fn track(&mut self, x: f32, cx: &mut Context<Self>) {
        match self.drag {
            Some(Drag::Seek) => {
                let ratio = ((x - POS.0 - POS_KNOB / 2.) / (POS.2 - POS_KNOB)).clamp(0., 1.);
                self.seek = Some(ratio);
            }
            Some(Drag::Volume) => {
                let level = ((x - VOL.0 - VOL_KNOB / 2.) / (VOL.2 - VOL_KNOB)).clamp(0., 1.);
                if self.level != Some(level) {
                    self.level = Some(level);
                    if let Some(root) = self.root.upgrade() {
                        root.update(cx, |root, cx| root.set_volume(level, cx));
                    }
                }
            }
            None => return,
        }
        cx.notify();
    }

    fn release(&mut self, cx: &mut Context<Self>) {
        self.pressed = None;
        match self.drag.take() {
            Some(Drag::Seek) => {
                if let Some(ratio) = self.seek.take()
                    && let Some(root) = self.root.upgrade()
                {
                    root.update(cx, |root, cx| root.seek(ratio, cx));
                }
            }
            Some(Drag::Volume) => self.level = None,
            None => {}
        }
        cx.notify();
    }

    /// The song title as 31 cells of the skin's font. A long title scrolls.
    fn marquee(&self, text: &str) -> Vec<char> {
        const CELLS: usize = 31;
        let mut chars: Vec<char> = text.chars().collect();
        if chars.len() > CELLS {
            chars.extend("  ***  ".chars());
            let total = chars.len();
            let start = (self.started.elapsed().as_millis() / 250) as usize % total;
            chars = (0..CELLS).map(|i| chars[(start + i) % total]).collect();
        } else {
            // The whole title box is drawn in the skin's font, empty cells too.
            chars.resize(CELLS, ' ');
        }
        chars
    }
}

impl Render for MiniPlayer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A double click on the drag area would maximize a resizable window; undo that.
        if window.is_maximized() {
            window.zoom_window();
        }
        let (base, stack) = self.heights();
        let scale = self.size.follow(window, (WIDTH, stack));
        self.apply_shape(window, scale);
        let k = scale as f32;
        let snap = self.snapshot(cx);
        let active = window.is_window_active();
        let eq_open = self.eq.is_some();
        let pl_open = self.pl.is_some();
        let skin = self.skin.clone();
        let draw = |sheet: &'static str, source: (u32, u32, u32, u32), at: (f32, f32)| {
            sprite(&skin, scale, sheet, source, at)
        };
        let mut layers: Vec<Option<AnyElement>> = Vec::new();

        // Window frame: the skin's main window, and its title bar over the top of it.
        layers.push(draw("main", (0, 0, 275, 116), (0., 0.)));
        layers.push(draw("titlebar", (27, if active { 0 } else { 15 }, 275, 14), (0., 0.)));

        if !self.shaded {
            // The clutter bar. Its A is lit while pinned, its D at 2x and bigger.
            layers.push(draw("titlebar", (304, 0, 8, 43), (10., 22.)));
            if self.pinned {
                layers.push(draw("titlebar", (312, 55, 8, 7), (10., 33.)));
            }
            if scale >= 2 {
                layers.push(draw("titlebar", (328, 69, 8, 8), (10., 47.)));
            }
            // Clock.
            let seconds = snap.position / 1000;
            let digits = if snap.has {
                let minutes = (seconds / 60).min(99);
                let seconds = seconds % 60;
                [minutes / 10, minutes % 10, seconds / 10, seconds % 10]
            } else {
                [10; 4]
            };
            for (digit, x) in digits.iter().zip([48., 60., 78., 90.]) {
                layers.push(draw(skin.digits(), (*digit as u32 * 9, 0, 9, 13), (x, 26.)));
            }
            // Play, pause or stop mark, and the mono and stereo lamps.
            let mark = if !snap.has {
                18
            } else if snap.playing {
                0
            } else {
                9
            };
            layers.push(draw("playpaus", (mark, 0, 9, 9), (26., 28.)));
            layers.push(draw("monoster", (0, if snap.has { 0 } else { 12 }, 29, 12), (239., 41.)));
            layers.push(draw("monoster", (29, 12, 27, 12), (212., 41.)));
            // Title.
            let text = if snap.has { snap.text.as_str() } else { "ASAPH" };
            let chars = self.marquee(text);
            layers.extend(bitmap_text(&skin, scale, &chars, (111., 27.)).into_iter().map(Some));

            // Bitrate and sample rate.
            let (kbps, khz) = scope::readout();
            if snap.has && kbps > 0 {
                for (value, x) in [(format!("{kbps:>3}"), 111.), (format!("{khz:>2}"), 156.)] {
                    let chars: Vec<char> = value.chars().collect();
                    layers.extend(bitmap_text(&skin, scale, &chars, (x, 43.)).into_iter().map(Some));
                }
            }

            // The analyser, blank when stopped.
            if snap.has && (snap.playing || snap.position > 0) {
                layers.push(Some(self.analyser(scale)));
            }

            // Balance: the app has none, so it rests in the middle. Skins without a
            // balance.bmp use the volume sheet for it.
            let balance = if skin.has("balance") { "balance" } else { "volume" };
            layers.push(draw(balance, (9, 0, 38, 13), (177., 57.)));
            layers.push(draw(balance, (15, 422, 14, 11), (189., 58.)));

            // Volume slider.
            let level = self.level.unwrap_or(snap.volume);
            let frame = (level * 27.).round() as u32;
            layers.push(draw("volume", (0, frame * 15, 68, 13), (VOL.0, VOL.1)));
            let knob_x = VOL.0 + level * (VOL.2 - VOL_KNOB);
            let held = self.drag == Some(Drag::Volume);
            layers.push(draw(
                "volume",
                if held { (0, 422, 14, 11) } else { (15, 422, 14, 11) },
                (knob_x, VOL.1 + 1.),
            ));

            // Position bar.
            layers.push(draw("posbar", (0, 0, 248, 10), (POS.0, POS.1)));
            if snap.has {
                let ratio = self.seek.unwrap_or(if snap.duration > 0 {
                    (snap.position as f32 / snap.duration as f32).clamp(0., 1.)
                } else {
                    0.
                });
                let held = self.drag == Some(Drag::Seek);
                layers.push(draw(
                    "posbar",
                    if held { (278, 0, 29, 10) } else { (248, 0, 29, 10) },
                    (POS.0 + ratio * (POS.2 - POS_KNOB), POS.1),
                ));
            }
        }

        // All the buttons.
        for spec in self.specs(&snap, eq_open, pl_open) {
            let lit = spec.lit || self.pressed == Some(spec.button);
            let at = if lit { spec.down } else { spec.up };
            layers.push(draw(
                spec.sheet,
                (at.0, at.1, spec.size.0 as u32, spec.size.1 as u32),
                spec.at,
            ));
        }

        // The title bar is the handle for moving the window. The buttons are not part of it.
        // A double click on it rolls the player up or down, like Winamp.
        let handle = div()
            .absolute()
            .left(px(16. * k))
            .top(px(0.))
            .w(px(228. * k))
            .h(px(SHADE * k))
            .window_control_area(WindowControlArea::Drag)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    if event.click_count >= 2 {
                        cx.stop_propagation();
                        this.shaded = !this.shaded;
                        this.size.fit_now();
                        cx.notify();
                    }
                }),
            );

        let player = div()
            .id("mini-player")
            .relative()
            .flex_none()
            .w(px(WIDTH * k))
            .h(px(base * k))
            .overflow_hidden()
            .bg(gpui::black())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| this.mouse_down(event, cx)),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                let (x, _) = this.local(event.position);
                this.track(x, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, window, cx| this.mouse_up(event, window, cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, window, cx| this.mouse_up(event, window, cx)),
            )
            .children(layers.into_iter().flatten())
            .child(handle);

        // One window: the player on top, the equalizer and the playlist stacked under it.
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(gpui::black())
            .child(player)
            .children(self.eq.clone())
            .children(self.pl.clone())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Equalizer,
    Playlist,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Act {
    Close,
    /// Rolls the panel up or down.
    Shade,
    EqOn,
    Presets,
    Key(Btn),
}

/// The skin's equalizer or playlist window, opened from the EQ and PL buttons of the player. It
/// follows the player's skin and size.
pub struct Panel {
    kind: Kind,
    root: WeakEntity<Root>,
    mini: WeakEntity<MiniPlayer>,
    pressed: Option<Act>,
    /// The equalizer band being dragged.
    band: Option<usize>,
    /// First playlist row on screen.
    top: usize,
    chosen: Option<usize>,
    /// The track the playlist last scrolled to.
    followed: Option<usize>,
    /// While the playlist's corner is dragged: how far the mouse was below the playlist's bottom
    /// edge when it went down, in skin pixels.
    grip: Option<f32>,
    /// The rolled-up equalizer's volume slider is being dragged.
    volume: bool,
}

impl Panel {
    fn new(
        kind: Kind,
        root: WeakEntity<Root>,
        mini: WeakEntity<MiniPlayer>,
        cx: &mut Context<Self>,
    ) -> Self {
        // Only the playlist has something of its own to watch: the song changing.
        if kind == Kind::Playlist {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(100))
                        .await;
                    if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        Self {
            kind,
            root,
            mini,
            pressed: None,
            band: None,
            top: 0,
            chosen: None,
            followed: None,
            grip: None,
            volume: false,
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        // Keep the playing track in view when the song changes. Other redraws come with the
        // player's, which this panel is part of.
        if let Some(root) = self.root.upgrade() {
            let index = root.read(cx).now.as_ref().map(|now| now.index);
            if index != self.followed {
                self.followed = index;
                let rows = self.rows(cx);
                if let Some(index) = index
                    && (index < self.top || index >= self.top + rows)
                {
                    self.top = index.saturating_sub(rows / 2);
                }
                cx.notify();
            }
        }
    }

    fn scale(&self, cx: &App) -> f32 {
        self.mini
            .upgrade()
            .map_or(1., |mini| mini.read(cx).size.scale as f32)
    }

    /// A mouse position in this panel's own skin pixels: the window's position, less where the
    /// panel starts in the stack.
    fn local(&self, at: Point<Pixels>, cx: &App) -> (f32, f32) {
        let k = self.scale(cx);
        let top = self
            .mini
            .upgrade()
            .map_or(0., |mini| mini.read(cx).panel_top(self.kind));
        (f32::from(at.x) / k, f32::from(at.y) / k - top)
    }

    /// Whether this panel is rolled up, and how tall it is in skin pixels.
    fn state(&self, cx: &App) -> (bool, f32) {
        self.mini.upgrade().map_or((false, LIST_HEIGHT), |mini| {
            let mini = mini.read(cx);
            (mini.panel_shaded(self.kind), mini.panel_height(self.kind))
        })
    }

    /// Playlist rows that fit at the playlist's current height.
    fn rows(&self, cx: &App) -> usize {
        rows_for(self.state(cx).1)
    }

    fn queue_len(&self, cx: &App) -> usize {
        self.root
            .upgrade()
            .and_then(|root| root.read(cx).now.as_ref().map(|now| now.queue.len()))
            .unwrap_or(0)
    }

    /// The clickable spots, in skin pixels.
    fn hits(&self, cx: &App) -> Vec<((f32, f32, f32, f32), Act)> {
        let (shaded, height) = self.state(cx);
        let mut hits = vec![((264., 3., 9., 9.), Act::Close), ((254., 3., 9., 9.), Act::Shade)];
        if shaded {
            return hits;
        }
        match self.kind {
            Kind::Equalizer => {
                hits.push(((14., 18., 26., 12.), Act::EqOn));
                hits.push(((217., 18., 44., 12.), Act::Presets));
            }
            Kind::Playlist => {
                // The six little transport buttons in the bottom right corner.
                let keys = [Btn::Prev, Btn::Play, Btn::Pause, Btn::Stop, Btn::Next, Btn::Eject];
                for (i, key) in keys.into_iter().enumerate() {
                    hits.push((
                        (128. + 10. * i as f32, height - 38. + 22., 10., 10.),
                        Act::Key(key),
                    ));
                }
            }
        }
        hits
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let (x, y) = self.local(event.position, cx);
        for (rect, act) in self.hits(cx) {
            if inside(rect, x, y) {
                self.pressed = Some(act);
                cx.notify();
                return;
            }
        }
        let (shaded, height) = self.state(cx);
        if shaded {
            // The rolled-up equalizer keeps a little volume slider along its title bar.
            if self.kind == Kind::Equalizer && inside(SHADE_VOLUME, x, y) {
                self.volume = true;
                self.set_volume(x, cx);
            }
            return;
        }
        match self.kind {
            Kind::Equalizer => {
                if let Some(band) = band_at(x, y) {
                    self.band = Some(band);
                    self.set_band(band, y, cx);
                }
            }
            Kind::Playlist => {
                if inside((WIDTH - GRIP, height - GRIP, GRIP, GRIP), x, y) {
                    self.grip = Some(y - height);
                } else {
                    self.click_row(x, y, event.click_count, cx);
                }
            }
        }
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let (x, y) = self.local(event.position, cx);
        if let Some(band) = self.band {
            self.set_band(band, y, cx);
        }
        if self.volume {
            self.set_volume(x, cx);
        }
        // The window grows under the mouse, so the height follows where the mouse is.
        if let Some(grab) = self.grip
            && let Some(mini) = self.mini.upgrade()
        {
            mini.update(cx, |mini, cx| mini.set_list_height(y - grab, cx));
        }
    }

    /// Moves the rolled-up equalizer's volume slider to where the mouse is. `x` is in skin pixels.
    fn set_volume(&mut self, x: f32, cx: &mut Context<Self>) {
        let (left, _, width, _) = SHADE_VOLUME;
        let level = ((x - left - SHADE_THUMB / 2.) / (width - SHADE_THUMB)).clamp(0., 1.);
        if let Some(root) = self.root.upgrade() {
            root.update(cx, |root, cx| root.set_volume(level, cx));
        }
        cx.notify();
    }

    fn mouse_up(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (x, y) = self.local(event.position, cx);
        self.grip = None;
        self.volume = false;
        if let Some(act) = self.pressed.take()
            && self
                .hits(cx)
                .iter()
                .any(|(rect, other)| *other == act && inside(*rect, x, y))
        {
            self.act(act, window, cx);
        }
        if self.band.take().is_some() {
            self.finish_band(cx);
        }
        cx.notify();
    }

    fn act(&mut self, act: Act, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.root.upgrade() else {
            return;
        };
        match act {
            Act::Close => {
                let kind = self.kind;
                if let Some(mini) = self.mini.upgrade() {
                    mini.update(cx, |mini, cx| mini.close_panel(kind, cx));
                }
            }
            Act::Shade => {
                let kind = self.kind;
                if let Some(mini) = self.mini.upgrade() {
                    mini.update(cx, |mini, cx| mini.toggle_shade(kind, cx));
                }
            }
            Act::Key(button) => root.update(cx, |root, cx| drive(root, button, cx)),
            Act::EqOn => root.update(cx, |root, cx| {
                let eq = &mut root.settings.equalizer;
                eq.on = !eq.on;
                crate::eq::set(eq.active());
                root.save_settings(cx);
                cx.notify();
            }),
            // Each press moves on to the next preset.
            Act::Presets => root.update(cx, |root, cx| {
                let names: Vec<&'static str> = crate::eq::PRESETS
                    .iter()
                    .filter(|preset| !preset.fun)
                    .map(|preset| preset.name)
                    .collect();
                if names.is_empty() {
                    return;
                }
                let current = names
                    .iter()
                    .position(|name| *name == root.settings.equalizer.preset);
                let next = names[current.map_or(0, |i| (i + 1) % names.len())];
                let Some(preset) = crate::eq::preset(next) else {
                    return;
                };
                let eq = &mut root.settings.equalizer;
                eq.preset = next.into();
                eq.effect = next.into();
                eq.gains = preset.gains;
                eq.on = true;
                crate::eq::set(eq.active());
                root.save_settings(cx);
                cx.notify();
            }),
        }
    }

    /// Moves one equalizer band to where the mouse is. `y` is in skin pixels.
    fn set_band(&mut self, band: usize, y: f32, cx: &mut Context<Self>) {
        let ratio = ((y - 38. - 5.5) / 51.).clamp(0., 1.);
        let max = crate::eq::MAX_DB;
        let mut db = ((1. - ratio) * 2. * max - max) * 2.;
        db = db.round() / 2.;
        // A little pull toward flat, so a band is easy to reset.
        if db.abs() < 0.75 {
            db = 0.;
        }
        let Some(root) = self.root.upgrade() else {
            return;
        };
        root.update(cx, |root, cx| {
            let eq = &mut root.settings.equalizer;
            if eq.gains[band] == db && eq.on {
                return;
            }
            eq.gains[band] = db;
            eq.on = true;
            eq.preset.clear();
            crate::eq::set(eq.active());
            cx.notify();
        });
        cx.notify();
    }

    fn finish_band(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.upgrade() else {
            return;
        };
        root.update(cx, |root, cx| {
            let eq = &mut root.settings.equalizer;
            eq.preset = crate::eq::matching(&eq.gains, &eq.character())
                .map(|preset| preset.name.to_owned())
                .unwrap_or_default();
            root.save_settings(cx);
        });
    }

    /// A click on a playlist row selects it; a double click plays it.
    fn click_row(&mut self, x: f32, y: f32, clicks: usize, cx: &mut Context<Self>) {
        let rows = self.rows(cx);
        if !inside((12., 23., 243., rows as f32 * ROW), x, y) {
            return;
        }
        let len = self.queue_len(cx);
        let index = self.top.min(len.saturating_sub(rows)) + ((y - 23.) / ROW) as usize;
        if index >= len {
            return;
        }
        self.chosen = Some(index);
        if clicks >= 2
            && let Some(root) = self.root.upgrade()
        {
            root.update(cx, |root, cx| {
                let valid = root
                    .now
                    .as_mut()
                    .map(|now| {
                        if index < now.queue.len() {
                            now.index = index;
                            true
                        } else {
                            false
                        }
                    })
                    .unwrap_or(false);
                if valid {
                    root.start_current(cx);
                }
            });
        }
        cx.notify();
    }

    fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        if self.kind != Kind::Playlist || self.state(cx).0 {
            return;
        }
        let dy = f32::from(event.delta.pixel_delta(px(ROW)).y);
        if dy == 0. {
            return;
        }
        let step = ((dy.abs() / ROW).round().max(1.) as usize).min(3);
        let max = self.queue_len(cx).saturating_sub(self.rows(cx));
        let top = self.top.min(max);
        self.top = if dy > 0. {
            top.saturating_sub(step)
        } else {
            (top + step).min(max)
        };
        cx.notify();
    }

    fn equalizer_layers(
        &self,
        skin: &Skin,
        scale: u32,
        active: bool,
        cx: &App,
    ) -> Vec<Option<AnyElement>> {
        let draw = |sheet: &'static str, source: (u32, u32, u32, u32), at: (f32, f32)| {
            sprite(skin, scale, sheet, source, at)
        };
        let k = scale as f32;
        let (mut gains, mut on) = ([0.; crate::eq::BANDS], false);
        if let Some(root) = self.root.upgrade() {
            let eq = &root.read(cx).settings.equalizer;
            gains = eq.gains;
            on = eq.on;
        }
        let mut layers = vec![
            draw("eqmain", (0, 0, 275, 116), (0., 0.)),
            draw("eqmain", (0, if active { 134 } else { 149 }, 275, 14), (0., 0.)),
        ];
        let pressed = |act| self.pressed == Some(act);
        // Close, and the pressed look of the roll-up button next to it (its sprite is in eq_ex).
        let at = if pressed(Act::Close) { 125 } else { 116 };
        layers.push(draw("eqmain", (0, at, 9, 9), (264., 3.)));
        if pressed(Act::Shade) {
            layers.push(draw("eq_ex", (1, 38, 9, 9), (254., 3.)));
        }
        // On, and Auto (which the app does not have, so it is only drawn).
        let at = match (on, pressed(Act::EqOn)) {
            (false, false) => (10, 119),
            (false, true) => (128, 119),
            (true, false) => (69, 119),
            (true, true) => (187, 119),
        };
        layers.push(draw("eqmain", (at.0, at.1, 26, 12), (14., 18.)));
        layers.push(draw("eqmain", (36, 119, 32, 12), (40., 18.)));
        // Presets.
        let at = if pressed(Act::Presets) { 176 } else { 164 };
        layers.push(draw("eqmain", (224, at, 44, 12), (217., 18.)));

        // The curve the bands make.
        layers.push(draw("eqmain", (0, 294, 113, 19), (86., 17.)));
        for x in 0..113u32 {
            let ratio = x as f32 / 112.;
            let frequency = 60. * (16000_f32 / 60.).powf(ratio);
            let db = crate::eq::response(&gains, &crate::eq::Character::NONE, frequency);
            let max = crate::eq::MAX_DB;
            let y = (9. - db.clamp(-max, max) / max * 9.).round().clamp(0., 18.) as u32;
            // Short eqmain sheets have no graph colors, and Winamp then draws no curve.
            let Some(p) = skin.pixel("eqmain", 115, 294 + y) else {
                break;
            };
            let rgb = color([p[0], p[1], p[2]]);
            layers.push(Some(
                div()
                    .absolute()
                    .left(px((86. + x as f32) * k))
                    .top(px((17. + y as f32) * k))
                    .w(px(k))
                    .h(px(k))
                    .bg(rgb)
                    .into_any_element(),
            ));
        }

        // The sliders: the preamp (not in this equalizer, so it stays in the middle) and ten
        // bands.
        let mut slider = |left: f32, value: f32, held: bool| {
            let frame = (value * 27.).round() as u32;
            let source = (13 + (frame % 14) * 15, 164 + (frame / 14) * 65, 14, 63);
            layers.push(draw("eqmain", source, (left, 38.)));
            let thumb = if held { 176 } else { 164 };
            layers.push(draw(
                "eqmain",
                (0, thumb, 11, 11),
                (left + 1., 38. + ((1. - value) * 51.).round()),
            ));
        };
        slider(21., 0.5, false);
        let max = crate::eq::MAX_DB;
        let level = |db: f32| ((db + max) / (2. * max)).clamp(0., 1.);
        let shown: Vec<f32> = (0..SLOTS.len())
            .map(|slot| match SLOTS[slot] {
                Some(band) => gains[band],
                None => {
                    let before = SLOTS[slot - 1].map_or(0., |band| gains[band]);
                    let after = SLOTS[slot + 1].map_or(0., |band| gains[band]);
                    (before + after) / 2.
                }
            })
            .collect();
        for (slot, db) in shown.into_iter().enumerate() {
            let held = SLOTS[slot].is_some() && self.band == SLOTS[slot];
            slider(78. + 18. * slot as f32, level(db), held);
        }
        layers
    }

    fn playlist_layers(
        &self,
        skin: &Skin,
        scale: u32,
        active: bool,
        h: f32,
        cx: &App,
    ) -> Vec<Option<AnyElement>> {
        let draw = |sheet: &'static str, source: (u32, u32, u32, u32), at: (f32, f32)| {
            sprite(skin, scale, sheet, source, at)
        };
        let k = scale as f32;
        let colors = skin.playlist;
        let visible = rows_for(h);
        let mut layers: Vec<Option<AnyElement>> = Vec::new();

        // The playlist as it is now.
        let mut rows: Vec<(usize, String, u64)> = Vec::new();
        let (mut len, mut current, mut before, mut total, mut position) = (0, None, 0u64, 0u64, 0u64);
        let mut top = self.top;
        if let Some(root) = self.root.upgrade() {
            let root = root.read(cx);
            let status = root.status;
            let elapsed = root.status_at.elapsed().as_millis() as u64;
            position = if status.playing {
                (status.position_ms + elapsed).min(status.duration_ms.max(status.position_ms))
            } else {
                status.position_ms
            };
            if let Some(now) = root.now.as_ref() {
                len = now.queue.len();
                current = Some(now.index);
                total = now.queue.iter().map(|item| item.duration_ms).sum();
                before = now.queue.iter().take(now.index).map(|item| item.duration_ms).sum();
                top = top.min(len.saturating_sub(visible));
                for (i, item) in now.queue.iter().enumerate().skip(top).take(visible) {
                    let label = if item.subtitle.is_empty() {
                        format!("{}. {}", i + 1, item.title)
                    } else {
                        format!("{}. {} - {}", i + 1, item.subtitle, item.title)
                    };
                    rows.push((i, label, item.duration_ms));
                }
            }
        }

        // Frame. The top bar's filler tiles go first so the title and corners cover their ends.
        let row = if active { 0 } else { 21 };
        for x in [25., 50., 75., 187., 212., 237.] {
            layers.push(draw("pledit", (127, row, 25, 20), (x, 0.)));
        }
        layers.push(draw("pledit", (0, row, 25, 20), (0., 0.)));
        layers.push(draw("pledit", (26, row, 100, 20), (87., 0.)));
        layers.push(draw("pledit", (153, row, 25, 20), (250., 0.)));
        let mut y = 20.;
        while y < h - 38. {
            layers.push(draw("pledit", (0, 42, 12, 29), (0., y)));
            layers.push(draw("pledit", (31, 42, 20, 29), (255., y)));
            y += 29.;
        }
        layers.push(draw("pledit", (0, 72, 125, 38), (0., h - 38.)));
        layers.push(draw("pledit", (126, 72, 150, 38), (125., h - 38.)));

        // The list.
        layers.push(Some(
            div()
                .absolute()
                .left(px(12. * k))
                .top(px(20. * k))
                .w(px(243. * k))
                .h(px((h - 58.) * k))
                .bg(color(colors.background))
                .into_any_element(),
        ));
        for (n, (i, label, duration)) in rows.into_iter().enumerate() {
            let playing = current == Some(i);
            let background = if self.chosen == Some(i) {
                color(colors.selected)
            } else {
                color(colors.background)
            };
            let text = if playing { colors.current } else { colors.normal };
            layers.push(Some(
                div()
                    .absolute()
                    .left(px(12. * k))
                    .top(px((23. + n as f32 * ROW) * k))
                    .w(px(243. * k))
                    .h(px(ROW * k))
                    .bg(background)
                    .text_color(color(text))
                    .text_size(px(9. * k))
                    .line_height(px(ROW * k))
                    .font_family("Arial")
                    .child(
                        div()
                            .absolute()
                            .left(px(k))
                            .top(px(0.))
                            .w(px(205. * k))
                            .h(px(ROW * k))
                            .truncate()
                            .child(label),
                    )
                    .child(
                        div()
                            .absolute()
                            .right(px(3. * k))
                            .top(px(0.))
                            .h(px(ROW * k))
                            .child(clock(duration)),
                    )
                    .into_any_element(),
            ));
        }

        // Scroll handle.
        let fraction = if len > visible {
            top as f32 / (len - visible) as f32
        } else {
            0.
        };
        layers.push(draw("pledit", (52, 53, 8, 18), (260., 20. + fraction * (h - 58. - 18.))));

        // The pressed look of the title bar's roll-up and close buttons.
        if self.pressed == Some(Act::Shade) {
            layers.push(draw("pledit", (62, 42, 9, 9), (254., 3.)));
        }
        if self.pressed == Some(Act::Close) {
            layers.push(draw("pledit", (52, 42, 9, 9), (264., 3.)));
        }

        // Time played of the whole list, and the little transport buttons' spot.
        let text: Vec<char> = format!("{}/{}", clock(before + position), clock(total))
            .chars()
            .collect();
        layers.extend(bitmap_text(skin, scale, &text, (132., h - 38. + 10.)).into_iter().map(Some));
        // The playing song's time, in the small box under it.
        if current.is_some() {
            let seconds = position / 1000;
            let time: Vec<char> = format!("{:02}:{:02}", seconds / 60, seconds % 60)
                .chars()
                .collect();
            layers.extend(bitmap_text(skin, scale, &time, (191., h - 15.)).into_iter().map(Some));
        }
        layers
    }

    /// The rolled-up equalizer: a title bar with the volume and balance as tiny sliders.
    fn equalizer_shade_layers(&self, skin: &Skin, scale: u32, active: bool, cx: &App) -> Vec<Option<AnyElement>> {
        let draw = |sheet: &'static str, source: (u32, u32, u32, u32), at: (f32, f32)| {
            sprite(skin, scale, sheet, source, at)
        };
        let pressed = |act| self.pressed == Some(act);
        // Skins without an eq_ex.bmp have no rolled-up bar, so the full window's title bar stands
        // in for it.
        if skin.pixel("eq_ex", 0, 0).is_none() {
            return vec![
                draw("eqmain", (0, if active { 134 } else { 149 }, 275, 14), (0., 0.)),
                draw("eqmain", (0, if pressed(Act::Close) { 125 } else { 116 }, 9, 9), (264., 3.)),
            ];
        }
        let mut layers = vec![draw("eq_ex", (0, if active { 0 } else { 15 }, 275, 14), (0., 0.))];

        // Volume, with the knob in one of three looks by how far along it is.
        let level = self
            .root
            .upgrade()
            .map_or(0., |root| root.read(cx).volume.level().clamp(0., 1.));
        let knob = |x: f32| {
            if x < 1. / 3. {
                0
            } else if x < 2. / 3. {
                1
            } else {
                2
            }
        };
        let (left, top, width, _) = SHADE_VOLUME;
        let travel = width - SHADE_THUMB;
        layers.push(draw(
            "eq_ex",
            (1 + 3 * knob(level), 30, 3, 7),
            (left + (level * travel).round(), top),
        ));
        // Balance: the app has none, so the knob rests in the middle.
        let (left, top, width, _) = SHADE_BALANCE;
        layers.push(draw(
            "eq_ex",
            (14, 30, 3, 7),
            (left + (0.5 * (width - SHADE_THUMB)).round(), top),
        ));

        if pressed(Act::Shade) {
            layers.push(draw("eq_ex", (1, 47, 9, 9), (254., 3.)));
        }
        let at = if pressed(Act::Close) { 47 } else { 38 };
        layers.push(draw("eq_ex", (11, at, 9, 9), (264., 3.)));
        layers
    }

    /// The rolled-up playlist: a title bar with the song's name and time on it.
    fn playlist_shade_layers(&self, skin: &Skin, scale: u32, active: bool, cx: &App) -> Vec<Option<AnyElement>> {
        let draw = |sheet: &'static str, source: (u32, u32, u32, u32), at: (f32, f32)| {
            sprite(skin, scale, sheet, source, at)
        };
        let mut layers = vec![draw("pledit", (72, 42, 25, 14), (0., 0.))];
        let mut x = 25.;
        while x < WIDTH - 50. {
            layers.push(draw("pledit", (72, 57, 25, 14), (x, 0.)));
            x += 25.;
        }
        let right = if active { (99, 42, 50, 14) } else { (99, 57, 50, 14) };
        layers.push(draw("pledit", right, (WIDTH - 50., 0.)));

        if let Some(root) = self.root.upgrade() {
            let root = root.read(cx);
            if let Some(now) = root.now.as_ref()
                && let Some(item) = now.queue.get(now.index)
            {
                let status = root.status;
                let elapsed = root.status_at.elapsed().as_millis() as u64;
                let position = if status.playing {
                    (status.position_ms + elapsed).min(status.duration_ms.max(status.position_ms))
                } else {
                    status.position_ms
                };
                let time: Vec<char> = clock(position).chars().collect();
                let time_x = WIDTH - 30. - 5. * time.len() as f32;
                layers.extend(bitmap_text(skin, scale, &time, (time_x, 4.)).into_iter().map(Some));
                let label = if item.subtitle.is_empty() {
                    format!("{}. {}", now.index + 1, item.title)
                } else {
                    format!("{}. {} - {}", now.index + 1, item.subtitle, item.title)
                };
                let cells = ((time_x - 10.) / 5.).floor().max(0.) as usize;
                let name: Vec<char> = label.chars().take(cells).collect();
                layers.extend(bitmap_text(skin, scale, &name, (5., 4.)).into_iter().map(Some));
            }
        }
        if self.pressed == Some(Act::Shade) {
            layers.push(draw("pledit", (150, 42, 9, 9), (254., 3.)));
        }
        if self.pressed == Some(Act::Close) {
            layers.push(draw("pledit", (52, 42, 9, 9), (264., 3.)));
        }
        layers
    }
}

/// The equalizer band under a spot of the window, if the spot is on one of the sliders.
fn band_at(x: f32, y: f32) -> Option<usize> {
    if !(38. ..101.).contains(&y) {
        return None;
    }
    for (slot, band) in SLOTS.into_iter().enumerate() {
        let Some(band) = band else {
            continue;
        };
        let left = 78. + 18. * slot as f32;
        if (left..left + 14.).contains(&x) {
            return Some(band);
        }
    }
    None
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(mini) = self.mini.upgrade() else {
            return div().into_any_element();
        };
        let (skin, scale) = {
            let mini = mini.read(cx);
            (mini.skin.clone(), mini.size.scale)
        };
        let k = scale as f32;
        let (shaded, height) = self.state(cx);
        let width = WIDTH;
        let active = window.is_window_active();
        let layers = match (self.kind, shaded) {
            (Kind::Equalizer, false) => self.equalizer_layers(&skin, scale, active, cx),
            (Kind::Equalizer, true) => self.equalizer_shade_layers(&skin, scale, active, cx),
            (Kind::Playlist, false) => self.playlist_layers(&skin, scale, active, height, cx),
            (Kind::Playlist, true) => self.playlist_shade_layers(&skin, scale, active, cx),
        };
        let bar = match (self.kind, shaded) {
            (Kind::Playlist, false) => 20.,
            _ => SHADE,
        };
        // The title bar moves the window, except where the buttons are, and in the rolled-up
        // equalizer except where the sliders are. A double click on it rolls the panel up or down.
        let kind = self.kind;
        let drag = |left: f32, top: f32, width: f32, height: f32| {
            div()
                .absolute()
                .left(px(left * k))
                .top(px(top * k))
                .w(px(width * k))
                .h(px(height * k))
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        if event.click_count >= 2 {
                            cx.stop_propagation();
                            if let Some(mini) = this.mini.upgrade() {
                                mini.update(cx, |mini, cx| mini.toggle_shade(kind, cx));
                            }
                        }
                    }),
                )
        };
        let handles = if shaded && kind == Kind::Equalizer {
            let (left, top, _, thick) = SHADE_VOLUME;
            let end = SHADE_BALANCE.0 + SHADE_BALANCE.2;
            vec![
                drag(0., 0., left, bar),
                drag(left, 0., end - left, top),
                drag(left, top + thick, end - left, bar - top - thick),
                drag(end, 0., 254. - end, bar),
            ]
            .into_iter()
            .map(|handle| handle.into_any_element())
            .collect::<Vec<_>>()
        } else {
            vec![drag(0., 0., 254., bar).into_any_element()]
        };
        // The playlist's corner, which resizes it when dragged.
        let grip = (kind == Kind::Playlist && !shaded).then(|| {
            div()
                .absolute()
                .left(px((WIDTH - GRIP) * k))
                .top(px((height - GRIP) * k))
                .w(px(GRIP * k))
                .h(px(GRIP * k))
                .cursor(CursorStyle::ResizeUpDown)
        });
        div()
            .id(match self.kind {
                Kind::Equalizer => "mini-equalizer",
                Kind::Playlist => "mini-playlist",
            })
            .relative()
            .flex_none()
            .w(px(width * k))
            .h(px(height * k))
            .overflow_hidden()
            .bg(gpui::black())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| this.mouse_down(event, cx)),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                this.mouse_move(event, cx)
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, window, cx| this.mouse_up(event, window, cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, window, cx| this.mouse_up(event, window, cx)),
            )
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| this.wheel(event, cx)))
            .children(layers.into_iter().flatten())
            .children(handles)
            .children(grip)
            .into_any_element()
    }
}

/// The saved position when it is still on a screen, otherwise the bottom right corner.
fn origin(saved: (Option<f32>, Option<f32>), scale: u32, cx: &App) -> Point<Pixels> {
    if let (Some(x), Some(y)) = saved {
        let at = point(px(x), px(y));
        if cx.displays().iter().any(|display| display.bounds().contains(&at)) {
            return at;
        }
    }
    let k = scale as f32;
    let area = cx
        .primary_display()
        .map(|display| display.bounds())
        .unwrap_or_else(|| Bounds::new(point(px(0.), px(0.)), size(px(1280.), px(720.))));
    point(
        area.right() - px(WIDTH * k + 24.),
        area.bottom() - px(HEIGHT * k + 72.),
    )
}

impl Root {
    fn mini_handle(&self, cx: &App) -> Option<WindowHandle<MiniPlayer>> {
        let handle = cx.try_global::<MiniWindow>()?.0;
        handle.read(cx).ok().map(|_| handle)
    }

    /// The button next to minimize: opens the mini player, or closes it when it is open.
    pub(super) fn toggle_mini(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.mini_handle(cx) {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
            return;
        }
        let root = cx.entity().downgrade();
        let skin = skin::current();
        let mini = &self.settings.mini;
        let pinned = mini.pinned;
        let scale = mini.scale.clamp(1, MAX_SCALE);
        let panels = (
            mini.eq_shaded,
            mini.playlist_shaded,
            mini.playlist_height as f32,
        );
        let k = scale as f32;
        let streamer = self.settings.general.streamer_mode;
        let bounds = Bounds {
            origin: origin((mini.x, mini.y), scale, cx),
            size: size(px(WIDTH * k), px(HEIGHT * k)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            kind: WindowKind::Normal,
            // Like Winamp, the size is changed with the D button (1x to 4x), not by dragging.
            is_resizable: false,
            is_minimizable: true,
            focus: true,
            window_background: WindowBackgroundAppearance::Opaque,
            app_id: Some("soundcloud".into()),
            app_owns_titlebar_drag: true,
            ..Default::default()
        };
        let opened = cx.open_window(options, move |window, cx| {
            let hwnd = crate::native::hwnd(window);
            if let Some(hwnd) = hwnd {
                crate::native::set_topmost(hwnd, pinned);
            }
            // Hidden from captures before the first frame, not a tick later.
            let concealed = streamer && hwnd.is_some_and(|hwnd| crate::native::protect(hwnd, true));
            cx.new(|cx| {
                let mut mini = MiniPlayer::new(root, skin, hwnd, pinned, scale, panels, window, cx);
                mini.concealed = concealed;
                mini
            })
        });
        // In this GPUI the window opens asynchronously, so the handle arrives as a task.
        cx.spawn(async move |this, cx| {
            let Ok(handle) = opened.await else {
                return;
            };
            this.update(cx, |this, cx| {
                cx.set_global(MiniWindow(handle));
                // The mini player stands in for the main window while it is open; the eject
                // button on the mini player brings the main window back.
                if let Some(hwnd) = this.hwnd {
                    crate::native::minimize(hwnd);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Opens the file picker for Winamp skins (one or several at once), saves each of them to
    /// the library and starts using the last one. Skins added before stay saved.
    pub(super) fn pick_mini_skin(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            if paths.is_empty() {
                return;
            }
            let (skin, failed) = cx
                .background_executor()
                .spawn(async move {
                    let mut last = None;
                    let mut failed = 0usize;
                    for path in paths {
                        match skin::import(&path) {
                            Some((_, skin)) => last = Some(skin),
                            None => failed += 1,
                        }
                    }
                    (last, failed)
                })
                .await;
            this.update(cx, |this, cx| {
                match skin {
                    Some(skin) => this.use_mini_skin(skin, cx),
                    None => cx.notify(),
                }
                if failed > 0 {
                    crate::native::warn(
                        "Could not use some of those files. Choose classic Winamp skins (.wsz).",
                        "Не удалось использовать некоторые файлы. Выберите классические скины Winamp (.wsz).",
                    );
                }
            })
            .ok();
        })
        .detach();
    }

    /// Switches the mini player to a skin that was added before.
    pub(super) fn select_mini_skin(&mut self, name: &str, cx: &mut Context<Self>) {
        match skin::select(name) {
            Some(skin) => self.use_mini_skin(skin, cx),
            None => crate::native::warn(
                "Could not use that skin. Its file may have been moved or damaged.",
                "Не удалось использовать этот скин. Возможно, его файл перемещён или повреждён.",
            ),
        }
    }

    /// Deletes a saved skin. When it is the one in use, the built-in skin takes over.
    pub(super) fn remove_mini_skin(&mut self, name: &str, cx: &mut Context<Self>) {
        if skin::remove(name) {
            self.use_mini_skin(skin::default(), cx);
        } else {
            cx.notify();
        }
    }

    /// Goes back to the built-in skin. The skins the user added stay saved.
    pub(super) fn reset_mini_skin(&mut self, cx: &mut Context<Self>) {
        skin::reset();
        self.use_mini_skin(skin::default(), cx);
    }

    fn use_mini_skin(&mut self, skin: Arc<Skin>, cx: &mut Context<Self>) {
        if let Some(handle) = self.mini_handle(cx) {
            let _ = handle.update(cx, |mini, _, cx| {
                mini.skin = skin;
                cx.notify();
            });
        }
        cx.notify();
    }
}
