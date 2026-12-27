# Changelog

Every release needs a `## <version>` section here, matching `version` in `Cargo.toml`. The app
shows it in a "What's new" window the first time that version starts, and the release workflow
publishes it as the release notes on GitHub. The release workflow fails if the section is missing.

Use `###` for a group heading and `-` for each change. Keep each change to a line or two.

## 2.6.0

### Changed
- Play reports sent to SoundCloud now match the website more closely
- Plays from your Feed, your Likes and profile tabs (Popular tracks, Tracks, Albums, Playlists, Reposts) now say where you played them from
- Albums and playlists played from a profile now include which one it was and the song's place in it
- Songs you click in a list are now reported as picked by you, instead of as autoplay
- Play reports now include the song's real place in the queue and the right audio quality
