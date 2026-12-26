#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
mod logger;
mod api;
mod assets;
mod audio;
mod changelog;
mod discord;
mod download;
mod eq;
mod http;
mod i18n;
mod lottie;
mod lyrics;
mod media;
mod native;
mod plays;
mod scope;
mod settings;
mod skin;
mod storage;
mod taskbar;
mod tempo;
mod theme;
mod thumb;
mod token;
mod transcode;
mod tray;
mod ui;
mod update;
mod web;
mod widget;

use gpui::{
    App, Bounds, TitlebarOptions, WindowBackgroundAppearance, WindowBounds, WindowOptions,
    prelude::*, px, size,
};

fn main() {
    // A second launch only asks the running copy to show its window, then ends.
    if !native::claim_instance() {
        return;
    }
    logger::init();
    native::application()
        .with_assets(assets::Assets)
        .run(|cx: &mut App| {
            cx.on_app_quit(|_| {
                native::exit_watchdog();
                async {}
            })
            .detach();

            cx.on_window_closed(|cx, _| {
                // The mini player alone does not keep the app running.
                if cx
                    .windows()
                    .iter()
                    .all(|window| {
                        window.downcast::<ui::mini::MiniPlayer>().is_some()
                            || window.downcast::<ui::mini::Panel>().is_some()
                    })
                {
                    cx.quit();
                }
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Asaph".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                window_min_size: Some(size(px(900.), px(560.))),
                window_background: WindowBackgroundAppearance::Opaque,
                app_id: Some("soundcloud".into()),
                app_owns_titlebar_drag: true,
                ..Default::default()
            };
            ui::bind_keys(cx);
            native::init(cx);
            cx.open_window(options, |window, cx| {
                // The top bar draws the window buttons.
                #[cfg(target_os = "macos")]
                window.set_native_titlebar_visibility(false);
                cx.new(|cx| ui::Root::new(window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
