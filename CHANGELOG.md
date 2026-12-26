# Changelog

Every release needs a `## <version>` section here, matching `version` in `Cargo.toml`. The app
shows it in a "What's new" window the first time that version starts, and the release workflow
publishes it as the release notes on GitHub. The release workflow fails if the section is missing.

Use `###` for a group heading and `-` for each change. Keep each change to a line or two.

## 2.5.7

### Added
- Plays in the app are now reported to SoundCloud, the same way the website does it

### Changed
- The volume slider now goes to 200% right away, and a saved level above 100% is kept after a restart

### Fixed
- Settings: the language buttons no longer run off the panel
