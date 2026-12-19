# Changelog

Every release needs a `## <version>` section here, matching `version` in `Cargo.toml`. The app
shows it in a "What's new" window the first time that version starts, and the release workflow
publishes it as the release notes on GitHub. The release workflow fails if the section is missing.

Use `###` for a group heading and `-` for each change. Keep each change to a line or two.

## 2.4.6

### New
- Track pages now show three related tracks with a "See all" button, like SoundCloud. Click it to see every related track, and click "Show less" to go back.
- Track pages now have an "In playlists" section under related tracks, listing the playlists and albums the song has been added to. Click one to open it.
- When you reply to a comment, the box now has a send button and a round X button to cancel, like on SoundCloud.

### Improved
- Replies now start with "@name: " (with a colon), the same way SoundCloud writes them.
- Pressing Enter in a reply box is now handled more reliably.

### Fixed
- The Fans block was empty because SoundCloud only sends it to signed-in visitors. The app now asks for it with your sign-in.

