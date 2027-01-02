use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels,
    SharedString, Window, canvas, div, fill, point, prelude::*, px, size, svg,
};

use super::player::button;
use super::{List, Page, Root, artwork, heading, input, skeleton, slider};

const ART: f32 = 144.;
const OG_ART: f32 = 160.;
const SIDE_GAP: f32 = 24.;
const SIDE_SLIDE: std::time::Duration = std::time::Duration::from_millis(360);
const PLAY: f32 = 40.;
const WAVE: f32 = 48.;
const FIELD: f32 = 32.;
const ACTIONS: f32 = 24.;
const BAR: f32 = 2.;
const GAP: f32 = 1.;
const UPPER: f32 = 0.7;
const REFLECTION: f32 = 0.35;
const PREVIEW: f32 = 0.5;
use crate::api::Item;
use crate::theme;

pub fn render(root: &Root, cx: &mut Context<Root>) -> impl IntoElement {
    let tracks = &root.library.feed;
    let signed = root.library.user_id.is_some();
    let open = side_open(root);
    let visible: Vec<usize> = (0..tracks.len())
        .filter(|&index| root.feed_reposts || !tracks[index].reposted)
        .collect();
    let column = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .px(px(8.))
                .pb(px(8.))
                .flex()
                .items_start()
                .justify_between()
                .when(theme::is_og(), |el| el.items_center())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .when(!theme::is_og(), |el| {
                            el.child(heading(crate::i18n::tr("Feed")))
                        })
                        .child(div().text_color(if theme::is_og() { theme::fg() } else { theme::fg_2() }).when(theme::is_og(), |el| {
                            el.text_size(px(28.))
                                .line_height(px(36.))
                                .font_weight(FontWeight::BOLD)
                        }).child(crate::i18n::tr(
                            crate::i18n::tr(
                                "Hear the latest posts from the people you\u{2019}re following:",
                            ),
                        ))),
                )
                .when(theme::is_og(), |el| el.child(reposts_toggle(root, cx))),
        )
        .when(tracks.is_empty(), |el| {
            el.child(
                div()
                    .px(px(8.))
                    .text_color(theme::fg_3())
                    .child(crate::i18n::tr(
                        "Your feed is empty. Follow some artists on SoundCloud.",
                    )),
            )
        })
        .when(!tracks.is_empty(), |el| {
            el.child(super::lazy::list(
                &root.lazy,
                "feed",
                &root.feed_scroll.handle,
                visible
                    .iter()
                    .map(|&index| SharedString::from(tracks[index].id.clone()))
                    .collect(),
                220.,
                8.,
                |index| {
                    let real = visible[index];
                    card(List::Feed, real, &tracks[real], root, cx)
                },
            ))
        })
        .when(root.feed_more.loading, |el| {
            el.child(
                div()
                    .p(px(8.))
                    .text_color(theme::fg_3())
                    .child(crate::i18n::tr("Loading more\u{2026}")),
            )
        })
        .when(root.feed_more.failed.is_some(), |el| {
            el.child(
                div()
                    .id("feed-retry")
                    .p(px(8.))
                    .cursor_pointer()
                    .text_color(theme::accent())
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.load_more_feed(cx)))
                    .child(crate::i18n::tr("Try again")),
            )
        });
    let width = super::side::WIDTH + SIDE_GAP;
    page().track_scroll(&root.feed_scroll.handle).child(
        theme::contain(div())
            .flex()
            .items_start()
            .child(column)
            .when(signed, |el| {
                el.child(div().flex_none().pl(px(8.)).child(super::side::sticky(
                    "feed-side-toggle",
                    &root.feed_scroll.handle,
                    side_toggle(open, root, cx),
                    root,
                    cx,
                )))
            })
            .when(signed && open > 0.01, |el| {
                el.child(
                    div().flex_none().w(px(width * open)).child(
                        div()
                            .w(px(width))
                            .pl(px(SIDE_GAP * (1. - open)))
                            .opacity(open)
                            .child(super::side::sticky(
                                "feed-side",
                                &root.feed_scroll.handle,
                                super::home::sidebar(root, cx).ml(px(SIDE_GAP)),
                                root,
                                cx,
                            )),
                    ),
                )
            }),
    )
}

/// The website's "Reposts" switch: orange when reposted tracks are listed.
fn reposts_toggle(root: &Root, cx: &mut Context<Root>) -> impl IntoElement {
    let key = "feed-reposts";
    let target = if root.feed_reposts { 1. } else { 0. };
    root.fades.glide(
        "feed-reposts-on",
        target,
        std::time::Duration::from_millis(200),
        target,
    );
    let on = root.fades.value_or("feed-reposts-on", target);
    root.fades
        .pressable(div().id(key), key)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.))
        .cursor_pointer()
        .opacity(root.fades.dim(key))
        .on_hover(root.fades.hover(key))
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.feed_reposts = !this.feed_reposts;
            cx.notify();
        }))
        .child(
            div()
                .text_size(px(14.))
                .text_color(theme::fg_2())
                .child(crate::i18n::tr("Reposts")),
        )
        .child(
            div()
                .relative()
                .flex_none()
                .w(px(40.))
                .h(px(22.))
                .rounded_full()
                .bg(theme::mix(theme::card(), theme::orange(), on))
                .child(
                    div()
                        .absolute()
                        .top(px(3.))
                        .left(px(3. + 18. * on))
                        .size(px(16.))
                        .rounded_full()
                        .bg(gpui::rgb(0xffffff)),
                ),
        )
}

/// The line above a feed post on the website: who posted or reposted it, and when.
fn og_actor(id: &str, track: &Item, root: &Root, cx: &mut Context<Root>) -> impl IntoElement {
    let name = track.actor.clone().unwrap_or_default();
    let verb = match (track.reposted, track.track_id.is_some()) {
        (true, true) => "reposted a track",
        (true, false) => "reposted a playlist",
        (false, true) => "posted a track",
        (false, false) => "posted a playlist",
    };
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .child(artwork(
            root.image(track.actor_avatar.as_ref(), 40.),
            40.,
            20.,
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(14.))
                .line_height(px(20.))
                .child(div().flex_none().child(link_text(
                    format!("actor-{id}"),
                    name,
                    track.actor_id.map(Page::User),
                    14.,
                    20.,
                    theme::fg(),
                    true,
                    root,
                    cx,
                )))
                .child(
                    div()
                        .flex_none()
                        .text_color(theme::fg_2())
                        .child(format!("{verb} {}", super::ago(&track.posted))),
                ),
        )
}

pub fn side_open(root: &Root) -> f32 {
    let target = if root.feed_side && root.wide() {
        1.
    } else {
        0.
    };
    root.fades.glide("feed-side", target, SIDE_SLIDE, target);
    root.fades.value_or("feed-side", target)
}

pub fn side_toggle(open: f32, root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<gpui::Div> {
    let hover = root.fades.value("feed-side-toggle");
    let on = theme::mix(theme::fg_3(), theme::fg(), hover.max(open));
    root.fades
        .pressable(div().id("feed-side-toggle"), "feed-side-toggle")
        .opacity(root.fades.dim("feed-side-toggle"))
        .flex_none()
        .size(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .on_hover(root.fades.hover("feed-side-toggle"))
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_feed_side(cx)))
        .child(svg().path("icons/sidebar.svg").size(px(18.)).text_color(on))
}

pub const SIDE_SPACE: f32 = SIDE_GAP;

pub fn placeholder() -> impl IntoElement {
    page()
        .child(
            div()
                .px(px(8.))
                .pb(px(8.))
                .child(heading(crate::i18n::tr("Feed"))),
        )
        .children((0..8).map(|_| {
            div()
                .flex()
                .items_center()
                .gap(px(16.))
                .p(px(8.))
                .child(
                    div()
                        .flex_none()
                        .size(px(48.))
                        .rounded(px(8.))
                        .bg(theme::card()),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(skeleton(220., 12.))
                        .child(skeleton(140., 12.)),
                )
        }))
}

fn page() -> gpui::Stateful<gpui::Div> {
    div()
        .id("feed")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .px(px(theme::EDGE - 8.))
        .pt(px(theme::page_top()))
        .pb(px(theme::page_bottom()))
        .flex()
        .flex_col()
        .gap(px(8.))
}

pub fn card(
    list: List,
    index: usize,
    track: &Item,
    root: &Root,
    cx: &mut Context<Root>,
) -> gpui::AnyElement {
    let current = root
        .now
        .as_ref()
        .and_then(|now| now.queue.get(now.index))
        .is_some_and(|item| item.id == track.id);
    let playing =
        current && (root.status.playing || root.now.as_ref().is_some_and(|now| now.loading));
    // A list can hold the same track more than once (a post, then reposts of it), and GPUI keeps
    // an element's click state under its id. Cards sharing ids share that state, and the upper
    // one throws away presses meant for the lower one, so the position is part of the id.
    let id = format!("{index}-{}", track.id);
    let key = SharedString::from(format!("row-{id}"));

    let art_key = format!("art-{id}");
    let art = root
        .fades
        .pressable(div().id(SharedString::from(art_key.clone())), &art_key)
        .opacity(root.fades.dim(&art_key))
        .flex_none()
        .when_some(root.item_page(track), |el, page| {
            el.cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open(page, cx)))
        })
        .child(artwork(
            root.image(track.artwork.as_ref(), if theme::is_og() { OG_ART } else { ART }),
            if theme::is_og() { OG_ART } else { ART },
            if theme::is_og() { 2. } else { 8. },
        ));

    // On a profile, say when its owner reposted the entry rather than posted it.
    let reposter = root
        .user_view
        .as_ref()
        .filter(|view| {
            matches!(list, List::Profile) && (track.reposted || view.tab == crate::api::Tab::Reposts)
        })
        .and_then(|view| view.profile.as_ref())
        .map(|profile| (profile.id, profile.name.clone()));
    let set = root.set_detail(track);
    let set_index = set.as_ref().and_then(|(_, set)| {
        set.tracks
            .iter()
            .position(|item| item.track_id.is_some() && item.track_id == root.current_track())
    });
    let set_playing = set_index.is_some()
        && (root.status.playing || root.now.as_ref().is_some_and(|now| now.loading));
    let header = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .h(px(PLAY))
        .when(track.track_id.is_some(), |el| {
            el.child(play_button(&id, list, index, current, playing, root, cx))
        })
        .when_some(set.as_ref(), |el, (key, _)| {
            el.child(play_button(
                &id,
                List::Set(*key),
                set_index.unwrap_or(0),
                set_index.is_some(),
                set_playing,
                root,
                cx,
            ))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .min_w_0()
                        .child(link_text(
                            format!("artist-{id}"),
                            track.subtitle.clone(),
                            track.user_id.map(Page::User),
                            13.,
                            18.,
                            theme::fg_2(),
                            false,
                            root,
                            cx,
                        ))
                        .when_some(reposter, |el, (user, name)| {
                            el.child(
                                svg()
                                    .path("icons/repeat.svg")
                                    .flex_none()
                                    .size(px(13.))
                                    .text_color(theme::fg_2()),
                            )
                            .child(link_text(
                                format!("reposter-{id}"),
                                name,
                                Some(Page::User(user)),
                                13.,
                                18.,
                                theme::fg_2(),
                                false,
                                root,
                                cx,
                            ))
                        }),
                )
                .child(link_text(
                    format!("title-{id}"),
                    track.title.clone(),
                    root.item_page(track),
                    15.,
                    20.,
                    theme::fg(),
                    true,
                    root,
                    cx,
                )),
        )
        .when(!track.created.is_empty() || !track.genre.is_empty(), |el| {
            el.child(
                div()
                    .flex_none()
                    .self_start()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(6.))
                    .when(
                        !track.created.is_empty() && !(theme::is_og() && track.actor.is_some()),
                        |el| {
                        el.child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_color(theme::fg_3())
                                .child(super::ago(&track.created)),
                        )
                    })
                    .when(!track.genre.is_empty(), |el| {
                        el.child(
                            div()
                                .px(px(10.))
                                .h(px(22.))
                                .flex()
                                .items_center()
                                .rounded_full()
                                .bg(theme::glass_hover())
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::orange())
                                .child(format!("# {}", track.genre)),
                        )
                    }),
            )
        });

    let mut body = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(header);
    if let Some(track_id) = track.track_id {
        body = body.child(wave(&id, list, index, root, track, cx));
        if !theme::is_og() {
            body = body.child(comment_field(track_id, FIELD, false, None, root, cx));
        }
    }
    if let Some((key, set)) = &set {
        let shown = set_index.unwrap_or(0);
        if let Some(first) = set.tracks.get(shown) {
            body = body.child(wave(&id, List::Set(*key), shown, root, first, cx));
        }
        body = body.child(
            div().flex().flex_col().children(
                set.tracks
                    .iter()
                    .take(super::SET_ROWS)
                    .enumerate()
                    .map(|(row, item)| {
                        super::pages::set_row(
                            &format!("set-{id}"),
                            List::Set(*key),
                            row,
                            item,
                            root,
                            cx,
                        )
                    }),
            ),
        );
        if set.count as usize > super::SET_ROWS {
            let more = SharedString::from(format!("set-more-{id}"));
            let page = Page::Playlist(*key);
            body = body.child(
                div().flex().child(
                    root.fades
                        .pressable(div().id(more.clone()), &more)
                        .cursor_pointer()
                        .opacity(root.fades.dim(&more))
                        .text_size(px(13.))
                        .line_height(px(16.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::mix(
                            theme::fg_2(),
                            theme::fg(),
                            root.fades.value(&more),
                        ))
                        .on_hover(root.fades.hover(more))
                        .on_click(
                            cx.listener(move |this, _: &ClickEvent, _, cx| this.open(page, cx)),
                        )
                        .child(if crate::i18n::ru() {
                            format!("Все треки ({})", set.count)
                        } else {
                            format!(
                                "{} {} {}",
                                crate::i18n::other("Ver", "Ver", "View"),
                                set.count,
                                crate::i18n::other("faixas", "canciones", "tracks")
                            )
                        }),
                ),
            );
        }
    }
    body = body.child(actions(track, root, cx));

    let row = super::menu::context(div().id(key), track, cx)
        .flex()
        .items_start()
        .gap(px(if theme::is_og() { 16. } else { 20. }))
        .p(px(if theme::is_og() { 0. } else { 12. }))
        .when(theme::is_og(), |el| el.py(px(16.)))
        .child(art)
        .child(body);
    if theme::is_og() && track.actor.is_some() {
        return div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .pt(px(8.))
            .child(og_actor(&id, track, root, cx))
            .child(row)
            .into_any_element();
    }
    row.into_any_element()
}

#[allow(clippy::too_many_arguments)]
pub fn link_text(
    id: String,
    text: String,
    target: Option<Page>,
    size: f32,
    line: f32,
    color: gpui::Rgba,
    bold: bool,
    root: &Root,
    cx: &mut Context<Root>,
) -> impl IntoElement {
    let key = SharedString::from(id);
    let hover = root.fades.value(&key);
    let anchor = match target {
        Some(Page::User(_)) => Some(super::peek::anchor()),
        _ => None,
    };
    let bounds = anchor.as_ref().map(|(store, _)| store.clone());
    div()
        .flex()
        .min_w_0()
        .relative()
        .children(anchor.map(|(_, probe)| probe))
        .child(
            root.fades
                .pressable(div().id(key.clone()), &key)
                .opacity(root.fades.dim(&key))
                .min_w_0()
                .truncate()
                .text_size(px(size))
                .line_height(px(line))
                .when(bold, |el| el.font_weight(FontWeight::SEMIBOLD))
                .text_color(theme::mix(color, theme::fg(), hover * 0.6))
                .when_some(target, |el, page| {
                    let fade = root.fades.hover(key);
                    let el = match page {
                        Page::User(user) => el.on_hover(super::peek::hover(
                            user,
                            bounds.clone().unwrap_or_default(),
                            fade,
                            cx,
                        )),
                        _ => el.on_hover(fade),
                    };
                    el.cursor_pointer()
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.open(page, cx)
                        }))
                })
                .child(text),
        )
}

fn play_or_toggle(
    root: &mut Root,
    list: List,
    index: usize,
    current: bool,
    cx: &mut Context<Root>,
) {
    if current {
        root.toggle(cx);
    } else {
        root.play_list(list, index, cx);
    }
}

pub fn play_button(
    id: &str,
    list: List,
    index: usize,
    current: bool,
    playing: bool,
    root: &Root,
    cx: &mut Context<Root>,
) -> gpui::AnyElement {
    let glyph = if current && root.buffering() {
        "icons/spinner.svg"
    } else if playing {
        "icons/pause.svg"
    } else {
        "icons/play.svg"
    };
    if theme::is_og() {
        let key = SharedString::from(format!("play-{id}"));
        let hover = root.fades.value(&key);
        return root
            .fades
            .pressable(div().id(key.clone()), &key)
            .flex_none()
            .size(px(PLAY))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .opacity(root.fades.dim(&key))
            .on_hover(root.fades.hover(key.clone()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                play_or_toggle(this, list, index, current, cx)
            }))
            .child(
                svg()
                    .path(glyph)
                    .size(px(24.))
                    .text_color(theme::mix(theme::fg(), theme::icon_hover(), hover)),
            )
            .into_any_element();
    }
    button(format!("play-{id}"), glyph, PLAY, 24., None, &root.fades)
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            play_or_toggle(this, list, index, current, cx)
        }))
        .into_any_element()
}

pub fn wave(
    id: &str,
    list: List,
    index: usize,
    root: &Root,
    track: &Item,
    cx: &mut Context<Root>,
) -> impl IntoElement {
    let current = track.track_id.is_some() && root.current_track() == track.track_id;
    let progress = if current && root.status.duration_ms > 0 {
        root.status.position_ms as f32 / root.status.duration_ms as f32
    } else {
        0.
    };
    let samples = root.wave(track.waveform.as_ref());
    let store = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let measured = store.clone();
    let moved = store.clone();
    let key = SharedString::from(format!("wave-{id}"));
    let scrub = root
        .wave_scrub
        .as_ref()
        .filter(|scrub| scrub.id == id)
        .map(|scrub| scrub.ratio);
    let progress = scrub.unwrap_or(progress);
    let hover = root
        .wave_hover
        .as_ref()
        .filter(|(hovered, _)| hovered == id)
        .map(|(_, ratio)| *ratio)
        .or(scrub);
    let entity = cx.weak_entity();
    let hover_id = id.to_owned();
    let leave_id = id.to_owned();
    let press_id = id.to_owned();
    let driver = canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            if scrub.is_some() {
                slider::follow(
                    window,
                    entity.clone(),
                    |this, position, cx| this.wave_scrub_to(position.x, cx),
                    |this, cx| this.finish_wave_scrub(cx),
                );
            }
        },
    )
    .absolute()
    .inset_0();
    // Like SoundCloud: the track length sits on the middle line at the right end, and the
    // elapsed time at the left while the track plays or is being scrubbed. The track page
    // already prints "position / length" beside its waveform, so it gets no chips.
    let chips = id != "detail" && track.duration_ms > 0;
    let elapsed = (current || scrub.is_some()).then(|| {
        (progress * track.duration_ms as f32) as u64
    });
    let chip = |text: String| {
        div()
            .absolute()
            .top(px((WAVE * UPPER).round() - 8.))
            .h(px(16.))
            .px(px(4.))
            .flex()
            .items_center()
            .rounded(px(2.))
            .bg(theme::fade(theme::card(), 0.9))
            .text_size(px(11.))
            .line_height(px(16.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::fg())
            .child(text)
    };
    div()
        .id(key)
        .relative()
        .h(px(WAVE))
        .cursor_pointer()
        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
            if !*hovered
                && this
                    .wave_hover
                    .as_ref()
                    .is_some_and(|(current, _)| *current == leave_id)
            {
                this.wave_hover = None;
                cx.notify();
            }
        }))
        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            if let Some(ratio) = ratio_in(moved.get(), event.position.x) {
                this.wave_hover = Some((hover_id.clone(), ratio));
                cx.notify();
            }
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                let bounds = store.get();
                if let Some(ratio) = ratio_in(bounds, event.position.x) {
                    this.start_wave_scrub(
                        super::WaveScrub {
                            id: press_id.clone(),
                            list,
                            index,
                            current,
                            bounds,
                            ratio,
                        },
                        cx,
                    );
                }
            }),
        )
        .child(
            canvas(
                move |bounds, _, _| measured.set(bounds),
                move |bounds, _, window, _| {
                    paint_wave(samples.as_deref(), progress, hover, bounds, window)
                },
            )
            .absolute()
            .inset_0(),
        )
        .when(chips, |el| {
            el.child(chip(super::duration(track.duration_ms)).right(px(0.)))
                .when_some(elapsed, |el, at| {
                    el.child(chip(super::duration(at)).left(px(0.)))
                })
        })
        .child(driver)
}

pub fn ratio_in(bounds: Bounds<Pixels>, x: Pixels) -> Option<f32> {
    let width = f32::from(bounds.size.width);
    (width > 0.).then(|| (f32::from(x - bounds.origin.x) / width).clamp(0., 1.))
}

fn paint_wave(
    samples: Option<&Vec<f32>>,
    progress: f32,
    hover: Option<f32>,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    let count = ((width + GAP) / (BAR + GAP)).floor() as usize;
    if count == 0 {
        return;
    }
    let upper = (height * UPPER).round();
    let lower = height - upper - 1.;
    let og = theme::is_og();
    let orange = theme::orange();
    let played = if og { orange } else { theme::fg() };
    let preview = if og {
        theme::fade(orange, 0.6)
    } else {
        theme::fade(theme::fg(), PREVIEW)
    };
    let rest = if og {
        theme::pick(gpui::rgb(0xcccccc), gpui::rgb(0x999999))
    } else {
        theme::dim_3()
    };
    let left = bounds.origin.x;
    let base = bounds.origin.y + px(upper);
    for bar in 0..count {
        let level = match samples {
            Some(samples) if !samples.is_empty() => {
                let from = bar * samples.len() / count;
                let to = ((bar + 1) * samples.len() / count)
                    .max(from + 1)
                    .min(samples.len());
                samples[from..to].iter().copied().fold(0., f32::max)
            }
            _ => 0.06,
        };
        let x = bar as f32 * (BAR + GAP);
        let at = (x + BAR / 2.) / width;
        let color = match hover {
            Some(hover) if at < hover && at >= progress => preview,
            Some(hover) if at >= hover && at < progress => preview,
            _ if at < progress => played,
            _ => rest,
        };
        let top = (level * upper).max(1.);
        window.paint_quad(fill(
            Bounds::new(point(left + px(x), base - px(top)), size(px(BAR), px(top))),
            color,
        ));
        let reflection = (level * lower).max(1.);
        window.paint_quad(fill(
            Bounds::new(
                point(left + px(x), base + px(1.)),
                size(px(BAR), px(reflection)),
            ),
            theme::fade(color, REFLECTION),
        ));
    }
}

pub fn comment_field(
    track: u64,
    height: f32,
    avatar: bool,
    reply: Option<u64>,
    root: &Root,
    cx: &mut Context<Root>,
) -> impl IntoElement {
    let comment = &root.comment;
    let active = comment.track == Some(track) && comment.reply == reply;
    let key = SharedString::from(match reply {
        Some(reply) => format!("comment-{track}-reply-{reply}"),
        None => format!("comment-{track}"),
    });
    let hover = root.fades.value(&key);
    div()
        .id(key.clone())
        .h(px(height))
        .px(px(((height - 16.) / 2.).round()))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded_full()
        .cursor_text()
        .text_size(px(13.))
        .line_height(px(16.))
        .bg(theme::mix(theme::glass(), theme::glass_hover(), hover))
        .on_hover({
            let fade = root.fades.hover(key);
            let hovered = root.field_hovered.clone();
            move |inside: &bool, window: &mut Window, cx: &mut gpui::App| {
                hovered.set(*inside);
                fade(inside, window, cx)
            }
        })
        .when(active && comment.sending, |el| el.opacity(0.5))
        .map(|el| {
            if avatar {
                el.pl(px(6.)).child(
                    div()
                        .flex_none()
                        .size(px(height - 12.))
                        .rounded_full()
                        .overflow_hidden()
                        .bg(theme::card())
                        .child(super::artwork(
                            root.image(root.library.avatar.as_ref(), height - 12.),
                            height - 12.,
                            (height - 12.) / 2.,
                        )),
                )
            } else {
                el.child(
                    svg()
                        .path("icons/comment.svg")
                        .flex_none()
                        .size(px(16.))
                        .text_color(theme::fg_3()),
                )
            }
        })
        .when(active, |el| {
            el.on_action(
                cx.listener(|this, _: &input::Submit, window, cx| this.submit_comment(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &input::Cancel, window, cx| this.cancel_comment(window, cx)),
            )
            .child(div().flex().flex_1().min_w_0().child(comment.input.clone()))
            .when(reply.is_some(), |el| {
                let send = SharedString::from(format!("comment-send-{track}"));
                let ready = !comment.sending && !comment.input.read(cx).text().trim().is_empty();
                el.child(
                    root.fades
                        .pressable(div().id(send.clone()), &send)
                        .flex_none()
                        .size(px(height - 8.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .opacity(root.fades.dim(&send))
                        .on_hover(root.fades.hover(send.clone()))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.submit_comment(window, cx)
                        }))
                        .child(
                            svg()
                                .path("icons/send.svg")
                                .size(px(18.))
                                .text_color(if ready {
                                    theme::mix(theme::fg_2(), theme::fg(), root.fades.value(&send))
                                } else {
                                    theme::dim_3()
                                }),
                        ),
                )
            })
        })
        .when(!active, |el| {
            el.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.focus_comment(track, window, cx)
            }))
            .child(
                div()
                    .flex_1()
                    .text_color(theme::fg_3())
                    .child(crate::i18n::tr("Write a comment")),
            )
        })
}

pub fn actions(track: &Item, root: &Root, cx: &mut Context<Root>) -> impl IntoElement {
    let liked = root.item_liked(track);
    let copy_key = Root::link_key(track);
    let copy = track.permalink.clone().map(|link| {
        super::player::link_button(
            format!("copy-{}", track.id),
            ACTIONS,
            16.,
            root.copied_stamp(copy_key),
            &root.fades,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            this.copy_link(copy_key, link.clone(), cx)
        }))
    });
    let likeable = Root::item_likeable(track);
    let stat = |path: &'static str, value: Option<u64>, color| {
        value.map(|value| {
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(svg().path(path).size(px(12.)).text_color(color))
                .child(compact(value))
        })
    };
    let likes = track.likes;
    div()
        .h(px(ACTIONS))
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(theme::fg_3())
        .font_features(gpui::FontFeatures(std::sync::Arc::new(vec![(
            "tnum".into(),
            1,
        )])))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(if theme::is_og() { 6. } else { 12. }))
                .when(likeable, |el| {
                    let target = track.clone();
                    let key = SharedString::from(format!("like-{}", track.id));
                    let hover = root.fades.value(&key);
                    let color = if liked {
                        theme::fg()
                    } else {
                        theme::mix(theme::fg_3(), theme::fg(), hover)
                    };
                    el.child(
                        root.fades
                            .pressable(div().id(key.clone()), &key)
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .cursor_pointer()
                            .when(theme::is_og(), |el| {
                                el.h(px(26.))
                                    .px(px(8.))
                                    .rounded(px(4.))
                                    .bg(theme::card())
                                    .font_weight(FontWeight::SEMIBOLD)
                            })
                            .opacity(root.fades.dim(&key))
                            .text_color(color)
                            .on_hover(root.fades.hover(key))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.toggle_item_like(&target, window, cx)
                            }))
                            .child(
                                svg()
                                    .path(if liked {
                                        "icons/heart_fill.svg"
                                    } else {
                                        "icons/heart.svg"
                                    })
                                    .size(px(12.))
                                    .text_color(if liked {
                                        theme::orange()
                                    } else {
                                        color
                                    }),
                            )
                            .children(likes.map(compact)),
                    )
                })
                .when(likeable, |el| {
                    let target = track.clone();
                    let reposted = root.item_reposted(track);
                    let key = SharedString::from(format!("repost-{}", track.id));
                    let hover = root.fades.value(&key);
                    let color = if reposted {
                        theme::fg()
                    } else {
                        theme::mix(theme::fg_3(), theme::fg(), hover)
                    };
                    el.child(
                        root.fades
                            .pressable(div().id(key.clone()), &key)
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .cursor_pointer()
                            .when(theme::is_og(), |el| {
                                el.h(px(26.))
                                    .px(px(8.))
                                    .rounded(px(4.))
                                    .bg(theme::card())
                                    .font_weight(FontWeight::SEMIBOLD)
                            })
                            .opacity(root.fades.dim(&key))
                            .text_color(color)
                            .on_hover(root.fades.hover(key))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.toggle_repost(target.clone(), window, cx)
                            }))
                            .child(
                                svg()
                                    .path("icons/repeat.svg")
                                    .size(px(12.))
                                    .text_color(if reposted {
                                        theme::orange()
                                    } else {
                                        color
                                    }),
                            )
                            .children(track.reposts.map(compact)),
                    )
                })
                .children(copy)
                .child(super::menu::more_button(
                    format!("more-{}", track.id),
                    ACTIONS,
                    16.,
                    track,
                    root,
                    cx,
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(16.))
                .children(stat("icons/play.svg", track.plays, theme::orange()))
                .children(stat(
                    "icons/comment.svg",
                    track.comments,
                    theme::orange(),
                )),
        )
}

pub fn compact(value: u64) -> String {
    let scaled = |divisor: f64, suffix: &str| {
        let number = value as f64 / divisor;
        if number < 10. {
            let text = format!("{number:.1}");
            format!("{}{suffix}", text.trim_end_matches(".0"))
        } else {
            format!("{}{suffix}", number.floor())
        }
    };
    match value {
        0..1_000 => value.to_string(),
        1_000..1_000_000 => scaled(1e3, "K"),
        _ => scaled(1e6, "M"),
    }
}
