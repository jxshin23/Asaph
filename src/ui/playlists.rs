//! Creating and deleting playlists: the button in the library and the two small dialogs.

use gpui::{
    AnyElement, ClickEvent, Context, Entity, FontWeight, MouseButton, MouseDownEvent, SharedString,
    Window, div, prelude::*, px,
};

use super::input::{Cancel, Submit, TextInput};
use super::pages::segments;
use super::{Lib, Owned, Page, Root, glass};
use crate::theme;

const TITLE_MAX: usize = 100;

pub enum Dialog {
    Create {
        title: Entity<TextInput>,
        private: bool,
        /// The song the new playlist starts with, when made from a song's menu.
        track: Option<u64>,
        saving: bool,
        failed: Option<String>,
    },
    Delete {
        id: u64,
        name: String,
        saving: bool,
        failed: Option<String>,
    },
}

impl Dialog {
    fn saving(&self) -> bool {
        match self {
            Dialog::Create { saving, .. } | Dialog::Delete { saving, .. } => *saving,
        }
    }
}

impl Root {
    pub(super) fn new_playlist(
        &mut self,
        track: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.library.user_id.is_none() {
            self.sign_in(window, cx);
            return;
        }
        let title =
            cx.new(|cx| TextInput::new(crate::i18n::tr("Playlist title"), TITLE_MAX, cx));
        let focus = title.read(cx).focus_handle().clone();
        window.focus(&focus, cx);
        self.playlist_dialog = Some(Dialog::Create {
            title,
            private: false,
            track,
            saving: false,
            failed: None,
        });
        cx.notify();
    }

    pub(super) fn confirm_delete_playlist(
        &mut self,
        id: u64,
        name: String,
        cx: &mut Context<Self>,
    ) {
        self.playlist_dialog = Some(Dialog::Delete {
            id,
            name,
            saving: false,
            failed: None,
        });
        cx.notify();
    }

    fn close_playlist_dialog(&mut self, cx: &mut Context<Self>) {
        if self.playlist_dialog.as_ref().is_some_and(|d| !d.saving()) {
            self.playlist_dialog = None;
            cx.notify();
        }
    }

    fn submit_playlist_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let parent = window.bounds();
        match self.playlist_dialog.as_mut() {
            Some(Dialog::Create {
                title,
                private,
                track,
                saving,
                failed,
            }) => {
                let name = title.read(cx).text().trim().to_owned();
                if name.is_empty() || *saving {
                    return;
                }
                *saving = true;
                *failed = None;
                let private = *private;
                let tracks: Vec<u64> = track.iter().copied().collect();
                cx.notify();
                self.perform(
                    move |session| session.create_playlist_action(&name, private, &tracks),
                    parent,
                    cx,
                    |this, ok, cx| {
                        if ok {
                            this.playlist_dialog = None;
                            this.own_playlists = None;
                            this.load_library_view(cx);
                        } else {
                            this.fail_playlist_dialog("Couldn't create the playlist.");
                        }
                        cx.notify();
                    },
                );
            }
            Some(Dialog::Delete {
                id, saving, failed, ..
            }) => {
                let id = *id;
                if *saving || !self.playlist_writes.insert(id) {
                    return;
                }
                *saving = true;
                *failed = None;
                cx.notify();
                self.perform(
                    move |session| session.delete_playlist_action(id),
                    parent,
                    cx,
                    move |this, ok, cx| {
                        this.playlist_writes.remove(&id);
                        if ok {
                            this.playlist_dialog = None;
                            this.forget_playlist(id, cx);
                        } else {
                            this.fail_playlist_dialog("Couldn't delete the playlist.");
                        }
                        cx.notify();
                    },
                );
            }
            None => {}
        }
    }

    fn fail_playlist_dialog(&mut self, message: &'static str) {
        let message = crate::i18n::tr(message);
        let text = match &self.last_failure {
            Some(reason) => format!("{message} ({reason})"),
            None => message.to_owned(),
        };
        if let Some(Dialog::Create { saving, failed, .. } | Dialog::Delete { saving, failed, .. }) =
            self.playlist_dialog.as_mut()
        {
            *saving = false;
            *failed = Some(text);
        }
    }

    /// Takes a deleted playlist off every list at once, and leaves its page if it is open.
    fn forget_playlist(&mut self, id: u64, cx: &mut Context<Self>) {
        let urn = format!("soundcloud:playlists:{id}");
        let page = self.playlist_page(&urn);
        let collection = &mut self.library_view.collection;
        collection.playlists.retain(|item| item.id != urn);
        collection.albums.retain(|item| item.id != urn);
        collection.created.remove(&urn);
        self.own_playlists = None;
        self.history.retain(|seen| *seen != page);
        self.fetched.remove(&page);
        self.cache_account(cx);
        if self.page == page {
            self.playlist_view = None;
            self.playlist_kind = Owned::All;
            self.show(Page::Library(Lib::Playlists), cx);
        }
    }
}

fn button(
    id: &'static str,
    label: &'static str,
    primary: bool,
    root: &Root,
    cx: &mut Context<Root>,
) -> gpui::Stateful<gpui::Div> {
    let id = SharedString::from(id);
    let hover = root.fades.value(&id);
    root.fades
        .pressable(div().id(id.clone()), &id)
        .flex_none()
        .h(px(36.))
        .px(px(16.))
        .flex()
        .items_center()
        .rounded_full()
        .cursor_pointer()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .map(|el| {
            if primary {
                el.bg(theme::accent())
                    .text_color(theme::on_accent())
                    .opacity(0.9 + 0.1 * hover)
            } else {
                el.child(glass(18., hover))
            }
        })
        .on_hover(root.fades.hover(id))
        .child(crate::i18n::tr(label))
}

pub(super) fn create_button(root: &Root, cx: &mut Context<Root>) -> AnyElement {
    button("lib-create-playlist", "Create playlist", false, root, cx)
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            this.new_playlist(None, window, cx)
        }))
        .into_any_element()
}

pub fn render(root: &Root, cx: &mut Context<Root>) -> Option<AnyElement> {
    let dialog = root.playlist_dialog.as_ref()?;
    let (heading, confirm, saving, failed) = match dialog {
        Dialog::Create { saving, failed, .. } => ("Create playlist", "Create", *saving, failed),
        Dialog::Delete { saving, failed, .. } => ("Delete playlist", "Delete", *saving, failed),
    };
    let body = match dialog {
        Dialog::Create { title, private, .. } => div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(super::field::field(
                "playlist-title",
                title,
                None,
                root,
                cx,
            ))
            .child(segments(
                "playlist-sharing",
                &[
                    (false, crate::i18n::tr("Public")),
                    (true, crate::i18n::tr("Private")),
                ],
                *private,
                root,
                cx,
                |this, value, cx| {
                    if let Some(Dialog::Create { private, .. }) = this.playlist_dialog.as_mut() {
                        *private = value;
                        cx.notify();
                    }
                },
            )),
        Dialog::Delete { name, .. } => div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(div().truncate().child(name.clone()))
            .child(
                div()
                    .text_color(theme::fg_3())
                    .child(crate::i18n::tr("This can't be undone.")),
            ),
    };
    let status = if saving {
        Some(crate::i18n::tr("Saving...").to_owned())
    } else {
        failed.clone()
    };
    let panel = div()
        .id("playlist-dialog-panel")
        .w(px(380.))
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
        .on_action(cx.listener(|this, _: &Submit, window, cx| {
            this.submit_playlist_dialog(window, cx)
        }))
        .on_action(cx.listener(|this, _: &Cancel, _, cx| this.close_playlist_dialog(cx)))
        .child(
            div()
                .text_size(px(18.))
                .font_weight(FontWeight::BOLD)
                .child(crate::i18n::tr(heading)),
        )
        .child(body)
        .children(status.map(|text| {
            div()
                .text_size(px(12.5))
                .text_color(theme::fg_3())
                .child(text)
        }))
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(10.))
                .child(
                    button("playlist-cancel", "Cancel", false, root, cx).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.close_playlist_dialog(cx)),
                    ),
                )
                .child(
                    button("playlist-confirm", confirm, true, root, cx).on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| this.submit_playlist_dialog(window, cx),
                    )),
                ),
        );
    Some(
        div()
            .id("playlist-dialog")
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
                cx.listener(|this, _: &MouseDownEvent, _, cx| this.close_playlist_dialog(cx)),
            )
            .child(panel)
            .into_any_element(),
    )
}
