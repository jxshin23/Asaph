# Changelog

Every release needs a `## <version>` section here, matching `version` in `Cargo.toml`. The app
shows it in a "What's new" window the first time that version starts, and the release workflow
publishes it as the release notes on GitHub. The release workflow fails if the section is missing.

Use `###` for a group heading and `-` for each change. Keep each change to a line or two.

## 2.5.9

### Fixed
- Feed stopping after the first 40 posts
- Songs sometimes playing slow and low-pitched, even with speed and pitch set to Normal
- Pitch not settling exactly back to Normal after being changed
- The feed keeps loading older posts as you scroll, and playback from the feed carries on into them
