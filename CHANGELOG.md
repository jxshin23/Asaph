# Changelog

Every release needs a `## <version>` section here, matching `version` in `Cargo.toml`. The app
shows it in a "What's new" window the first time that version starts, and the release workflow
publishes it as the release notes on GitHub. The release workflow fails if the section is missing.

Use `###` for a group heading and `-` for each change. Keep each change to a line or two.

## 2.5.1

### New
- changed the name of the app to Asaph
- Settings > App icon now has 13 new disc icons to choose from, next to the default icon. Add picture still lets you use your own picture
- Added a full Winamp-style mini player: a small borderless player you open with the button left of the minimize button. It controls the same music as the main window, has the play, pause, stop, previous and next buttons, a seek bar, a volume slider, a clock, shuffle and repeat, and scrolls long song titles
- The mini player can be dragged anywhere and pinned on top of other windows (Settings > Mini player > Always on top). It remembers where you left it
- Make it bigger or smaller, from 1x to 4x, with the size button in the mini player
- Added an equalizer and a playlist to the mini player with the EQ and PL buttons. They open under the player in the same window, can be rolled up to their title bars, and the playlist can be resized
- The mini player uses classic Winamp skins (.wsz files) and comes with a built-in skin. Settings > Mini player > Skin has a Look for button that opens a website where you can download more
- The mini player keeps every skin you add: a new skin never replaces the old one. All your skins are in a list in the skin settings, and you tap one to switch to it at any time
- Add in the skin settings lets you pick several skin files at once, and each saved skin has a bin button to delete it. The built-in skin is always in the list too
- Added a color picker: click the color square next to the hex box in Settings > Colors & background and pick any color from a square of shades and a hue bar. It works for the accent color and the background color, and typing a hex code still works
- Added App color for background pictures: with a custom picture you can now also change the color of the top bar, the player and the panels, with swatches, the picker or a hex code. Reset goes back to the default
- Added a Refresh button to the left of Upload in the top bar

### Changed
- The older built-in app icons are gone. If you had one of them selected, the app switches back to the default icon and keeps all your other settings

### Improved
- The app starts a little faster: app icon pictures are now prepared only when they are shown
- Windows shortcuts (Start menu, desktop, pinned taskbar) no longer rebuild their icon file every time the app starts

### Fixed
- Refresh now reloads the page you are on: on a profile it also reloads the open tab (Tracks, Likes, Reposts and so on), and on a track it keeps your comment sort order
- Refresh also re-checks which songs you have liked, so a like made elsewhere shows up
-Likes: the first page of your likes now asks for 60 songs instead of 200, so the list shows up sooner. The next pages are still 200 and load as you scroll or as playback nears the end of the queue. The one side effect is that shuffling right after opening likes starts from the first 60 songs, and more are added as they load.
-Covers: the app now remembers the downloaded cover files (up to about 12 MB). A cover it dropped while you scrolled is rebuilt from memory instead of downloaded again, so Scrolling back is much quicker.
-Memory: I lowered the number of decoded covers kept from 320 to 240 to balance that cache. Total memory should be about the same or a bit lower on high-resolution screens.
-Startup: the settings file was read and parsed three times when the app starts. It's now read once.
