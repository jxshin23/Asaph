# Changelog

Every release needs a `## <version>` section here, matching `version` in `Cargo.toml`. The app
shows it in a "What's new" window the first time that version starts, and the release workflow
publishes it as the release notes on GitHub. The release workflow fails if the section is missing.

Use `###` for a group heading and `-` for each change. Keep each change to a line or two.

## 2.4.8

### New
- Added your own app icon: in Settings > App icon, press Add picture, choose a PNG, JPG or WebP image, and it becomes the icon of the window, the taskbar, the tray and the top-left corner of the app
- The icon in the top-left corner now follows the app icon you picked
- The three dots at the top right are now a settings gear
- Choose your own accent color: in Settings > Colors & background, pick one of the colors or type any hex code, and the orange of the likes, reposts, progress bar and everything else that was orange follows it. Reset puts the original orange back
- Choose your own background: keep the default, pick a solid color (text and panels adjust automatically, so light colors get dark text), or use your own picture. A picture can be PNG, JPG or WebP, any size or shape, and it is stretched to fill the window
- A picture background has Opacity and Blur controls; they only appear when Picture is selected, and a solid color has just the color

### Fixed
- Fixed old liked songs showing up near the top of the Likes list while scrolling
- Fixed the top bar buttons overlapping when the window is made smaller
- Fixed the Messages popup being gray instead of dark like the equalizer and pitch windows
- Fixed the repost button staying gray on tracks you already reposted: it is now orange, and older reposts are detected too
- The right-click song menu and the other popups now use the same dark color as the equalizer and messages


 
