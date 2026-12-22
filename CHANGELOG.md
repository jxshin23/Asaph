# Changelog

Every release needs a `## <version>` section here, matching `version` in `Cargo.toml`. The app
shows it in a "What's new" window the first time that version starts, and the release workflow
publishes it as the release notes on GitHub. The release workflow fails if the section is missing.

Use `###` for a group heading and `-` for each change. Keep each change to a line or two.

## 2.5.5

### Fixed
- Media overlay: skipping a song now updates it right away. Skipping several quickly still waits until you stop
- Media overlay: the next song no longer shows as paused while it loads
