<div align="center">

<img src="assets/logo.png" width="160" alt="Asaph logo">

# Asaph

**SoundCloud, rebuilt as a fast native desktop app.**<br>
No browser engine. Drawn straight on the GPU with Rust and [GPUI](https://www.gpui.rs).

[Download](../../releases) · [Features](#features) · [Mini player](#the-mini-player) · [Build it yourself](#build-it-yourself)

<br>

<img src="assets/screenshots/home.png" alt="Asaph home page" width="880">

</div>

<br>

## Why Asaph

The SoundCloud website is a full browser tab. Asaph is a single small app that opens instantly, scrolls smoothly and sits quietly in your tray. It talks to SoundCloud directly and keeps a local snapshot of your library, so it starts fast even when your connection doesn't.

## Features

**Listen**
- Streaming with a queue ("Add to Next up"), shuffle, repeat, stations, and a volume slider that goes past 100% with a bass boost
- **Speed and pitch** set apart from each other, with presets, so you can slow a song down without changing its key (or the other way round)
- An eight-band **equalizer** with a live response curve and presets, plus a few silly ones (radio, telephone, 8-bit)
- **Lyrics** in a full-window view with the artwork's colors drifting behind. Lines follow the song and fill word by word where timings exist, and clicking a line jumps there. Sources: LRCLIB, Kugou and NetEase
- Media keys, the Windows media overlay and taskbar thumbnail buttons (previous, play/pause, next) work like in any other player
- Protected tracks play through the official SoundCloud player when DRM support is on

**Browse**
- Home, feed, likes, library, playlists, profiles, search and notifications
- Track pages with timed comments on the waveform, replies, related tracks, the playlists a song is in, and the top fans
- Paste a SoundCloud link into the search bar and it opens right there
- Right-click a song to add it to a playlist or to Next up, start a station, copy its link or download it

**Create and manage**
- **Upload** your own tracks to SoundCloud from inside the app
- **Edit** your tracks and playlists, replace their pictures, and edit your profile and banner
- **Messages**: read and send direct messages without leaving the app
- **Download a track** as an MP3 with its title, artist, genre, year, link and cover art already tagged, even when SoundCloud only has an AAC version of it
- **Download a song's cover** as a PNG in the best quality available

**Make it yours**
- Light and dark themes, an **accent color** and a **custom background** (a solid color, or a picture with its own opacity and blur), all with a color picker
- Fourteen app icons or your own picture, used for the window, the taskbar, the tray and the shortcuts
- Interface zoom, macOS-style or Windows-style window buttons on either side, a vertical volume slider, and switches for the Feed, Likes and Library tabs
- English, Russian, Português (Brasil) and Español (Latinoamérica)
- Close to tray, start minimized, and **streamer mode** that hides the window from screen sharing
- **Discord Rich Presence** with editable lines, elapsed time or a progress bar, an option to show lyrics in the member list, and a live preview

**Stay up to date**
- Signed automatic updates, with a "What's new" window the first time a new version starts

<div align="center">
<img src="assets/screenshots/settings.png" alt="Asaph settings panel" width="880">
</div>

## The mini player

Asaph has a small Winamp-style player of its own. Open it with the button left of the minimize button in the title bar.

- It controls the same music as the main window: play, pause, stop, previous, next, a seek bar, a volume slider, a clock, shuffle and repeat. Long song titles scroll.
- Drag it anywhere. It can stay on top of other windows (Settings → Mini player → Always on top) and it remembers where you left it.
- Make it bigger or smaller, from 1x to 4x the original Winamp size.
- The **EQ** and **PL** buttons open an equalizer and a playlist under the player, in the same window. Both can be rolled up to their title bars, and the playlist can be resized.
- It runs on classic **Winamp skins** (`.wsz` files). A skin is included, and the **Look for** button in Settings opens a website where you can download many more.
- **Every skin you add is kept.** Settings → Mini player → Skin shows them all in a grid. Tap one to switch to it, use the bin on it to delete it, and use **Add** to bring in several skin files at once. The built-in skin is always the first one in the list.

## Install

1. Download the latest installer from the [Releases](../../releases) page.
2. Run it. Asaph updates itself from then on.

Windows only for now.

> **Coming from Auralis?** Asaph is the new name of the same app. The installer replaces the Auralis files and shortcut, and your settings and sign-in stay as they were.

## Quick tour

| | |
| --- | --- |
| **Settings** | Open the panel from the title bar. `Esc` closes it. |
| **Lyrics** | The speech-bubble button in the player. Scroll to look around, following resumes after a few seconds. |
| **Equalizer** | The sliders button in the player. Drag a band, or double-click it to reset. |
| **Speed and pitch** | The button beside the equalizer. |
| **Mini player** | The button left of the minimize button. Skins are in Settings → Mini player. |
| **Play / pause** | `Space` |
| **Zoom** | `Ctrl` + `+` / `-`, and `Ctrl` + `0` to reset |
| **Discord** | Discord must be running. Set the lines in Settings → Discord. Discord accepts about one update every 4 seconds, so quick lyric lines are skipped. |

## Build it yourself

You need [Rust](https://rustup.rs) (stable) and the MSVC build tools.

```sh
git clone https://github.com/jxshin23/Asaph.git
cd Asaph
cargo run --release
```

`gpui/` holds the GPUI crates from [Zed](https://github.com/zed-industries/zed) with a few rendering changes, under their Apache-2.0 license.

<details>
<summary><b>Installers and releases</b></summary>

<br>

- **Windows installer:** install [NSIS](https://nsis.sourceforge.io), set `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, then run `release/release.ps1`.
- **Publishing an update:** add a `## <version>` section to `CHANGELOG.md`, raise the version in `Cargo.toml` to match, push the tag `v<version>` and publish the draft the release workflow creates. The same changelog text appears in the app's "What's new" window and becomes the GitHub release notes. The workflow fails if the section is missing. Keep using the original signing key so existing installs can verify the update.

</details>

## Privacy

- **Your session** is stored with per-user Windows DPAPI in `%LOCALAPPDATA%\dev.scawe.desktop\session.dat`. Older Credential Manager sessions migrate automatically after a verified local write.
- **The local snapshot** of your profile, feed and library (metadata and listening history, no token and no audio) is protected with DPAPI. Signing out removes both.
- **Mini player skins** you add are copied to `%LOCALAPPDATA%\dev.scawe.desktop\mini-skins`. Deleting a skin in Settings removes its file.
- **Lyrics** are looked up only while the lyrics view is open, or for every track if lyrics in the Discord status are on. The lookup sends the track's title, artist and length to LRCLIB, Kugou and NetEase. Kugou's search falls back to plain HTTP when its encrypted search finds nothing.

## Built with

[GPUI](https://www.gpui.rs) · [rodio](https://github.com/RustAudio/rodio) · [Symphonia](https://github.com/pdeljanov/Symphonia) · [discord-rich-presence](https://github.com/vionya/discord-rich-presence) · [LRCLIB](https://lrclib.net)

## Contributing

Issues and pull requests are welcome. Keep changes small and focused, and make sure `cargo clippy` and `cargo test` pass.

## License

[MIT](LICENSE). The crates in `gpui/` are under [Apache-2.0](gpui/LICENSE-APACHE).

<sub>Asaph is an unofficial client and is not affiliated with, endorsed by, or connected to SoundCloud.</sub>
