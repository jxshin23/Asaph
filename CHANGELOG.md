# Changelog

Every release needs a `## <version>` section here, matching `version` in `Cargo.toml`. The app
shows it in a "What's new" window the first time that version starts, and the release workflow
publishes it as the release notes on GitHub. The release workflow fails if the section is missing.

Use `###` for a group heading and `-` for each change. Keep each change to a line or two.

## 2.5.3

### New
- Mini player: a spectrum analyzer that moves with the music, in your skin's own colors
- Mini player: shows the song's bitrate (kbps) and sample rate (kHz), and its time at the bottom of the playlist
- Mini player: now draws Winamp's column of letters and the balance slider. The A keeps the player on top

### Fixed
-Fixed some songs not playing properly 
- Skins without their own equalizer or playlist no longer open them black. The missing parts are filled in
- More skins load properly, including ones with cut-off or unusual pictures and their own clock digits
- Mini player: the song title, mono and stereo lights and Next button are now lined up correctly
- Removed a stray green line on the equalizer in some skins
- Feed: when the same track appears more than once, every copy now responds to clicks, and the queue carries on from the one you picked
