use std::time::Duration;

use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, SharedString, div, img, prelude::*, px, svg,
};

use super::{Root, Updating, artwork, switch};
use crate::settings::{
    AppIcon, BUNDLED_ICONS, BackgroundMode, Buttons, Lang, OnPause, Settings, Side, StatusText,
    Theme, Timer,
};
use crate::theme;

const WIDTH: f32 = 352.;
const TRACK: f32 = 36.;
const KNOB: f32 = 16.;
const ICON: f32 = 20.;
const INSET: f32 = 10.;
const ROW: f32 = 46.;
const PILL: f32 = 12.;
const SLIDE: Duration = Duration::from_millis(320);
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Main,
    Discord,
    AppIcon,
    Look,
    MiniSkin,
}

fn tr(en: &'static str, ru_text: &'static str) -> &'static str {
    match crate::settings::lang() {
        Lang::En => en,
        Lang::Ru => ru_text,
        Lang::PtBr | Lang::EsLa => crate::i18n::tr(en),
    }
}

/// The picture the user added, sized for the settings tile and the header.
pub fn custom_image(scale: f32) -> Option<std::sync::Arc<gpui::Image>> {
    let bytes = crate::native::custom_icon_bytes()?;
    let pixels = ((APP_ICON - 10.) * scale.clamp(1., 4.)).round() as u32;
    let data = sharp(&bytes, pixels).unwrap_or(bytes);
    Some(std::sync::Arc::new(gpui::Image::from_bytes(
        gpui::ImageFormat::Png,
        data,
    )))
}

fn sharp(bytes: &[u8], size: u32) -> Option<Vec<u8>> {
    let image = image::load_from_memory(bytes).ok()?;
    let resized = image.resize_exact(size, size, image::imageops::FilterType::Lanczos3);
    let mut out = std::io::Cursor::new(Vec::new());
    resized.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

const ICON_SMALL: f32 = 24.;

/// The app icon pictures, sized for the settings row, the picker and the header. Each size is
/// made the first time it is drawn: resizing every icon when the app starts would spend CPU and
/// memory on pictures that are never shown.
pub struct IconImages {
    scale: f32,
    small: [std::cell::OnceCell<std::sync::Arc<gpui::Image>>; BUNDLED_ICONS],
    large: [std::cell::OnceCell<std::sync::Arc<gpui::Image>>; BUNDLED_ICONS],
}

impl IconImages {
    pub fn new(scale: f32) -> Self {
        Self {
            scale,
            small: std::array::from_fn(|_| std::cell::OnceCell::new()),
            large: std::array::from_fn(|_| std::cell::OnceCell::new()),
        }
    }

    /// For the row in the settings. `None` for the user's own picture, which is kept apart.
    pub fn small(&self, icon: AppIcon) -> Option<std::sync::Arc<gpui::Image>> {
        self.picture(&self.small, icon, ICON_SMALL)
    }

    /// For the picker and the logo in the header.
    pub fn large(&self, icon: AppIcon) -> Option<std::sync::Arc<gpui::Image>> {
        self.picture(&self.large, icon, APP_ICON - 10.)
    }

    fn picture(
        &self,
        cells: &[std::cell::OnceCell<std::sync::Arc<gpui::Image>>],
        icon: AppIcon,
        size: f32,
    ) -> Option<std::sync::Arc<gpui::Image>> {
        let bytes = icon.picture()?;
        let cell = cells.get(icon.index()?)?;
        let image = cell.get_or_init(|| {
            let pixels = (size * self.scale.clamp(1., 4.)).round() as u32;
            let data = sharp(bytes, pixels).unwrap_or_else(|| bytes.to_vec());
            std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, data))
        });
        Some(image.clone())
    }
}

fn glyph(path: &'static str) -> gpui::Svg {
    svg()
        .path(path)
        .flex_none()
        .size(px(ICON))
        .text_color(theme::fg_2())
}

pub(super) fn toggle(
    id: &'static str,
    on: bool,
    root: &Root,
    cx: &mut Context<Root>,
    change: fn(&mut Settings, bool),
) -> AnyElement {
    let target = if on { 1. } else { 0. };
    let key = format!("{id}-on");
    root.fades
        .glide(key.clone(), target, Duration::from_millis(260), target);
    let value = root.fades.value_or(&key, target);
    let pressed = root.fades.pressed(id);
    let stretch = 3. * pressed;
    let travel = TRACK - KNOB - 4.;
    root.fades
        .pressable(div().id(id), id)
        .flex_none()
        .relative()
        .w(px(TRACK))
        .h(px(KNOB + 4.))
        .rounded_full()
        .cursor_pointer()
        .bg(theme::mix(theme::glass_hover(), theme::dim_3(), value))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            change(&mut this.settings, !on);
            this.save_settings(cx);
        }))
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(2. + travel * value - stretch * value))
                .w(px(KNOB + stretch))
                .h(px(KNOB))
                .rounded_full()
                .bg(gpui::rgb(0xffffff))
                .shadow(vec![gpui::BoxShadow {
                    color: gpui::hsla(0., 0., 0., 0.16),
                    offset: gpui::point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                    inset: false,
                }]),
        )
        .into_any_element()
}

fn choice<T: Copy + PartialEq + 'static>(
    id: &'static str,
    options: &[(T, &'static str)],
    active: T,
    root: &Root,
    cx: &mut Context<Root>,
    change: fn(&mut Settings, T),
) -> AnyElement {
    let choices = options
        .iter()
        .map(|&(value, label)| switch::Choice {
            badge: None,
            label: label.into(),
            icon: None,
            active: value == active,
            on_click: Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                change(&mut this.settings, value);
                this.save_settings(cx);
            })),
        })
        .collect();
    div()
        .relative()
        .flex_none()
        .p(px(3.))
        .rounded_full()
        .bg(theme::glass())
        .child(switch::render(id, 13., choices, root, cx))
        .into_any_element()
}

fn name(text: &'static str) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .text_size(px(15.))
        .line_height(px(20.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

/// The first title bar row picks Windows-style window buttons, which rely on Win32 hit-testing
/// and Segoe glyphs, so macOS leaves it out and always shows its own.
fn platform_titlebar_rows(mut rows: Vec<AnyElement>) -> Vec<AnyElement> {
    if cfg!(target_os = "macos") {
        rows.remove(0);
    }
    rows
}

fn row(icon: &'static str, title: &'static str, control: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(12.))
        .min_h(px(ROW))
        .px(px(INSET))
        .py(px(6.))
        .child(glyph(icon))
        .child(name(title))
        .child(div().ml_auto().child(control))
        .into_any_element()
}

fn stacked(title: &'static str, control: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(8.))
        .px(px(INSET))
        .pt(px(6.))
        .pb(px(10.))
        .child(
            div()
                .text_size(px(14.))
                .line_height(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::fg_2())
                .child(title),
        )
        .child(control)
        .into_any_element()
}

fn nav_row(
    id: &'static str,
    (icon, title): (&'static str, &'static str),
    value: AnyElement,
    screen: Screen,
    root: &Root,
    cx: &mut Context<Root>,
) -> AnyElement {
    let hover = root.fades.value(id);
    root.fades
        .pressable(div().id(id), id)
        .rounded(px(PILL))
        .flex()
        .items_center()
        .gap(px(12.))
        .min_h(px(ROW))
        .px(px(INSET))
        .py(px(6.))
        .cursor_pointer()
        .opacity(root.fades.dim(id))
        .on_hover(root.fades.hover(id))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.settings_go(screen, cx)))
        .child(glyph(icon).text_color(theme::mix(theme::fg_2(), theme::fg(), hover)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(15.))
                .line_height(px(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::mix(
                    theme::fade(theme::fg(), 0.85),
                    theme::fg(),
                    hover,
                ))
                .child(title),
        )
        .child(
            div()
                .text_size(px(14.))
                .text_color(theme::mix(theme::fg_3(), theme::fg_2(), hover))
                .child(value),
        )
        .child(
            svg()
                .path("icons/chevron_right.svg")
                .size(px(14.))
                .flex_none()
                .text_color(theme::mix(theme::fg_3(), theme::fg(), hover)),
        )
        .into_any_element()
}

fn section(
    title: Option<&'static str>,
    lines: bool,
    rows: Vec<AnyElement>,
    foot: Option<&'static str>,
    root: &Root,
    cx: &mut Context<Root>,
) -> AnyElement {
    let closed = title.is_some_and(|title| root.settings_closed.contains(title));
    let open_key = format!("section-open-{}", title.unwrap_or(""));
    let open_target = if closed { 0. } else { 1. };
    root.fades.glide(
        open_key.clone(),
        open_target,
        Duration::from_millis(260),
        open_target,
    );
    let open = root.fades.value_or(&open_key, open_target);
    let count = rows.len();
    let rows: Vec<AnyElement> = rows
        .into_iter()
        .enumerate()
        .flat_map(|(index, row)| {
            let line = (lines && index + 1 < count).then(divider);
            std::iter::once(row).chain(line)
        })
        .collect();
    let header = title.map(|title| {
        let id = SharedString::from(format!("section-{title}"));
        let hover = root.fades.value(&id);
        let target = if closed { 0. } else { 1. };
        let turn_key = format!("section-turn-{title}");
        root.fades
            .glide(turn_key.clone(), target, Duration::from_millis(220), target);
        let turn = root.fades.value_or(&turn_key, target);
        root.fades
            .pressable(div().id(id.clone()), &id)
            .flex()
            .items_center()
            .justify_between()
            .h(px(30.))
            .px(px(INSET))
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::mix(theme::fg_3(), theme::fg_2(), hover))
            .on_hover(root.fades.hover(id))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if !this.settings_closed.remove(title) {
                    this.settings_closed.insert(title);
                }
                cx.notify();
            }))
            .child(title)
            .child(
                svg()
                    .path("icons/chevron_right.svg")
                    .size(px(13.))
                    .text_color(theme::mix(theme::fg_3(), theme::fg_2(), hover))
                    .with_transformation(gpui::Transformation::rotate(gpui::radians(
                        std::f32::consts::FRAC_PI_2 * turn,
                    ))),
            )
    });
    div()
        .flex()
        .flex_col()
        .children(header)
        .when(!closed, |el| {
            el.child(
                div()
                    .flex()
                    .flex_col()
                    .opacity(open)
                    .mt(px(-6. * (1. - open)))
                    .children(rows),
            )
            .children(foot.map(|text| {
                div()
                    .pt(px(6.))
                    .px(px(INSET))
                    .opacity(open)
                    .text_size(px(12.5))
                    .line_height(px(17.))
                    .text_color(theme::fg_3())
                    .child(text)
            }))
        })
        .into_any_element()
}

fn divider() -> AnyElement {
    div()
        .h(px(1.))
        .ml(px(INSET + ICON + 12.))
        .mr(px(INSET))
        .bg(theme::fade(theme::stroke(), 0.7))
        .into_any_element()
}

fn large(title: &'static str) -> impl IntoElement {
    div()
        .px(px(INSET))
        .pb(px(2.))
        .font_family(DISPLAY)
        .text_size(px(30.))
        .line_height(px(36.))
        .font_weight(FontWeight::BOLD)
        .child(title)
}

fn link(
    id: &'static str,
    text: SharedString,
    root: &Root,
    action: fn(&mut Root, &mut Context<Root>),
    accent: bool,
    cx: &mut Context<Root>,
) -> impl IntoElement {
    let hover = root.fades.value(id);
    let color = if accent {
        theme::mix(theme::accent(), theme::fg(), hover * 0.25)
    } else {
        theme::fade(theme::dim_3(), 0.6 + 0.4 * hover)
    };
    root.fades
        .pressable(div().id(id), id)
        .opacity(root.fades.dim(id))
        .text_size(px(13.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .cursor_pointer()
        .on_hover(root.fades.hover(id))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| action(this, cx)))
        .child(text)
}

fn icon_image(icon: AppIcon, size: f32, root: &Root) -> impl IntoElement {
    let picture = match icon {
        AppIcon::Custom => root.custom_icon.clone(),
        icon if size > ICON_SMALL => root.icon_images.large(icon),
        icon => root.icon_images.small(icon),
    };
    div().flex_none().size(px(size)).children(picture.map(|picture| {
        img(picture)
            .size(px(size))
            .rounded(px(size * 0.22))
            .flex_none()
    }))
}

fn back(root: &Root, cx: &mut Context<Root>) -> impl IntoElement {
    let id = "settings-back";
    let hover = root.fades.value(id);
    div().flex().child(
        root.fades
            .pressable(div().id(id), id)
            .opacity(root.fades.dim(id))
            .flex()
            .items_center()
            .gap(px(2.))
            .cursor_pointer()
            .text_size(px(15.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::mix(theme::accent(), theme::fg(), hover * 0.3))
            .on_hover(root.fades.hover(id))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.settings_go(Screen::Main, cx)))
            .child(
                svg()
                    .path("icons/back.svg")
                    .size(px(16.))
                    .text_color(theme::accent()),
            )
            .child(tr("Settings", "Настройки")),
    )
}

fn row_note(
    icon: &'static str,
    title: &'static str,
    note: &'static str,
    control: AnyElement,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .min_h(px(ROW + 8.))
        .px(px(INSET))
        .py(px(6.))
        .child(glyph(icon))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(name(title))
                .child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .text_color(theme::fg_3())
                        .child(note),
                ),
        )
        .child(div().flex_none().child(control))
        .into_any_element()
}

fn zoom_control(root: &Root, cx: &mut Context<Root>) -> AnyElement {
    let step = |id: &'static str, label: &'static str, delta: f32, cx: &mut Context<Root>| {
        let hover = root.fades.value(id);
        root.fades
            .pressable(div().id(id), id)
            .size(px(26.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .bg(theme::mix(theme::glass(), theme::glass_hover(), hover))
            .text_size(px(15.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::fg())
            .on_hover(root.fades.hover(id))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.zoom_to(this.zoom + delta, window, cx)
            }))
            .child(label)
    };
    let value = format!("{}%", (root.zoom * 100.).round() as i32);
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(step("zoom-out", "\u{2212}", -0.1, cx))
        .child(
            root.fades
                .pressable(div().id("zoom-reset"), "zoom-reset")
                .min_w(px(48.))
                .flex()
                .justify_center()
                .cursor_pointer()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::fg_2())
                .on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.zoom_to(1., window, cx)),
                )
                .child(value),
        )
        .child(step("zoom-in", "+", 0.1, cx))
        .into_any_element()
}

fn locked(control: AnyElement) -> AnyElement {
    div()
        .relative()
        .opacity(0.4)
        .child(control)
        .child(div().absolute().inset_0().occlude())
        .into_any_element()
}

/// Four language names are wider than the panel, so they sit under the title in two rows.
fn language_rows(root: &Root, cx: &mut Context<Root>) -> AnyElement {
    let active = root.settings.general.language;
    let first = choice(
        "set-lang",
        &[(Lang::En, "English"), (Lang::Ru, "Русский")],
        active,
        root,
        cx,
        |s, v| s.general.language = v,
    );
    let second = choice(
        "set-lang-more",
        &[
            (Lang::PtBr, "Português (BR)"),
            (Lang::EsLa, "Español (LA)"),
        ],
        active,
        root,
        cx,
        |s, v| s.general.language = v,
    );
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .px(px(INSET))
        .py(px(6.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .min_h(px(ROW - 12.))
                .child(glyph("icons/set_language.svg"))
                .child(name(tr("Language", "Язык"))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(6.))
                .child(first)
                .child(second),
        )
        .into_any_element()
}

fn main_screen(root: &Root, cx: &mut Context<Root>) -> AnyElement {
    let s = &root.settings;
    let general = section(
        Some(tr("General", "Основные")),
        true,
        vec![
            language_rows(root, cx),
            row(
                "icons/set_tray.svg",
                tr("Close to tray", "Сворачивать в трей"),
                toggle("set-tray", s.general.close_to_tray, root, cx, |s, v| {
                    s.general.close_to_tray = v
                }),
            ),
            row(
                "icons/set_minimized.svg",
                tr("Start minimized", "Запускать свёрнутым"),
                toggle("set-min", s.general.start_minimized, root, cx, |s, v| {
                    s.general.start_minimized = v
                }),
            ),
            row(
                "icons/set_refresh.svg",
                tr(
                    "Check for updates on startup",
                    "Проверять обновления при запуске",
                ),
                toggle(
                    "set-upd",
                    s.general.check_updates_on_startup,
                    root,
                    cx,
                    |s, v| s.general.check_updates_on_startup = v,
                ),
            ),
        ],
        None,
        root,
        cx,
    );
    let webview = crate::web::available();
    let drm = toggle(
        "set-drm",
        s.general.support_drm && webview,
        root,
        cx,
        |s, v| s.general.support_drm = v,
    );
    let playback = section(
        Some(tr("Playback", "Воспроизведение")),
        true,
        vec![row_note(
            "icons/set_drm.svg",
            tr("Support DRM", "Поддержка DRM"),
            if webview {
                tr("Requires WebView2", "Требуется WebView2")
            } else {
                tr("WebView2 is not installed", "WebView2 не установлен")
            },
            if webview { drm } else { locked(drm) },
        )],
        Some(tr(
            "Protected tracks play through the official SoundCloud player. It uses about 150 MB of memory while such a track is playing.",
            "Защищённые треки играют через официальный плеер SoundCloud. Пока такой трек играет, он занимает около 150 МБ памяти.",
        )),
        root,
        cx,
    );
    let skin_name: SharedString = if crate::skin::has_custom() {
        crate::skin::name()
            .unwrap_or_else(|| tr("Custom", "Свой").to_string())
            .into()
    } else {
        tr("Default", "По умолчанию").into()
    };
    let mini_rows = vec![
        nav_row(
            "set-mini-skin",
            ("icons/set_minimized.svg", tr("Skin", "Скин")),
            div()
                .max_w(px(150.))
                .truncate()
                .child(skin_name)
                .into_any_element(),
            Screen::MiniSkin,
            root,
            cx,
        ),
        row(
            "icons/set_tray.svg",
            tr("Always on top", "Поверх всех окон"),
            toggle("set-mini-pin", s.mini.pinned, root, cx, |s, v| {
                s.mini.pinned = v
            }),
        ),
    ];
    let mini = section(
        Some(tr("Mini player", "Мини-плеер")),
        true,
        mini_rows,
        Some(tr(
            "Open it with the button left of the minimize button. Skins are classic Winamp .wsz files, and every one you add is kept so you can switch between them.",
            "Открывается кнопкой слева от кнопки «Свернуть». Скины — классические файлы Winamp .wsz, и каждый добавленный скин сохраняется, чтобы между ними можно было переключаться.",
        )),
        root,
        cx,
    );
    let appearance_rows = vec![
        nav_row(
            "set-icon",
            (
                "icons/set_app_icon.svg",
                tr("App icon", "Иконка приложения"),
            ),
            icon_image(s.app_icon, ICON_SMALL, root).into_any_element(),
            Screen::AppIcon,
            root,
            cx,
        ),
        row(
            "icons/set_theme.svg",
            tr("Theme", "Тема"),
            choice(
                "set-theme",
                &[
                    (Theme::Light, tr("Light", "Светлая")),
                    (Theme::Dark, tr("Dark", "Тёмная")),
                ],
                s.theme,
                root,
                cx,
                |s, v| s.theme = v,
            ),
        ),
        nav_row(
            "set-look",
            (
                "icons/image.svg",
                tr("Colors & background", "Цвета и фон"),
            ),
            div()
                .size(px(14.))
                .rounded_full()
                .bg(theme::orange())
                .into_any_element(),
            Screen::Look,
            root,
            cx,
        ),
        row(
            "icons/search.svg",
            tr("Zoom", "Масштаб"),
            zoom_control(root, cx),
        ),
        row(
            "icons/speaker_body.svg",
            tr("Vertical volume", "Вертикальная громкость"),
            toggle(
                "set-volume-vertical",
                s.volume_vertical,
                root,
                cx,
                |s, v| s.volume_vertical = v,
            ),
        ),
    ];
    let appearance = section(
        Some(tr("Appearance", "Оформление")),
        true,
        appearance_rows,
        None,
        root,
        cx,
    );
    let titlebar = section(
        Some(tr("Title bar", "Заголовок окна")),
        true,
        platform_titlebar_rows(vec![
            row(
                "icons/set_buttons.svg",
                tr("Window buttons", "Кнопки окна"),
                choice(
                    "set-buttons",
                    &[(Buttons::Macos, "macOS"), (Buttons::Windows, "Windows")],
                    s.titlebar.window_buttons,
                    root,
                    cx,
                    |s, v| s.titlebar.window_buttons = v,
                ),
            ),
            row(
                "icons/set_side.svg",
                tr("Buttons position", "Расположение кнопок"),
                choice(
                    "set-side",
                    &[
                        (Side::Left, tr("Left", "Слева")),
                        (Side::Right, tr("Right", "Справа")),
                    ],
                    s.titlebar.buttons_side,
                    root,
                    cx,
                    |s, v| s.titlebar.buttons_side = v,
                ),
            ),
            row(
                "icons/logo.svg",
                tr("Logo", "Логотип"),
                toggle("set-logo", s.titlebar.show_logo, root, cx, |s, v| {
                    s.titlebar.show_logo = v
                }),
            ),
            row(
                "icons/feed.svg",
                tr("Feed tab", "Вкладка «Лента»"),
                toggle("set-feed", s.titlebar.show_feed, root, cx, |s, v| {
                    s.titlebar.show_feed = v
                }),
            ),
            row(
                "icons/heart.svg",
                tr("Likes tab", "Вкладка «Лайки»"),
                toggle("set-likes", s.titlebar.show_likes, root, cx, |s, v| {
                    s.titlebar.show_likes = v
                }),
            ),
            row(
                "icons/library.svg",
                tr("Library tab", "Вкладка «Библиотека»"),
                toggle("set-library", s.titlebar.show_library, root, cx, |s, v| {
                    s.titlebar.show_library = v
                }),
            ),
        ]),
        None,
        root,
        cx,
    );
    let privacy = section(
        Some(tr("Privacy", "Приватность")),
        true,
        vec![row(
            "icons/set_streamer.svg",
            tr("Streamer mode", "Режим стримера"),
            toggle("set-streamer", s.general.streamer_mode, root, cx, |s, v| {
                s.general.streamer_mode = v
            }),
        )],
        Some(tr(
            "Hides the window from screen sharing and recordings.",
            "Скрывает окно при демонстрации экрана и записи.",
        )),
        root,
        cx,
    );
    let integrations = section(
        Some(tr("Integrations", "Интеграции")),
        true,
        vec![nav_row(
            "set-discord",
            ("icons/set_discord.svg", "Discord"),
            div()
                .child(if s.discord.enabled {
                    tr("On", "Вкл.")
                } else {
                    tr("Off", "Выкл.")
                })
                .into_any_element(),
            Screen::Discord,
            root,
            cx,
        )],
        None,
        root,
        cx,
    );
    let help = section(
        Some(tr("Help", "Помощь")),
        true,
        vec![
            row(
                "icons/hint.svg",
                tr("Record problem log", "Вести журнал ошибок"),
                toggle("set-log-on", s.general.problem_log, root, cx, |s, v| {
                    s.general.problem_log = v
                }),
            ),
            row(
                "icons/list.svg",
                tr("Problem log", "Журнал ошибок"),
                link(
                    "set-log",
                    tr("Show file", "Показать файл").into(),
                    root,
                    |_, cx| {
                        if let Some(path) = crate::logger::path() {
                            cx.reveal_path(&path);
                        }
                    },
                    true,
                    cx,
                )
                .into_any_element(),
            ),
        ],
        Some(tr(
            "If a track won't play, check that the log is on, play the track, wait 15 seconds, then send the file to the developer.",
            "Если трек не играет, убедитесь, что журнал включён, запустите трек, подождите 15 секунд и отправьте файл разработчику.",
        )),
        root,
        cx,
    );
    let status: Option<SharedString> = match &root.updating {
        Updating::Checking => Some(tr("Checking\u{2026}", "Проверка\u{2026}").into()),
        Updating::Latest => Some(tr("You're up to date", "Установлена последняя версия").into()),
        Updating::Installing => Some(tr("Installing\u{2026}", "Установка\u{2026}").into()),
        Updating::Failed => Some(tr("Update failed", "Ошибка обновления").into()),
        _ => None,
    };
    let action: Option<SharedString> = match &root.updating {
        Updating::Available(update) => Some(
            format!(
                "{} {}",
                tr("Install update", "Установить обновление"),
                update.version
            )
            .into(),
        ),
        Updating::Checking | Updating::Installing => None,
        _ => Some(tr("Check for updates", "Проверить обновления").into()),
    };
    let footer = div()
        .pt(px(8.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.))
        .text_size(px(13.))
        .text_color(theme::fg_3())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    svg()
                        .path("icons/logo.svg")
                        .size(px(16.))
                        .text_color(theme::icon_hover()),
                )
                .child(format!("Asaph {}", crate::update::current())),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .children(status.map(|status| div().child(status)))
                .children(action.map(|action| {
                    link(
                        "set-check",
                        action,
                        root,
                        |this, cx| this.update_action(cx),
                        true,
                        cx,
                    )
                })),
        )
        .child(
            div()
                .text_size(px(13.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::fade(theme::fg_3(), 0.6))
                .child("by curze"),
        );
    div()
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(large(tr("Settings", "Настройки")))
        .child(general)
        .child(playback)
        .child(mini)
        .child(appearance)
        .child(titlebar)
        .child(privacy)
        .child(integrations)
        .child(help)
        .child(footer)
        .into_any_element()
}

fn icon_screen(root: &Root, cx: &mut Context<Root>) -> AnyElement {
    let current = root.settings.app_icon;
    let mut tile = |index: usize, icon: AppIcon, picture: std::sync::Arc<gpui::Image>| {
        let id = SharedString::from(format!("app-icon-{index}"));
        let hover = root.fades.value(&id);
        let target = if icon == current { 1. } else { 0. };
        let pick_key = format!("app-icon-pick-{index}");
        root.fades
            .tween(pick_key.clone(), target, Duration::from_millis(240), target);
        let picked = root.fades.value_or(&pick_key, target);
        root.fades
            .pressable(div().id(id.clone()), &id)
            .flex_none()
            .size(px(APP_ICON))
            .p(px(3.))
            .rounded(px(APP_ICON * 0.27))
            .border_2()
            .border_color(theme::mix(
                theme::fade(theme::fg(), 0.),
                theme::fg(),
                picked.max(hover * 0.25),
            ))
            .cursor_pointer()
            .opacity(root.fades.dim(&id))
            .on_hover(root.fades.hover(id.clone()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.settings.app_icon = icon;
                this.save_settings(cx);
            }))
            .child(
                img(picture)
                    .size(px(APP_ICON - 10.))
                    .rounded(px((APP_ICON - 10.) * 0.22))
                    .flex_none(),
            )
            .into_any_element()
    };
    let mut tiles: Vec<AnyElement> = AppIcon::bundled()
        .enumerate()
        .filter_map(|(index, icon)| Some(tile(index, icon, root.icon_images.large(icon)?)))
        .collect();
    if let Some(picture) = root.custom_icon.clone() {
        tiles.push(tile(BUNDLED_ICONS, AppIcon::Custom, picture));
    }
    // Empty slots keep the last row in the same columns as the rows above it.
    while tiles.len() % ICON_COLUMNS != 0 {
        tiles.push(div().flex_none().size(px(APP_ICON)).into_any_element());
    }
    let add_id = "app-icon-add";
    let add_hover = root.fades.value(add_id);
    let add_picture = root
        .fades
        .pressable(div().id(add_id), add_id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .h(px(42.))
        .rounded(px(12.))
        .bg(theme::mix(theme::glass(), theme::glass_hover(), add_hover))
        .cursor_pointer()
        .opacity(root.fades.dim(add_id))
        .on_hover(root.fades.hover(add_id))
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            this.pick_custom_icon(window, cx)
        }))
        .child(
            svg()
                .path("icons/image.svg")
                .size(px(18.))
                .flex_none()
                .text_color(theme::fg_2()),
        )
        .child(
            div()
                .text_size(px(13.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::fg())
                .child(tr("Add picture", "Добавить картинку")),
        );
    div()
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(large(tr("App icon", "Иконка приложения")))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .px(px(INSET))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_between()
                        .gap_y(px(10.))
                        .children(tiles),
                )
                .child(add_picture)
                .child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(17.))
                        .text_color(theme::fg_3())
                        .child(tr(
                            "Used for the window, the taskbar, the tray and the top-left corner. Add picture lets you choose your own PNG.",
                            "Используется для окна, панели задач, трея и левого верхнего угла. «Добавить картинку» позволяет выбрать свой PNG.",
                        )),
                ),
        )
        .into_any_element()
}

/// A wide button for the skin screen: an icon and a label.
fn skin_button(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    root: &Root,
    action: fn(&mut Root, &mut Context<Root>),
    cx: &mut Context<Root>,
) -> AnyElement {
    let hover = root.fades.value(id);
    root.fades
        .pressable(div().id(id), id)
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .h(px(42.))
        .rounded(px(12.))
        .bg(theme::mix(theme::glass(), theme::glass_hover(), hover))
        .cursor_pointer()
        .opacity(root.fades.dim(id))
        .on_hover(root.fades.hover(id))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| action(this, cx)))
        .child(
            svg()
                .path(icon)
                .size(px(18.))
                .flex_none()
                .text_color(theme::fg_2()),
        )
        .child(
            div()
                .text_size(px(13.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::fg())
                .child(label),
        )
        .into_any_element()
}

const SKIN_PREVIEW_W: f32 = 320.;
const SKIN_PREVIEW_H: f32 = 135.;
/// The mini player's main window is 275 by 116 skin pixels; the small pictures keep that shape.
const SKIN_ASPECT: f32 = 275. / 116.;

/// One skin in the list: its picture and name. Tapping it switches the mini player to it. A
/// saved skin has a bin in its corner that deletes it. `name` is `None` for the built-in skin.
fn skin_tile(
    name: Option<String>,
    active: bool,
    root: &Root,
    cx: &mut Context<Root>,
) -> AnyElement {
    let id: SharedString = format!("mini-skin-tile:{}", name.as_deref().unwrap_or_default()).into();
    let hover = root.fades.value(&id);
    let label: SharedString = match &name {
        Some(name) => name.clone().into(),
        None => tr("Default skin", "Скин по умолчанию").into(),
    };
    let picture = match crate::skin::thumbnail(name.as_deref()) {
        Some(image) => img(image)
            .w_full()
            .aspect_ratio(SKIN_ASPECT)
            .rounded(px(6.))
            .into_any_element(),
        None => div()
            .w_full()
            .aspect_ratio(SKIN_ASPECT)
            .rounded(px(6.))
            .bg(theme::glass_hover())
            .into_any_element(),
    };
    let pick = name.clone();
    let tile = root
        .fades
        .pressable(div().id(id.clone()), &id)
        .w_full()
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(6.))
        .rounded(px(12.))
        .border_2()
        .border_color(theme::mix(
            theme::fade(theme::accent(), 0.),
            theme::accent(),
            if active { 1. } else { 0. },
        ))
        .bg(theme::mix(theme::glass(), theme::glass_hover(), hover))
        .cursor_pointer()
        .opacity(root.fades.dim(&id))
        .on_hover(root.fades.hover(id.clone()))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| match &pick {
            Some(name) => this.select_mini_skin(name, cx),
            None => this.reset_mini_skin(cx),
        }))
        .child(picture)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .px(px(2.))
                .h(px(18.))
                .children(active.then(|| {
                    svg()
                        .path("icons/check.svg")
                        .size(px(14.))
                        .flex_none()
                        .text_color(theme::accent())
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::fg())
                        .child(label),
                ),
        );
    let mut holder = div().relative().flex_1().min_w_0().child(tile);
    if let Some(name) = name {
        let bin_id: SharedString = format!("{id}-delete").into();
        let bin_hover = root.fades.value(&bin_id);
        holder = holder.child(
            div()
                .id(bin_id.clone())
                .absolute()
                .top(px(12.))
                .right(px(12.))
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(theme::mix(
                    gpui::rgba(0x000000a0),
                    gpui::rgba(0x000000e0),
                    bin_hover,
                ))
                .cursor_pointer()
                .opacity(0.8 + 0.2 * bin_hover)
                .on_hover(root.fades.hover(bin_id))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.remove_mini_skin(&name, cx)
                }))
                .child(
                    svg()
                        .path("icons/trash.svg")
                        .size(px(13.))
                        .flex_none()
                        .text_color(gpui::rgba(0xffffffff)),
                ),
        );
    }
    holder.into_any_element()
}

/// The mini player's skins: the one in use with a big preview, buttons to add skins from files
/// and to open the website where skins can be downloaded, and a grid of every skin added so
/// far to switch between. The screen scrolls, so any number of skins fits.
fn mini_skin_screen(root: &Root, cx: &mut Context<Root>) -> AnyElement {
    let active = crate::skin::name();
    let saved = crate::skin::list();
    let name: SharedString = match &active {
        Some(name) => name.clone().into(),
        None => tr("Default skin", "Скин по умолчанию").into(),
    };
    let picture = match crate::skin::preview() {
        Some(image) => div()
            .flex()
            .justify_center()
            .child(
                img(image)
                    .w(px(SKIN_PREVIEW_W))
                    .h(px(SKIN_PREVIEW_H))
                    .rounded(px(6.))
                    .flex_none(),
            )
            .into_any_element(),
        None => div().h(px(SKIN_PREVIEW_H)).into_any_element(),
    };
    let current = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .p(px(12.))
        .rounded(px(14.))
        .bg(theme::glass())
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::fg_3())
                .child(tr("Current skin", "Текущий скин")),
        )
        .child(picture)
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::fg())
                .truncate()
                .child(name),
        );
    let buttons = vec![
        skin_button(
            "mini-skin-add",
            "icons/playlist_add.svg",
            tr("Add", "Добавить"),
            root,
            |this, cx| this.pick_mini_skin(cx),
            cx,
        ),
        skin_button(
            "mini-skin-look",
            "icons/search.svg",
            tr("Look for", "Найти"),
            root,
            |_, cx| cx.open_url("https://skins.webamp.org/"),
            cx,
        ),
    ];
    // The built-in skin first, then every skin that was added, two to a row.
    let mut everything: Vec<Option<String>> = vec![None];
    everything.extend(saved.iter().cloned().map(Some));
    let mut rows: Vec<AnyElement> = Vec::new();
    for pair in everything.chunks(2) {
        let mut row = div().flex().gap(px(10.));
        for entry in pair {
            let is_active = *entry == active;
            row = row.child(skin_tile(entry.clone(), is_active, root, cx));
        }
        if pair.len() == 1 {
            // Keeps a lone tile the size of the others.
            row = row.child(div().flex_1().min_w_0());
        }
        rows.push(row.into_any_element());
    }
    let list_title = format!("{} ({})", tr("Your skins", "Ваши скины"), saved.len());
    let list = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::fg_3())
                .child(list_title),
        )
        .children(rows);
    div()
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(large(tr("Mini player skin", "Скин мини-плеера")))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .px(px(INSET))
                .child(current)
                .child(div().flex().gap(px(10.)).children(buttons))
                .child(list)
                .child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(17.))
                        .text_color(theme::fg_3())
                        .child(tr(
                            "Add saves one or more skin files from your computer, and every skin you add stays in the list. Tap a skin to switch to it, or the bin on it to delete it. Look for opens a website where you can download more skins. Skins are classic Winamp .wsz files.",
                            "«Добавить» сохраняет один или несколько файлов скинов с компьютера, и каждый добавленный скин остаётся в списке. Нажмите на скин, чтобы переключиться на него, или на корзину на нём, чтобы удалить. «Найти» открывает сайт, где можно скачать другие скины. Скины — классические файлы Winamp .wsz.",
                        )),
                ),
        )
        .into_any_element()
}

const APP_ICON: f32 = 70.;
/// How many icons fit in a row of the picker.
const ICON_COLUMNS: usize = 4;

const ACCENTS: [u32; 10] = [
    0xff5500, 0xff3b30, 0xff2d92, 0xaf52de, 0x5e5ce6, 0x0a84ff, 0x30c8d9, 0x30d158, 0xffd60a,
    0xffffff,
];
const BACKGROUNDS: [u32; 10] = [
    0x121212, 0x000000, 0x1c1c1e, 0x0d1b2a, 0x1a1033, 0x2b1214, 0x0f2a1d, 0x2a1f14, 0xf5f5f7,
    0xffffff,
];

/// A color typed as `ff5500` or `#ff5500`.
pub(super) fn parse_hex(text: &str) -> Option<u32> {
    let text = text.trim().trim_start_matches('#');
    if text.len() != 6 || !text.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(text, 16).ok()
}

/// The background picture as PNG bytes, blurred by `blur`. A blurred picture is shrunk first:
/// it is stretched over the window anyway and blurring a small picture is much faster.
pub fn background_png(blur: f32) -> Option<Vec<u8>> {
    const BLUR_SIDE: u32 = 960;
    let bytes = crate::native::background_bytes()?;
    if blur < 0.5 {
        return Some(bytes);
    }
    let mut image = image::load_from_memory(&bytes).ok()?;
    if image.width().max(image.height()) > BLUR_SIDE {
        image = image.resize(BLUR_SIDE, BLUR_SIDE, image::imageops::FilterType::Triangle);
    }
    let blurred = image::imageops::blur(&image.to_rgba8(), blur);
    let mut out = std::io::Cursor::new(Vec::new());
    blurred.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

fn swatches(
    prefix: &'static str,
    colors: &[u32],
    current: u32,
    set: fn(&mut Root, u32, &mut Context<Root>),
    root: &Root,
    cx: &mut Context<Root>,
) -> AnyElement {
    let tiles: Vec<AnyElement> = colors
        .iter()
        .enumerate()
        .map(|(index, &color)| {
            let id = SharedString::from(format!("{prefix}-{index}"));
            let hover = root.fades.value(&id);
            let chosen: f32 = if current == color { 1. } else { 0. };
            root.fades
                .pressable(div().id(id.clone()), &id)
                .flex_none()
                .size(px(32.))
                .p(px(3.))
                .rounded_full()
                .border_2()
                .border_color(theme::mix(
                    theme::fade(theme::fg(), 0.),
                    theme::fg(),
                    chosen.max(hover * 0.35),
                ))
                .cursor_pointer()
                .opacity(root.fades.dim(&id))
                .on_hover(root.fades.hover(id.clone()))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| set(this, color, cx)))
                .child(
                    div()
                        .size_full()
                        .rounded_full()
                        .bg(gpui::rgb(color))
                        .border_1()
                        .border_color(theme::stroke()),
                )
                .into_any_element()
        })
        .collect();
    div()
        .flex()
        .flex_wrap()
        .gap(px(6.))
        .children(tiles)
        .into_any_element()
}

fn hex_control(
    id: &'static str,
    input: &gpui::Entity<super::input::TextInput>,
    color: u32,
    target: super::picker::Target,
    root: &Root,
    cx: &mut Context<Root>,
) -> AnyElement {
    let (pick_id, open) = match target {
        super::picker::Target::Accent => ("accent-pick", root.picker),
        super::picker::Target::Background => ("bg-pick-color", root.picker),
    };
    let open = open.is_some_and(|picker| picker.target == target);
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        // Clicking the color opens the picker; the hex box is still there for typing a code.
        .child(super::picker::button(pick_id, color, open, target, root, cx))
        .child(
            super::field::field(id, input, None, root, cx)
                .w(px(130.))
                .h(px(34.)),
        )
        .into_any_element()
}

/// The hex box with the picker panel under it while the picker is open.
fn color_control(
    hex: AnyElement,
    extra: Option<AnyElement>,
    target: super::picker::Target,
    root: &Root,
    cx: &mut Context<Root>,
) -> AnyElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(14.))
                .child(hex)
                .children(extra),
        )
        .children(super::picker::panel(target, root, cx))
        .into_any_element()
}

fn stepper(
    ids: [&'static str; 2],
    value: String,
    actions: [fn(&mut Root, &mut Context<Root>); 2],
    root: &Root,
    cx: &mut Context<Root>,
) -> AnyElement {
    let step = |id: &'static str,
                label: &'static str,
                action: fn(&mut Root, &mut Context<Root>),
                cx: &mut Context<Root>| {
        let hover = root.fades.value(id);
        root.fades
            .pressable(div().id(id), id)
            .size(px(26.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .bg(theme::mix(theme::glass(), theme::glass_hover(), hover))
            .text_size(px(15.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::fg())
            .on_hover(root.fades.hover(id))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| action(this, cx)))
            .child(label)
    };
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(step(ids[0], "\u{2212}", actions[0], cx))
        .child(
            div()
                .min_w(px(48.))
                .flex()
                .justify_center()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::fg_2())
                .child(value),
        )
        .child(step(ids[1], "+", actions[1], cx))
        .into_any_element()
}

fn look_screen(root: &Root, cx: &mut Context<Root>) -> AnyElement {
    let look = &root.settings.appearance;
    let accent = look.accent.unwrap_or(theme::ORANGE);
    let accent_section = section(
        Some(tr("Accent color", "Цвет акцента")),
        true,
        vec![
            stacked(
                tr("Color", "Цвет"),
                swatches("accent", &ACCENTS, accent, Root::set_accent, root, cx),
            ),
            stacked(
                tr("Custom color", "Свой цвет"),
                color_control(
                    hex_control(
                        "accent-hex",
                        &root.accent_input,
                        accent,
                        super::picker::Target::Accent,
                        root,
                        cx,
                    ),
                    Some(
                        link(
                            "accent-reset",
                            tr("Reset", "Сбросить").into(),
                            root,
                            |this, cx| this.set_accent(theme::ORANGE, cx),
                            false,
                            cx,
                        )
                        .into_any_element(),
                    ),
                    super::picker::Target::Accent,
                    root,
                    cx,
                ),
            ),
        ],
        Some(tr(
            "Likes, reposts, the progress bar and everything else that is orange.",
            "Лайки, репосты, полоса прогресса и всё остальное, что было оранжевым.",
        )),
        root,
        cx,
    );
    let mut rows = vec![row(
        "icons/image.svg",
        tr("Type", "Тип"),
        choice(
            "set-bg-mode",
            &[
                (BackgroundMode::Default, tr("Default", "Обычный")),
                (BackgroundMode::Color, tr("Color", "Цвет")),
                (BackgroundMode::Image, tr("Picture", "Картинка")),
            ],
            look.background,
            root,
            cx,
            |s, v| s.appearance.background = v,
        ),
    )];
    let mut foot = None;
    match look.background {
        BackgroundMode::Default => {}
        BackgroundMode::Color => {
            rows.push(stacked(
                tr("Color", "Цвет"),
                swatches(
                    "bg-color",
                    &BACKGROUNDS,
                    look.bg_color,
                    Root::set_bg_color,
                    root,
                    cx,
                ),
            ));
            rows.push(stacked(
                tr("Custom color", "Свой цвет"),
                color_control(
                    hex_control(
                        "bg-hex",
                        &root.bg_input,
                        look.bg_color,
                        super::picker::Target::Background,
                        root,
                        cx,
                    ),
                    None,
                    super::picker::Target::Background,
                    root,
                    cx,
                ),
            ));
            foot = Some(tr(
                "Text and panels adjust to the color you pick, so light colors get dark text.",
                "Текст и панели подстраиваются под выбранный цвет: на светлом фоне текст тёмный.",
            ));
        }
        BackgroundMode::Image => {
            rows.push(row(
                "icons/image.svg",
                tr("Picture", "Картинка"),
                link(
                    "bg-pick",
                    if root.bg_image.is_some() {
                        tr("Change picture", "Сменить картинку").into()
                    } else {
                        tr("Choose picture", "Выбрать картинку").into()
                    },
                    root,
                    |this, cx| this.pick_background(cx),
                    true,
                    cx,
                )
                .into_any_element(),
            ));
            rows.push(row(
                "icons/set_theme.svg",
                tr("Opacity", "Непрозрачность"),
                stepper(
                    ["bg-opacity-down", "bg-opacity-up"],
                    format!("{}%", (look.bg_opacity * 100.).round() as i32),
                    [
                        |this, cx| this.step_bg_opacity(-0.1, cx),
                        |this, cx| this.step_bg_opacity(0.1, cx),
                    ],
                    root,
                    cx,
                ),
            ));
            rows.push(row(
                "icons/set_blur.svg",
                tr("Blur", "Размытие"),
                stepper(
                    ["bg-blur-down", "bg-blur-up"],
                    format!("{}", look.bg_blur.round() as i32),
                    [
                        |this, cx| this.step_bg_blur(-2., cx),
                        |this, cx| this.step_bg_blur(2., cx),
                    ],
                    root,
                    cx,
                ),
            ));
            rows.push(stacked(
                tr("App color", "Цвет приложения"),
                swatches(
                    "bg-image-color",
                    &BACKGROUNDS,
                    if look.bg_tint { look.bg_color } else { u32::MAX },
                    Root::set_bg_color,
                    root,
                    cx,
                ),
            ));
            rows.push(stacked(
                tr("Custom app color", "Свой цвет приложения"),
                color_control(
                    hex_control(
                        "bg-hex",
                        &root.bg_input,
                        look.bg_color,
                        super::picker::Target::Background,
                        root,
                        cx,
                    ),
                    Some(
                        link(
                            "bg-tint-reset",
                            tr("Reset", "Сбросить").into(),
                            root,
                            |this, cx| this.reset_bg_tint(cx),
                            false,
                            cx,
                        )
                        .into_any_element(),
                    ),
                    super::picker::Target::Background,
                    root,
                    cx,
                ),
            ));
            foot = Some(if root.bg_image.is_some() {
                tr(
                    "The picture is stretched to fill the window. PNG, JPG and WebP work.",
                    "Картинка растягивается на всё окно. Подходят PNG, JPG и WebP.",
                )
            } else {
                tr(
                    "Choose a PNG, JPG or WebP picture. It is stretched to fill the window. App color changes the top bar, the player and the panels around the picture.",
                    "Выберите PNG, JPG или WebP. Она растянется на всё окно.",
                )
            });
        }
    }
    let background = section(
        Some(tr("Background", "Фон")),
        true,
        rows,
        foot,
        root,
        cx,
    );
    div()
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(large(tr("Colors & background", "Цвета и фон")))
        .child(accent_section)
        .child(background)
        .into_any_element()
}

static PAUSED_AT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

const TIP: f32 = 230.;

fn hint(id: &'static str, text: &'static str, root: &Root) -> AnyElement {
    let shown = root.fades.value(id);
    div()
        .id(id)
        .relative()
        .flex_none()
        .size(px(14.))
        .rounded_full()
        .cursor_default()
        .bg(gpui::rgb(0x4e5058))
        .on_hover(root.fades.hover(id))
        .child(
            svg()
                .path("icons/hint.svg")
                .size(px(14.))
                .text_color(gpui::rgb(0xdbdee1)),
        )
        .when(shown > 0.01, |el| {
            el.child(
                gpui::deferred(
                    div()
                        .absolute()
                        .bottom(px(16. + 4. * shown))
                        .left(px(7. - TIP / 2.))
                        .justify_center()
                        .w(px(TIP))
                        .flex()
                        .opacity(shown)
                        .child(
                            div()
                                .px(px(10.))
                                .py(px(7.))
                                .rounded(px(8.))
                                .bg(gpui::rgb(0x111214))
                                .border_1()
                                .border_color(gpui::rgba(0xffffff14))
                                .shadow(vec![gpui::BoxShadow {
                                    color: gpui::hsla(0., 0., 0., 0.35),
                                    offset: gpui::point(px(0.), px(4.)),
                                    blur_radius: px(12.),
                                    spread_radius: px(0.),
                                    inset: false,
                                }])
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_center()
                                .text_color(gpui::rgb(0xdbdee1))
                                .child(text),
                        ),
                )
                .with_priority(2),
            )
        })
        .into_any_element()
}

fn preview(root: &Root) -> AnyElement {
    let track = root.now.as_ref().and_then(|now| now.queue.get(now.index));
    let paused = !root.status.playing;
    if let Ok(mut at) = PAUSED_AT.lock() {
        if paused {
            at.get_or_insert_with(std::time::Instant::now);
        } else {
            *at = None;
        }
    }
    let duration = if root.status.duration_ms > 0 {
        root.status.duration_ms
    } else {
        track.map_or(0, |track| track.duration_ms)
    };
    let presence = track.and_then(|track| {
        crate::discord::build(
            &root.settings.discord,
            track,
            root.status.playing,
            root.status.position_ms,
            duration,
            root.discord_lyric().as_deref(),
        )
    });
    let card = div()
        .flex_none()
        .rounded(px(16.))
        .overflow_hidden()
        .bg(gpui::rgb(0x2b2d31))
        .text_color(gpui::rgb(0xdbdee1))
        .flex()
        .flex_col();
    let (Some(track), Some(presence)) = (track, presence) else {
        return card
            .items_center()
            .px(px(16.))
            .py(px(18.))
            .text_size(px(13.))
            .text_color(gpui::rgb(0x949ba4))
            .child(if track.is_some() {
                tr("Activity is hidden right now", "Сейчас статус скрыт")
            } else {
                tr(
                    "Play a track to see the preview",
                    "Включите трек, чтобы увидеть превью",
                )
            })
            .into_any_element();
    };
    let status_line = match presence.status {
        StatusText::State => presence.state.clone(),
        StatusText::Details => presence.details.clone(),
    };
    let note = |color: u32, size: f32| {
        svg()
            .path("icons/note.svg")
            .size(px(size))
            .flex_none()
            .text_color(gpui::rgb(color))
    };
    let member = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(12.))
        .py(px(10.))
        .border_b_1()
        .border_color(gpui::rgb(0x3f4147))
        .child(
            div()
                .flex_none()
                .size(px(32.))
                .rounded_full()
                .bg(gpui::rgb(0x4e5058)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(14.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(gpui::rgb(0xf2f3f5))
                        .child(tr("You", "Вы")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(gpui::rgb(0xb5bac1))
                        .child(note(0x23a55a, 12.))
                        .child(div().min_w_0().truncate().child(status_line))
                        .when(paused && presence.status == StatusText::State, |el| {
                            el.child(hint(
                                "hint-artist",
                                tr(
                                    "On pause the second line is the time, so it shows here instead of the artist.",
                                    "На паузе вторая строка — время, поэтому здесь оно вместо артиста.",
                                ),
                                root,
                            ))
                        }),
                ),
        );
    let time = |text: String| {
        div()
            .flex_none()
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(gpui::rgb(0xb5bac1))
            .child(text)
    };
    let position = root.status.position_ms.min(duration);
    let timer: Option<AnyElement> = match (presence.start_ms, presence.end_ms) {
        (Some(_), Some(_)) if duration > 0 => Some(
            div()
                .mt(px(6.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(time(crate::discord::clock(position)))
                .child(
                    div()
                        .flex_1()
                        .h(px(4.))
                        .rounded(px(2.))
                        .bg(gpui::rgb(0x4e5058))
                        .child(
                            div()
                                .h_full()
                                .rounded(px(2.))
                                .w(gpui::relative(position as f32 / duration as f32))
                                .bg(gpui::rgb(0xf2f3f5)),
                        ),
                )
                .child(time(crate::discord::clock(duration)))
                .into_any_element(),
        ),
        (Some(_), None) => Some(
            div()
                .mt(px(2.))
                .child(time(crate::discord::clock(root.status.position_ms)))
                .into_any_element(),
        ),
        _ if paused => {
            let since = PAUSED_AT
                .lock()
                .ok()
                .and_then(|at| *at)
                .map_or(0, |at| at.elapsed().as_millis() as u64);
            Some(
                div()
                    .mt(px(2.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .text_color(gpui::rgb(0x23a55a))
                    .child(note(0x23a55a, 12.))
                    .child(crate::discord::clock(since))
                    .child(hint(
                        "hint-timer",
                        tr(
                            "Discord draws this timer itself. The app can\u{2019}t hide it.",
                            "Этот таймер рисует сам Discord, приложение не может его убрать.",
                        ),
                        root,
                    ))
                    .into_any_element(),
            )
        }
        _ => None,
    };
    let activity = div()
        .p(px(12.))
        .child(
            div()
                .mb(px(10.))
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("{} SoundCloud", tr("Listening to", "Слушает"))),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(artwork(root.image(track.artwork.as_ref(), 64.), 64., 8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(14.))
                                .line_height(px(18.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(gpui::rgb(0xf2f3f5))
                                .child(presence.details.clone()),
                        )
                        .when(!presence.state.is_empty(), |el| {
                            el.child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .line_height(px(17.))
                                    .text_color(gpui::rgb(0xb5bac1))
                                    .child(presence.state.clone()),
                            )
                        })
                        .children(timer),
                ),
        );
    card.child(member).child(activity).into_any_element()
}

fn discord_screen(root: &Root, cx: &mut Context<Root>) -> AnyElement {
    let d = &root.settings.discord;
    let mut screen = div()
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(large("Discord"))
        .child(section(
            None,
            true,
            vec![row(
                "icons/set_discord.svg",
                tr("Show activity", "Показывать активность"),
                toggle("rpc-on", d.enabled, root, cx, |s, v| s.discord.enabled = v),
            )],
            Some(tr(
                "Activity status in your Discord profile",
                "Статус активности в профиле Discord",
            )),
            root,
            cx,
        ));
    if !d.enabled {
        return screen.into_any_element();
    }
    screen = screen
        .child(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .pb(px(8.))
                        .px(px(INSET))
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::fg_3())
                        .child(tr("Preview", "Превью")),
                )
                .child(preview(root)),
        )
        .child(section(
            Some(tr("Text", "Текст")),
            false,
            vec![
                stacked(
                    tr("First line", "Первая строка"),
                    super::field::field("rpc-details", &root.rpc_details, None, root, cx)
                        .w_full()
                        .into_any_element(),
                ),
                stacked(
                    tr("Second line", "Вторая строка"),
                    super::field::field("rpc-state", &root.rpc_state, None, root, cx)
                        .w_full()
                        .into_any_element(),
                ),
            ],
            Some(tr(
                "Variables: {title}, {artist}.",
                "Переменные: {title}, {artist}.",
            )),
            root,
            cx,
        ))
        .child(section(
            Some(tr("Display", "Отображение")),
            false,
            vec![
                stacked(
                    tr("Time", "Время"),
                    choice(
                        "rpc-timer",
                        &[
                            (Timer::Remaining, tr("Progress", "Прогресс")),
                            (Timer::Elapsed, tr("Elapsed", "Прошло")),
                            (Timer::Off, tr("Off", "Выкл.")),
                        ],
                        d.timer,
                        root,
                        cx,
                        |s, v| s.discord.timer = v,
                    ),
                ),
                stacked(
                    tr("When paused", "На паузе"),
                    choice(
                        "rpc-pause",
                        &[
                            (OnPause::Show, tr("Show", "Показывать")),
                            (OnPause::Hide, tr("Hide", "Скрывать")),
                        ],
                        if d.on_pause == OnPause::Keep {
                            OnPause::Show
                        } else {
                            d.on_pause
                        },
                        root,
                        cx,
                        |s, v| s.discord.on_pause = v,
                    ),
                ),
            ],
            None,
            root,
            cx,
        ))
        .child(section(
            None,
            false,
            vec![row(
                "icons/lyrics.svg",
                tr("Lyrics in member list", "Текст песни в списке участников"),
                toggle("rpc-lyrics", d.lyrics, root, cx, |s, v| {
                    s.discord.lyrics = v
                }),
            )],
            Some(tr(
                "Shows the line being sung while synced lyrics play; otherwise, the track name. \
                 Discord takes an update about every 4 seconds, so quick lines are skipped. \
                 Track names are sent to lyrics services.",
                "Показывает строку, которую сейчас поют, если у трека есть синхронизированный \
                 текст; иначе название трека. Discord принимает обновление примерно раз в \
                 4 секунды, поэтому быстрые строки пропускаются. Названия треков уходят в \
                 сервисы текстов.",
            )),
            root,
            cx,
        ));
    screen.into_any_element()
}

const NAV_TOP: f32 = 56.;
#[cfg(target_os = "macos")]
const DISPLAY: &str = ".SystemUIFont";
#[cfg(not(target_os = "macos"))]
const DISPLAY: &str = "Segoe UI Variable Display";
const RADIUS: f32 = 8.;
const MARGIN: f32 = 6.;
const NAV: f32 = 40.;

fn title(screen: Screen) -> &'static str {
    match screen {
        Screen::Main => tr("Settings", "Настройки"),
        Screen::Discord => "Discord",
        Screen::AppIcon => tr("App icon", "Иконка приложения"),
        Screen::Look => tr("Colors & background", "Цвета и фон"),
        Screen::MiniSkin => tr("Mini player skin", "Скин мини-плеера"),
    }
}

pub fn panel(root: &Root, cx: &mut Context<Root>) -> impl IntoElement {
    let screen = root.settings_screen;
    let shown = root.fades.value_or("settings-screen", 1.);
    let direction = if screen == Screen::Main { -1. } else { 1. };
    let body = match screen {
        Screen::Main => main_screen(root, cx),
        Screen::Discord => discord_screen(root, cx),
        Screen::AppIcon => icon_screen(root, cx),
        Screen::Look => look_screen(root, cx),
        Screen::MiniSkin => mini_skin_screen(root, cx),
    };
    let offset = -f32::from(root.settings_scroll.handle.offset().y);
    let scrolled = if offset > 24. { 1. } else { 0. };
    root.fades.glide(
        "settings-nav",
        scrolled,
        Duration::from_millis(220),
        scrolled,
    );
    let nav_shown = root.fades.value_or("settings-nav", scrolled);
    let sub = screen != Screen::Main;
    let top = NAV_TOP - MARGIN;
    let solid = theme::pick(gpui::rgba(0x161618ff), gpui::rgba(0xf4f4f6ff));
    let shade_height = top + NAV + 24.;
    let nav = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(shade_height))
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded_t(px(RADIUS))
                .opacity(nav_shown)
                .bg(gpui::linear_gradient(
                    180.,
                    gpui::linear_color_stop(
                        theme::fade(solid, 0.92),
                        (top + NAV * 0.6) / shade_height,
                    ),
                    gpui::linear_color_stop(theme::fade(solid, 0.), 1.),
                )),
        )
        .child(
            div()
                .absolute()
                .top(px(top))
                .left(px(18.))
                .right(px(18.))
                .h(px(NAV))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .px(px(96.))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(15.))
                                .font_weight(FontWeight::BOLD)
                                .mt(px(6. * (1. - nav_shown)))
                                .opacity(nav_shown)
                                .child(title(screen)),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left_0()
                        .flex()
                        .items_center()
                        .when(sub, |el| el.child(back(root, cx))),
                ),
        );
    div()
        .id("settings-panel")
        .occlude()
        .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_settings_outside(cx)))
        .relative()
        .size_full()
        .rounded(px(RADIUS))
        .bg(theme::fade(
            theme::mix(theme::bg(), theme::card(), 0.4),
            0.97,
        ))
        .border_1()
        .border_color(theme::stroke())
        .shadow(vec![gpui::BoxShadow {
            color: gpui::hsla(0., 0., 0., 0.3),
            offset: gpui::point(px(0.), px(12.)),
            blur_radius: px(36.),
            spread_radius: px(0.),
            inset: false,
        }])
        .child(
            div()
                .id("settings-scroll")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&root.settings_scroll.handle)
                .child(
                    div()
                        .pt(px(top + if sub { NAV + 4. } else { 2. }))
                        .pb(px(28.))
                        .px(px(8.))
                        .child(
                            div()
                                .opacity(shown)
                                .ml(px((1. - shown) * 40. * direction))
                                .child(body),
                        ),
                ),
        )
        .child(root.settings_scroll.driver())
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(px(28.))
                .rounded_b(px(RADIUS))
                .bg(gpui::linear_gradient(
                    0.,
                    gpui::linear_color_stop(theme::fade(solid, 0.85), 0.),
                    gpui::linear_color_stop(theme::fade(solid, 0.), 1.),
                )),
        )
        .child(nav)
}

pub fn overlay(root: &Root, amount: f32, cx: &mut Context<Root>) -> impl IntoElement {
    div()
        .absolute()
        .top(px(MARGIN))
        .bottom(px(MARGIN))
        .right(px(MARGIN - (1. - amount) * (WIDTH + 48.)))
        .w(px(WIDTH))
        .opacity(amount)
        .child(panel(root, cx))
}

pub fn animate(root: &Root) {
    root.fades.jump("settings-screen", 0.);
    root.fades.glide("settings-screen", 1., SLIDE, 0.);
}
