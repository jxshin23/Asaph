//! The choice shown by "Download track": the song as it is, or with an equalizer preset.

use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, SharedString, div,
    prelude::*, px,
};

use super::{Root, glass};
use crate::api::Item;
use crate::theme;
use crate::transcode::Sound;

impl Root {
    pub(super) fn pick_download(&mut self, item: Item, cx: &mut Context<Self>) {
        self.download_choice = Some(item);
        cx.notify();
    }

    fn close_download_picker(&mut self, cx: &mut Context<Self>) {
        self.download_choice = None;
        cx.notify();
    }

    fn download_as(
        &mut self,
        sound: Option<Sound>,
        label: Option<&'static str>,
        cx: &mut Context<Self>,
    ) {
        if let Some(item) = self.download_choice.take() {
            self.download_track(item, sound, label, cx);
        }
        cx.notify();
    }
}

fn choice(
    id: String,
    label: &'static str,
    sound: Option<Sound>,
    suffix: Option<&'static str>,
    root: &Root,
    cx: &mut Context<Root>,
) -> AnyElement {
    let id = SharedString::from(id);
    let hover = root.fades.value(&id);
    root.fades
        .pressable(div().id(id.clone()), &id)
        .h(px(34.))
        .px(px(14.))
        .flex()
        .items_center()
        .rounded_full()
        .cursor_pointer()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(glass(17., hover))
        .on_hover(root.fades.hover(id))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.download_as(sound, suffix, cx)
        }))
        .child(label)
        .into_any_element()
}

pub fn render(root: &Root, cx: &mut Context<Root>) -> Option<AnyElement> {
    let item = root.download_choice.as_ref()?;
    let mut choices = vec![choice(
        "download-original".into(),
        crate::i18n::tr("Original"),
        None,
        None,
        root,
        cx,
    )];
    let equalizer = &root.settings.equalizer;
    if let Some(sound) = equalizer.active() {
        let suffix = crate::eq::preset(&equalizer.preset).map_or("EQ", |preset| preset.name);
        choices.push(choice(
            "download-current".into(),
            crate::i18n::tr("Current equalizer"),
            Some(sound),
            Some(suffix),
            root,
            cx,
        ));
    }
    // "Flat" changes nothing, which is what "Original" is for.
    for (index, preset) in crate::eq::PRESETS
        .iter()
        .enumerate()
        .filter(|(_, preset)| preset.name != "Flat")
    {
        choices.push(choice(
            format!("download-preset-{index}"),
            crate::i18n::tr(preset.name),
            Some((preset.gains, preset.character)),
            Some(preset.name),
            root,
            cx,
        ));
    }
    let panel = div()
        .id("download-picker-panel")
        .w(px(460.))
        .max_h(px((root.viewport_h - 80.).max(320.)))
        .overflow_y_scroll()
        .p(px(24.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .rounded(px(20.))
        .bg(theme::bg())
        .border_1()
        .border_color(theme::stroke())
        .shadow_lg()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .text_size(px(18.))
                .font_weight(FontWeight::BOLD)
                .child(crate::i18n::tr("Download track")),
        )
        .child(
            div()
                .truncate()
                .text_color(theme::fg_3())
                .child(item.title.clone()),
        )
        .child(div().flex().flex_wrap().gap(px(8.)).children(choices));
    Some(
        div()
            .id("download-picker")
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
                a: 0.62,
            })
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| this.close_download_picker(cx)),
            )
            .child(panel)
            .into_any_element(),
    )
}
