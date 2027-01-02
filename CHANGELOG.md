# Changelog

Every release needs a `## <version>` section here, matching `version` in `Cargo.toml`. The app
shows it in a "What's new" window the first time that version starts, and the release workflow
publishes it as the release notes on GitHub. The release workflow fails if the section is missing.

Use `###` for a group heading and `-` for each change. Keep each change to a line or two.

## 2.6.2

### Added
- Station, Share, Message and a three-dots menu (block or report) on other people's profiles
- `@mentions` in profile bios now open that account in the app
- Reposted tracks on profiles, including the Reposts tab, show who reposted them

### Changed
- Gray text is now white across the app, so it is easier to read over backgrounds
- Share on other people's profiles moved up next to the other profile buttons

### Fixed
- Going back from a song page now keeps your place in your likes
- A first message to someone shows their name and picture instead of a load error
- The info icon next to Fans on a song page is now centered in its circle
- An idle app now releases the audio device after 30 seconds, so your PC can go to sleep
- Streamer mode now hides the mini player from screen sharing and recordings too
- Changing the background picture or its blur no longer keeps the old pictures in memory
- Closing the protected-track player or a sign-in window while it is starting now works
- The web player no longer leaks a little memory each time it opens
- The mini player's equalizer and playlist no longer cause extra redraws
- Songs played from a playlist are now reported to SoundCloud instead of failing
- Playlists and albums you play are now saved to Recently Played on SoundCloud
- If SoundCloud refuses a playlist play report, it is sent again without the playlist
