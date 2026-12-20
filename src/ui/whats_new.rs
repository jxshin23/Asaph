use std::time::Duration;

use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, div, prelude::*, px,
};

use super::Root;
use crate::changelog::{self, Line};
use crate::theme;

const PANEL_W: f32 = 480.;

/// The release notes window shown the first time a new version starts.
pub struct WhatsNew {
    version: String,
    lines: Vec<Line>,
}

impl Root {
    /// Opens the window when this is the first start after an update that has notes. Otherwise
    /// the running version is recorded quietly so a later update is recognised as one.
    pub(super) fn whats_new_on_start(&mut self, first_run: bool, cx: &mut Context<Self>) {
        let current = crate::update::current();
        let seen = self.settings.last_seen_version.as_deref();
        if seen == Some(current) {
            return;
        }
        let notes = changelog::is_upgrade(seen, current, first_run)
            .then(|| changelog::notes(current))
            .flatten();
        match notes {
            Some(lines) => {
                self.whats_new = Some(WhatsNew {
                    version: current.to_owned(),
                    lines,
                });
                self.fades.jump("whats-new", 0.);
                self.fades
                    .glide("whats-new", 1., Duration::from_millis(240), 0.);
                cx.notify();
            }
            None => self.mark_version_seen(cx),
        }
    }

    /// Remembered only once the window is dismissed, so an update that was installed while the
    /// app sat in the tray still announces itself the next time the window is opened.
    fn mark_version_seen(&mut self, cx: &mut Context<Self>) {
        self.settings.last_seen_version = Some(crate::update::current().to_owned());
        self.applied.last_seen_version = self.settings.last_seen_version.clone();
        cx.background_spawn(crate::settings::save_latest(self.settings.clone()))
            .detach();
    }

    fn dismiss_whats_new(&mut self, cx: &mut Context<Self>) {
        if self.whats_new.take().is_some() {
            self.mark_version_seen(cx);
        }
        cx.notify();
    }
}

pub fn render(root: &Root, cx: &mut Context<Root>) -> Option<AnyElement> {
    let notes = root.whats_new.as_ref()?;
    let amount = root.fades.value_or("whats-new", 1.).clamp(0., 1.);
    let hover = root.fades.value("whats-new-ok");
    let version = if crate::i18n::ru() {
        format!("Версия {}", notes.version)
    } else {
        format!(
            "{} {}",
            crate::i18n::other("Versão", "Versión", "Version"),
            notes.version
        )
    };
    let body = notes.lines.iter().map(|line| match line {
        Line::Heading(text) => div()
            .pt(px(6.))
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::fg_2())
            .child(text.clone())
            .into_any_element(),
        Line::Item(text) => div()
            .flex()
            .items_start()
            .gap(px(10.))
            .child(
                div()
                    .flex_none()
                    .mt(px(7.))
                    .size(px(6.))
                    .rounded_full()
                    .bg(theme::accent()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .child(text.clone()),
            )
            .into_any_element(),
        Line::Text(text) => div()
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(theme::fg_2())
            .child(text.clone())
            .into_any_element(),
    });
    let panel = div()
        .id("whats-new-panel")
        .w(px(PANEL_W))
        .max_h(px((root.viewport_h - 80.).max(320.)))
        .p(px(28.))
        .flex()
        .flex_col()
        .gap(px(18.))
        .rounded(px(24.))
        .bg(theme::bg())
        .border_1()
        .border_color(theme::stroke())
        .shadow_lg()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(20.))
                        .line_height(px(26.))
                        .font_weight(FontWeight::BOLD)
                        .child(crate::i18n::tr("What's new")),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme::fg_3())
                        .child(version),
                ),
        )
        .child(
            div()
                .id("whats-new-body")
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap(px(10.))
                .overflow_y_scroll()
                .children(body),
        )
        .child(
            div().flex().justify_end().child(
                root.fades
                    .pressable(div().id("whats-new-ok"), "whats-new-ok")
                    .h(px(36.))
                    .px(px(18.))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .cursor_pointer()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(13.))
                    .bg(theme::accent())
                    .text_color(theme::on_accent())
                    .opacity(0.9 + 0.1 * hover)
                    .on_hover(root.fades.hover("whats-new-ok"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.dismiss_whats_new(cx)))
                    .child(crate::i18n::tr("Got it")),
            ),
        );
    Some(
        div()
            .id("whats-new")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::Rgba {
                r: 0.,
                g: 0.,
                b: 0.,
                a: 0.62 * amount,
            })
            .opacity(amount)
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| this.dismiss_whats_new(cx)),
            )
            .child(panel)
            .into_any_element(),
    )
}
