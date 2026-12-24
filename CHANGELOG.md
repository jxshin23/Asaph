# Changelog

Every release needs a `## <version>` section here, matching `version` in `Cargo.toml`. The app
shows it in a "What's new" window the first time that version starts, and the release workflow
publishes it as the release notes on GitHub. The release workflow fails if the section is missing.

Use `###` for a group heading and `-` for each change. Keep each change to a line or two.

## 2.5.6

### Added
- Problem log: keeps a record of what happens when you play a track, to help find why some won't play
- Settings > Help: turn the problem log on or off (it starts on), or show the file to send it in
- The log notes stream, download, audio and DRM problems, crashes, and tracks still not playing after 12 seconds
- The new settings are also in Russian, Portuguese (BR) and Spanish (LA)

### Privacy
- The log stays on your computer and takes about 2 MB at most
- It never records your sign-in token, but it does list the IDs of the tracks you play
