# Changelog

Every release needs a `## <version>` section here, matching `version` in `Cargo.toml`. The app
shows it in a "What's new" window the first time that version starts, and the release workflow
publishes it as the release notes on GitHub. The release workflow fails if the section is missing.

Use `###` for a group heading and `-` for each change. Keep each change to a line or two.

## 2.4.9

### New
- Added two languages in Settings > General > Language: Português (Brasil) and Español (Latinoamérica)
- Added Download cover to the right-click song menu: choose where to save and the cover is saved as a PNG picture, in the best quality available

### Fixed
- Fixed the minimize, maximize and close icons at the top right missing on Windows 10 (the buttons showed up blank)