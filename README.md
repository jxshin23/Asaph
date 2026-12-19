<div align="center">

<img src="assets/appicons/1.png" width="128" alt="Auralis logo">

# Auralis

**SoundCloud, rebuilt as a fast native desktop app.**<br>
No browser engine. Drawn straight on the GPU with Rust and [GPUI](https://www.gpui.rs).

[Download](../../releases) · [Features](#features) · [Build it yourself](#build-it-yourself)

<br>

<img src="assets/screenshots/home.png" alt="Auralis home page" width="880">

</div>

<br>

## Why Auralis

The SoundCloud website is a full browser tab. Auralis is a single small app that opens instantly, scrolls smoothly and sits quietly in your tray. It talks to SoundCloud directly and keeps a local snapshot of your library, so it starts fast even when your connection doesn't.

## Features

**Listen**
- Streaming with queue, shuffle, repeat, tempo control, volume boost up to 250% and a bass boost
- An eight-band **equalizer** with a live response curve and presets, plus a few silly ones (radio, telephone, 8-bit)
- **Lyrics** in a full-window view. Lines follow the song and fill word by word where timings exist, and clicking a line jumps there. Sources: LRCLIB, Kugou and NetEase
- Protected tracks play through the official SoundCloud player when DRM support is on

**Browse**
- Home, feed, likes, playlists, profiles, search and notifications
- Track pages with timed comments on the waveform, replies, related tracks, the playlists a song is in, and the top fans
- Paste a SoundCloud link into the search bar and it opens right there

**Make it yours**
- Light and dark themes, eight app icons, interface zoom, macOS or Windows window buttons
- English and Russian
- Close to tray, start minimized, **streamer mode** that hides the window from screen sharing
- **Discord Rich Presence** with editable lines and a live preview

**Stay up to date**
- Signed automatic updates, with a "What's new" window the first time a new version starts

<div align="center">
<img src="assets/screenshots/settings.png" alt="Auralis settings panel" width="880">
</div>

## Install

Grab the latest build from the [Releases](../../releases) page.

| Platform | How |
| --- | --- |
| Windows | Run the installer. |
| macOS | Open the `.dmg` and drag Auralis into Applications. The app isn't notarized, so the first launch is blocked: open **System Settings → Privacy & Security** and choose **Open Anyway**. If that option doesn't show up, run `xattr -dr com.apple.quarantine /Applications/Auralis.app` once. |

## Quick tour

| | |
| --- | --- |
| **Settings** | Open the panel from the title bar. `Esc` closes it. |
| **Lyrics** | The speech-bubble button in the player. Scroll to look around, following resumes after a few seconds. |
| **Equalizer** | The sliders button in the player. Drag a band, or double-click it to reset. |
| **Play / pause** | `Space` |
| **Zoom** | `Ctrl` + `+` / `-`, and `Ctrl` + `0` to reset |
| **Discord** | Discord must be running. Set the lines in Settings → Discord. Discord accepts about one update every 4 seconds, so quick lyric lines are skipped. |

## Build it yourself

You need [Rust](https://rustup.rs) (stable). On Windows, install the MSVC build tools. On macOS, the Xcode Command Line Tools are enough (`xcode-select --install`).

```sh
git clone https://github.com/jxshin23/Auralis.git
cd Auralis
cargo run --release
```

`gpui/` holds the GPUI crates from [Zed](https://github.com/zed-industries/zed) with a few rendering changes, under their Apache-2.0 license.

<details>
<summary><b>Installers and releases</b></summary>

<br>

- **Windows installer:** install [NSIS](https://nsis.sourceforge.io), set `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, then run `release/release.ps1`.
- **macOS app and disk image:** run `release/macos.sh`, or `release/macos.sh --universal` for one app that runs on Apple silicon and Intel. Output lands in `release/out`. It is signed ad hoc, so set `MACOS_SIGNING_IDENTITY` to a Developer ID identity to sign it for sharing.
- **Publishing an update:** rename the `## Unreleased` section in `CHANGELOG.md` to `## <version>`, raise the version in `Cargo.toml`, push the tag `v<version>` and publish the draft the release workflow creates. The same changelog text appears in the app's "What's new" window and becomes the GitHub release notes. The workflow fails if the section is missing. Keep using the original signing key so existing installs can verify the update.

</details>

## Privacy

- **Your session** is stored with per-user Windows DPAPI in `%LOCALAPPDATA%\dev.scawe.desktop\session.dat`. Older Credential Manager sessions migrate automatically after a verified local write.
- **The local snapshot** of your profile, feed and library (metadata and listening history, no token and no audio) is DPAPI-protected on Windows and a private file in `~/Library/Caches/dev.scawe.desktop` on macOS. Signing out removes both.
- **Lyrics** are looked up only while the lyrics view is open, or for every track if lyrics in the Discord status are on. The lookup sends the track's title, artist and length to LRCLIB, Kugou and NetEase. Kugou's search falls back to plain HTTP when its encrypted search finds nothing.

## Built with

[GPUI](https://www.gpui.rs) · [rodio](https://github.com/RustAudio/rodio) · [Symphonia](https://github.com/pdeljanov/Symphonia) · [discord-rich-presence](https://github.com/vionya/discord-rich-presence) · [LRCLIB](https://lrclib.net)

## Contributing

Issues and pull requests are welcome. Keep changes small and focused, and make sure `cargo clippy` and `cargo test` pass.

## License

[MIT](LICENSE). The crates in `gpui/` are under [Apache-2.0](gpui/LICENSE-APACHE).

<sub>Auralis is an unofficial client and is not affiliated with, endorsed by, or connected to SoundCloud.</sub>
