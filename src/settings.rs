use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn lang() -> Lang {
    match LANG.load(Ordering::Relaxed) {
        1 => Lang::Ru,
        2 => Lang::PtBr,
        3 => Lang::EsLa,
        _ => Lang::En,
    }
}

/// A small number that changes whenever the language does, for caches.
pub fn lang_id() -> u8 {
    LANG.load(Ordering::Relaxed)
}

pub fn russian() -> bool {
    lang() == Lang::Ru
}

pub fn apply(settings: &Settings) {
    crate::logger::set_enabled(settings.general.problem_log);
    LANG.store(
        match settings.general.language {
            Lang::En => 0,
            Lang::Ru => 1,
            Lang::PtBr => 2,
            Lang::EsLa => 3,
        },
        Ordering::Relaxed,
    );
    let look = &settings.appearance;
    // A background color the user picked decides on its own whether text is light or dark.
    let custom = match look.background {
        BackgroundMode::Color => Some(look.bg_color & 0xffffff),
        // Behind a picture the color is optional: it tints the top bar, player and panels.
        BackgroundMode::Image if look.bg_tint => Some(look.bg_color & 0xffffff),
        _ => None,
    };
    crate::theme::set_accent(look.accent);
    crate::theme::set_custom_bg(custom);
    crate::theme::set_light(match custom {
        Some(color) => crate::theme::luminance(color) > 0.5,
        None => settings.theme == Theme::Light,
    });
    crate::theme::set_classic(true);
    crate::theme::set_og(true);
    crate::eq::set(settings.equalizer.active());
    crate::tempo::set(settings.tempo.speed, settings.tempo.pitch);
}

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    Ru,
    #[serde(rename = "pt-br")]
    PtBr,
    #[serde(rename = "es-419")]
    EsLa,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Buttons {
    #[default]
    Windows,
    Macos,
}

/// The app icon: the app's own picture, one of the discs that ship with the app, or a picture
/// the user added. It is stored as text ("3", "disc-4", "custom"); anything unknown, such as an
/// icon from an older version that no longer exists, falls back to the app's own picture instead
/// of making the whole settings file unreadable.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(from = "serde_json::Value", into = "String")]
pub enum AppIcon {
    /// The app's own icon, the one built into the executable.
    #[default]
    Original,
    /// One of the pictures in `DISCS`, by position.
    Disc(u8),
    /// The picture the user added themselves, kept in the app's data folder.
    Custom,
}

/// The app's own icon picture.
const ORIGINAL_ICON: &[u8] = include_bytes!("../assets/appicons/3.png");

/// The pictures that ship with the app next to its own icon, in the order they are offered.
const DISCS: [&[u8]; 13] = [
    include_bytes!("../assets/appicons/disc-01.png"),
    include_bytes!("../assets/appicons/disc-02.png"),
    include_bytes!("../assets/appicons/disc-03.png"),
    include_bytes!("../assets/appicons/disc-04.png"),
    include_bytes!("../assets/appicons/disc-05.png"),
    include_bytes!("../assets/appicons/disc-06.png"),
    include_bytes!("../assets/appicons/disc-07.png"),
    include_bytes!("../assets/appicons/disc-08.png"),
    include_bytes!("../assets/appicons/disc-09.png"),
    include_bytes!("../assets/appicons/disc-10.png"),
    include_bytes!("../assets/appicons/disc-11.png"),
    include_bytes!("../assets/appicons/disc-12.png"),
    include_bytes!("../assets/appicons/disc-13.png"),
];

/// How many icons ship with the app, the app's own one included.
pub const BUNDLED_ICONS: usize = DISCS.len() + 1;

impl AppIcon {
    /// Every icon that ships with the app, in the order the settings offer them.
    pub fn bundled() -> impl Iterator<Item = AppIcon> {
        std::iter::once(AppIcon::Original).chain((0..DISCS.len() as u8).map(AppIcon::Disc))
    }

    /// The position among `bundled()`; the user's own picture has none.
    pub fn index(self) -> Option<usize> {
        match self {
            AppIcon::Original => Some(0),
            AppIcon::Disc(n) if usize::from(n) < DISCS.len() => Some(usize::from(n) + 1),
            _ => None,
        }
    }

    /// The PNG of an icon that ships with the app; the user's own picture is read from disk.
    pub fn picture(self) -> Option<&'static [u8]> {
        match self {
            AppIcon::Original => Some(ORIGINAL_ICON),
            AppIcon::Disc(n) => DISCS.get(usize::from(n)).copied(),
            AppIcon::Custom => None,
        }
    }
}

impl From<AppIcon> for String {
    fn from(icon: AppIcon) -> String {
        match icon {
            // Kept as "3" so a settings file stays readable by the previous version.
            AppIcon::Original => "3".to_owned(),
            AppIcon::Disc(n) => format!("disc-{}", u32::from(n) + 1),
            AppIcon::Custom => "custom".to_owned(),
        }
    }
}

impl From<serde_json::Value> for AppIcon {
    fn from(value: serde_json::Value) -> AppIcon {
        let Some(text) = value.as_str() else {
            return AppIcon::Original;
        };
        if text == "custom" {
            return AppIcon::Custom;
        }
        text.strip_prefix("disc-")
            .and_then(|number| number.parse::<usize>().ok())
            .and_then(|number| number.checked_sub(1))
            .filter(|index| *index < DISCS.len())
            .map_or(AppIcon::Original, |index| AppIcon::Disc(index as u8))
    }
}

/// What is behind the app: the standard dark or light background, one solid color of the
/// user's choice, or a picture of the user's choice.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BackgroundMode {
    Color,
    Image,
    #[default]
    #[serde(other)]
    Default,
}

pub const BG_COLOR_DEFAULT: u32 = 0x121212;
pub const BG_OPACITY_MIN: f32 = 0.1;
pub const BG_BLUR_MAX: f32 = 20.;

/// The colors of the app that the user can change.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Appearance {
    /// The accent color as 0xRRGGBB; `None` keeps the original orange.
    pub accent: Option<u32>,
    pub background: BackgroundMode,
    /// The solid background color as 0xRRGGBB, used when `background` is `Color`.
    pub bg_color: u32,
    /// Use `bg_color` for the app frame (top bar, player, panels) behind a background picture.
    pub bg_tint: bool,
    /// How strongly the background picture shows, from 0.1 to 1.
    pub bg_opacity: f32,
    /// How blurred the background picture is, from 0 (sharp) to 20.
    pub bg_blur: f32,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            accent: None,
            background: BackgroundMode::Default,
            bg_color: BG_COLOR_DEFAULT,
            bg_tint: false,
            bg_opacity: 0.7,
            bg_blur: 0.,
        }
    }
}

impl Appearance {
    /// Brings values from an edited or older settings file back into their valid range.
    fn tidy(&mut self) {
        self.accent = self.accent.map(|color| color & 0xffffff);
        self.bg_color &= 0xffffff;
        self.bg_opacity = if self.bg_opacity.is_finite() {
            self.bg_opacity.clamp(BG_OPACITY_MIN, 1.)
        } else {
            1.
        };
        self.bg_blur = if self.bg_blur.is_finite() {
            self.bg_blur.clamp(0., BG_BLUR_MAX)
        } else {
            0.
        };
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct General {
    pub language: Lang,
    pub close_to_tray: bool,
    pub start_minimized: bool,
    pub streamer_mode: bool,
    pub check_updates_on_startup: bool,
    pub support_drm: bool,
    /// Writes what the player does to a file users can send in.
    pub problem_log: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: Lang::En,
            close_to_tray: true,
            start_minimized: false,
            streamer_mode: false,
            check_updates_on_startup: true,
            support_drm: true,
            problem_log: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    #[cfg_attr(target_os = "macos", default)]
    Left,
    #[cfg_attr(not(target_os = "macos"), default)]
    Right,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Titlebar {
    pub window_buttons: Buttons,
    pub buttons_side: Side,
    pub show_logo: bool,
    pub show_feed: bool,
    pub show_likes: bool,
    pub show_library: bool,
}

impl Default for Titlebar {
    fn default() -> Self {
        Self {
            window_buttons: Buttons::default(),
            buttons_side: Side::default(),
            show_logo: true,
            show_feed: true,
            show_likes: true,
            show_library: true,
        }
    }
}

pub const CONTENT_WIDTH: u32 = 1240;
pub const CONTENT_MIN: u32 = 1240;
pub const CONTENT_MAX: u32 = 3840;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Content {
    Limited,
    #[default]
    #[serde(other)]
    Full,
}

impl Settings {
    pub fn content_limit(&self) -> Option<f32> {
        (self.content == Content::Limited).then(|| {
            self.content_width
                .unwrap_or(CONTENT_WIDTH)
                .clamp(CONTENT_MIN, CONTENT_MAX) as f32
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Dock {
    Normal,
    #[default]
    #[serde(other)]
    Wide,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Timer {
    #[default]
    Remaining,
    Elapsed,
    Off,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum OnPause {
    #[default]
    Hide,
    Show,
    Keep,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum StatusText {
    State,
    #[default]
    Details,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Discord {
    pub enabled: bool,
    pub app_id: String,
    pub details: String,
    pub state: String,
    pub timer: Timer,
    pub on_pause: OnPause,
    /// Shows the line being sung in the member list while synced lyrics play.
    pub lyrics: bool,
}

impl Default for Discord {
    fn default() -> Self {
        Self {
            enabled: true,
            app_id: String::new(),
            details: "{title}".into(),
            state: "{artist}".into(),
            timer: Timer::Remaining,
            on_pause: OnPause::Hide,
            lyrics: false,
        }
    }
}

pub const TEMPLATE_MAX: usize = 128;

/// The equalizer: on or off, and the bands, named after a preset unless edited by hand.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Equalizer {
    pub on: bool,
    /// A preset's name, or empty for the user's own curve.
    pub preset: String,
    pub gains: [f32; crate::eq::BANDS],
    /// The preset whose character (band limits, crunch) plays: kept when the curve is then
    /// edited by hand, so "Radio" stays radio.
    pub effect: String,
}

impl Default for Equalizer {
    fn default() -> Self {
        Self {
            on: false,
            preset: "Flat".into(),
            gains: [0.; crate::eq::BANDS],
            effect: String::new(),
        }
    }
}

impl Equalizer {
    pub fn active(&self) -> Option<([f32; crate::eq::BANDS], crate::eq::Character)> {
        self.on.then(|| (self.gains, self.character()))
    }

    pub fn character(&self) -> crate::eq::Character {
        crate::eq::character(&self.effect)
    }
}

/// Playback speed (1 is normal) and pitch in semitones (0 is normal), set apart from each other.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TempoSettings {
    pub speed: f32,
    pub pitch: f32,
}

impl Default for TempoSettings {
    fn default() -> Self {
        Self {
            speed: 1.,
            pitch: 0.,
        }
    }
}

/// The Winamp-style mini player. The skin itself is kept as a file next to the other cached data.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MiniSettings {
    /// Keep the mini player above other windows.
    pub pinned: bool,
    /// Where the mini player was last left on screen.
    pub x: Option<f32>,
    pub y: Option<f32>,
    /// How many times bigger than the original Winamp size the mini player is drawn (1 to 4).
    pub scale: u32,
    /// The equalizer and the playlist rolled up to their title bars.
    pub eq_shaded: bool,
    pub playlist_shaded: bool,
    /// The playlist's height in skin pixels (116 plus whole 29 pixel rows).
    pub playlist_height: u32,
}

impl Default for MiniSettings {
    fn default() -> Self {
        Self {
            pinned: true,
            x: None,
            y: None,
            scale: 2,
            eq_shaded: false,
            playlist_shaded: false,
            playlist_height: 232,
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub mini: MiniSettings,
    pub app_icon: AppIcon,
    pub theme: Theme,
    pub appearance: Appearance,
    pub general: General,
    pub titlebar: Titlebar,
    pub dock: Dock,
    pub content: Content,
    pub content_width: Option<u32>,
    pub content_bar: bool,
    pub volume_vertical: bool,
    pub discord: Discord,
    pub volume: Option<f32>,
    pub zoom: Option<f32>,
    pub equalizer: Equalizer,
    pub tempo: TempoSettings,
    /// The last version whose "What's new" window was dismissed.
    pub last_seen_version: Option<String>,
    /// The newest notification the user has looked at, so the bell only lights up for newer ones.
    pub notices_seen: Option<String>,
}

const LIMIT: u64 = 256 * 1024;

fn path() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let base = PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support");
    #[cfg(not(target_os = "macos"))]
    let base = PathBuf::from(std::env::var_os("APPDATA")?);
    Some(base.join("dev.scawe.desktop").join("settings.json"))
}

/// True when no settings file exists yet, which means the app has never run on this machine.
pub fn first_run() -> bool {
    path().is_some_and(|path| !path.exists())
}

pub fn load() -> Settings {
    let mut settings: Settings = path()
        .filter(|path| std::fs::metadata(path).is_ok_and(|meta| meta.len() <= LIMIT))
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default();
    // The content width, dock width and top bar alignment options were removed from the
    // settings, so an older settings file must not keep the app in a mode that can no longer
    // be changed: the content is always full width and the dock is always wide.
    settings.content = Content::Full;
    settings.dock = Dock::Wide;
    settings.content_bar = false;
    settings.appearance.tidy();
    settings
}

static WRITING: std::sync::Mutex<u64> = std::sync::Mutex::new(0);
pub fn save_latest(settings: Settings) -> impl std::future::Future<Output = ()> + Send {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let revision = NEXT.fetch_add(1, Ordering::Relaxed);
    async move {
        let Ok(mut saved) = WRITING.lock() else {
            return;
        };
        if *saved >= revision {
            return;
        }
        *saved = revision;
        let result = path()
            .ok_or_else(|| std::io::Error::other("Missing settings path"))
            .and_then(|path| save(&path, &settings));
        drop(saved);
        if result.is_err() {
            crate::native::warn(
                "Could not save settings.",
                "Не удалось сохранить настройки.",
            );
        }
    }
}

fn save(path: &std::path::Path, settings: &Settings) -> std::io::Result<()> {
    let data = match std::fs::read(path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let mut value = data
        .as_deref()
        .map(serde_json::from_slice::<serde_json::Value>)
        .transpose()?
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    let serde_json::Value::Object(ours) = serde_json::to_value(settings)? else {
        return Err(std::io::Error::other("Invalid settings"));
    };
    for (key, field) in ours {
        match (value.get_mut(&key), field) {
            (Some(serde_json::Value::Object(old)), serde_json::Value::Object(new)) => {
                old.extend(new);
            }
            (_, field) => {
                value[&key] = field;
            }
        }
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(&value)?)?;
    std::fs::rename(tmp, path)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn app_icon_reads_old_and_unknown_values() {
        let read = |text: &str| serde_json::from_str::<AppIcon>(text).unwrap();
        // Icons 1 to 8 of older versions are gone; they must not break the settings file.
        assert!(read("\"3\"") == AppIcon::Original);
        assert!(read("\"6\"") == AppIcon::Original);
        assert!(read("\"disc-5\"") == AppIcon::Disc(4));
        assert!(read("\"disc-99\"") == AppIcon::Original);
        assert!(read("\"custom\"") == AppIcon::Custom);
        assert!(read("7") == AppIcon::Original);
        for icon in AppIcon::bundled().chain([AppIcon::Custom]) {
            let text = serde_json::to_string(&icon).unwrap();
            assert!(read(&text) == icon);
        }
        assert!(AppIcon::bundled().count() == BUNDLED_ICONS);
    }

    #[test]
    fn replace_preserves_unknown_fields() {
        let path = std::env::temp_dir().join(format!("scawe-settings-{}.json", std::process::id()));
        std::fs::write(&path, br#"{"general":{"future":1}}"#).unwrap();
        save(&path, &Settings::default()).unwrap();
        let value: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(value["general"]["future"], 1);
        std::fs::remove_file(path).unwrap();
    }
}
