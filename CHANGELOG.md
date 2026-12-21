# Changelog

Every release needs a `## <version>` section here, matching `version` in `Cargo.toml`. The app
shows it in a "What's new" window the first time that version starts, and the release workflow
publishes it as the release notes on GitHub. The release workflow fails if the section is missing.

Use `###` for a group heading and `-` for each change. Keep each change to a line or two.

## 2.5.2

### Fixed
- Close to tray: opening Asaph again while it is hidden in the tray (from the taskbar, the Start menu or a shortcut) now shows the window that is already running instead of starting a second copy. Only one Asaph runs at a time
- Quitting Asaph now makes sure it really closes. If it gets stuck while shutting down, it is ended after a few seconds so no copy stays running in the background
