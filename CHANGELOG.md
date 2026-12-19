# Changelog

Every release needs a `## <version>` section here, matching `version` in `Cargo.toml`. The app
shows it in a "What's new" window the first time that version starts, and the release workflow
publishes it as the release notes on GitHub. The release workflow fails if the section is missing.

Use `###` for a group heading and `-` for each change. Keep each change to a line or two.

## 2.4.4

### New
- Upload now opens inside the app instead of your browser, already signed in.

### Improved
- Lower CPU use: the audio engine now rests once a track has finished, and no longer works overtime while a track is buffering.
- The Discord status uses less CPU and memory while you listen.
- Scrolling long lists uses less CPU: artwork thumbnails are now made faster.
- The Likes filter is faster and now searches all of your likes, not only the ones already loaded. Other filters are faster too.

### Removed
- The "In member list" option in the Discord settings. The member list now always shows the track name.
