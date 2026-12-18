use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{Rgba, Styled, px, rgb, rgba};

static LIGHT: AtomicBool = AtomicBool::new(false);

pub fn set_light(light: bool) {
    LIGHT.store(light, Ordering::Relaxed);
}

pub fn is_light() -> bool {
    LIGHT.load(Ordering::Relaxed)
}

static CLASSIC: AtomicBool = AtomicBool::new(false);

pub fn set_classic(classic: bool) {
    CLASSIC.store(classic, Ordering::Relaxed);
}

/// The original SoundCloud look: flat solid panels, an orange accent, a fixed header and player.
pub fn is_classic() -> bool {
    CLASSIC.load(Ordering::Relaxed)
}

static OG: AtomicBool = AtomicBool::new(false);

pub fn set_og(og: bool) {
    OG.store(og, Ordering::Relaxed);
}

/// The "og" style: the SoundCloud website's own header, tabs, cards and waveform.
pub fn is_og() -> bool {
    OG.load(Ordering::Relaxed)
}

/// The width of the SoundCloud website's content column.
pub const OG_WIDTH: f32 = 1208.;

/// Centers a page's content in the website's column in the og style; other styles are unchanged.
pub fn contain<E: Styled>(el: E) -> E {
    if is_og() {
        el.w_full().max_w(px(OG_WIDTH)).mx_auto()
    } else {
        el
    }
}

pub fn top_bar_height() -> f32 {
    if is_classic() { 46. } else { 56. }
}

pub fn player_height() -> f32 {
    if is_classic() { 56. } else { 68. }
}

/// Space a page leaves above its content for the top bar.
pub fn page_top() -> f32 {
    top_bar_height() + if is_classic() { 24. } else { 16. }
}

/// Space a page leaves below its content for the player.
pub fn page_bottom() -> f32 {
    if is_classic() { player_height() + 24. } else { 112. }
}

/// Corner radius: the original design is squarer than the glass one.
pub fn radius(modern: f32) -> f32 {
    if is_og() {
        modern.min(2.)
    } else if is_classic() {
        modern.min(4.)
    } else {
        modern
    }
}

pub const ORANGE: u32 = 0xff5500;

static GLASS: AtomicBool = AtomicBool::new(true);

pub fn set_glass(glass: bool) {
    GLASS.store(glass, Ordering::Relaxed);
}

pub fn is_glass() -> bool {
    GLASS.load(Ordering::Relaxed)
}

pub fn solid(color: Rgba) -> Rgba {
    let base = bg();
    let a = color.a.clamp(0., 1.);
    Rgba {
        r: base.r + (color.r - base.r) * a,
        g: base.g + (color.g - base.g) * a,
        b: base.b + (color.b - base.b) * a,
        a: 1.,
    }
}

pub fn pick(dark: Rgba, light: Rgba) -> Rgba {
    if is_light() { light } else { dark }
}

pub const EDGE: f32 = 24.;

#[cfg(target_os = "macos")]
pub const FONT: &str = ".SystemUIFont";
#[cfg(not(target_os = "macos"))]
pub const FONT: &str = "Segoe UI Variable Text";
pub const ICON_FONT: &str = "Segoe Fluent Icons";

pub fn bg() -> Rgba {
    if is_og() {
        return pick(rgb(0x111111), rgb(0xffffff));
    }
    if is_classic() {
        return pick(rgb(0x121212), rgb(0xffffff));
    }
    pick(rgb(0x121212), rgb(0xf5f5f7))
}

/// The solid fill of the classic header and player bar.
pub fn bar() -> Rgba {
    if is_og() {
        return pick(rgb(0x111111), rgb(0xffffff));
    }
    pick(rgb(0x121212), rgb(0xffffff))
}

/// The hairline under the classic header and over the classic player.
pub fn bar_edge() -> Rgba {
    if is_og() {
        return pick(rgb(0x1f1f1f), rgb(0xe5e5e5));
    }
    pick(rgb(0x2a2a2a), rgb(0xe5e5e5))
}

pub fn glass() -> Rgba {
    pick(rgba(0xffffff12), rgba(0x0000000d))
}

pub fn glass_hover() -> Rgba {
    pick(rgba(0xffffff1c), rgba(0x00000017))
}

pub fn glass_active() -> Rgba {
    pick(rgba(0xffffff26), rgba(0x00000021))
}

pub fn stroke() -> Rgba {
    pick(rgba(0xffffff1a), rgba(0x0000001a))
}

pub fn fg() -> Rgba {
    pick(rgba(0xffffffeb), rgba(0x000000e0))
}

pub fn fg_2() -> Rgba {
    pick(rgba(0xebebf599), rgba(0x3c3c4399))
}

pub fn fg_3() -> Rgba {
    pick(rgba(0xebebf55c), rgba(0x3c3c4366))
}

pub fn accent() -> Rgba {
    if is_classic() {
        return rgb(ORANGE);
    }
    pick(rgb(0xf5f5f7), rgb(0x1c1c1e))
}

pub fn on_accent() -> Rgba {
    if is_classic() {
        return rgb(0xffffff);
    }
    pick(rgb(0x1c1c1e), rgb(0xffffff))
}

pub fn card() -> Rgba {
    if is_classic() {
        return pick(rgb(0x2a2a2a), rgb(0xe5e5e5));
    }
    pick(rgb(0x2c2c2e), rgb(0xe5e5ea))
}

pub fn close_hover() -> Rgba {
    rgb(0xc42b1c)
}

pub fn popover() -> Rgba {
    pick(rgb(0x323236), rgb(0xffffff))
}

pub fn player() -> Rgba {
    if is_og() {
        return pick(rgb(0x1f1f1f), rgb(0xffffff));
    }
    if is_classic() {
        return pick(rgb(0x121212), rgb(0xffffff));
    }
    pick(rgba(0x28282a99), rgba(0xffffffb3))
}

pub fn track() -> Rgba {
    pick(rgba(0xffffff26), rgba(0x00000021))
}

pub fn track_fill() -> Rgba {
    if is_classic() {
        return rgb(ORANGE);
    }
    pick(rgba(0xffffffcc), rgba(0x000000b3))
}

pub fn shade(alpha: f32) -> Rgba {
    Rgba { a: alpha, ..bg() }
}

pub fn icon() -> Rgba {
    pick(rgba(0xffffff99), rgba(0x00000099))
}

pub fn icon_hover() -> Rgba {
    pick(rgb(0xffffff), rgb(0x000000))
}

pub fn player_hover() -> Rgba {
    pick(rgba(0x38383ab3), rgba(0xffffffe6))
}

pub fn clear() -> Rgba {
    pick(rgba(0xffffff00), rgba(0x00000000))
}

pub fn mix(from: Rgba, to: Rgba, amount: f32) -> Rgba {
    let t = amount.clamp(0., 1.);
    Rgba {
        r: from.r + (to.r - from.r) * t,
        g: from.g + (to.g - from.g) * t,
        b: from.b + (to.b - from.b) * t,
        a: from.a + (to.a - from.a) * t,
    }
}

pub fn fade(color: Rgba, opacity: f32) -> Rgba {
    Rgba {
        a: color.a * opacity.clamp(0., 1.),
        ..color
    }
}
