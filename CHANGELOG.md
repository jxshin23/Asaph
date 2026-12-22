# Changelog

Every release needs a `## <version>` section here, matching `version` in `Cargo.toml`. The app
shows it in a "What's new" window the first time that version starts, and the release workflow
publishes it as the release notes on GitHub. The release workflow fails if the section is missing.

Use `###` for a group heading and `-` for each change. Keep each change to a line or two.

## 2.5.4

### Fixed
- Home: hovering the artist name under a "More of what you like" card now shows that artist, not the SoundCloud account
- Mixes no longer link their description to the SoundCloud account
- The app now sends Windows fewer updates when you click through songs quickly, to help stop Windows Explorer from restarting
- Turned off the extra media controls that the hidden player for protected (DRM) songs could add to Windows
