//! Registers the app with the system media controls, so the media keys work and the overlay shows
//! the current track. Browsers and Electron do this on their own; a native player has to.

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Seek(u64),
}

/// What the overlay should show. `None` fields mean the track is hidden (streamer mode).
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Clone, PartialEq)]
pub struct Info {
    pub key: String,
    pub title: String,
    pub artist: String,
    pub artwork: Option<String>,
    pub duration_ms: u64,
}

#[cfg(target_os = "windows")]
mod imp {
    use std::sync::mpsc::{Receiver, channel};
    use std::time::{Duration, Instant};

    use souvlaki::{
        MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
        PlatformConfig,
    };

    use super::{Command, Info};

    /// A song has to stay current this long before Windows is told about it. Clicking through
    /// songs then sends one update, not several per click, each with a cover to download.
    const SETTLE: Duration = Duration::from_millis(700);

    pub struct Media {
        controls: MediaControls,
        events: Receiver<MediaControlEvent>,
        info: Option<Info>,
        /// The song waiting out `SETTLE`, and since when.
        waiting: Option<(String, Instant)>,
        /// The cover Windows already has, so it is not sent to download it again.
        cover: Option<String>,
        playing: Option<bool>,
        /// Where the overlay's timeline was last told we are, to notice seeks.
        expected_ms: u64,
    }

    impl Media {
        pub fn new(hwnd: isize) -> Option<Self> {
            let mut controls = MediaControls::new(PlatformConfig {
                dbus_name: "soundcloud",
                display_name: "Asaph",
                hwnd: Some(hwnd as *mut std::ffi::c_void),
            })
            .ok()?;
            let (sender, events) = channel();
            controls
                .attach(move |event| {
                    let _ = sender.send(event);
                })
                .ok()?;
            Some(Self {
                controls,
                events,
                info: None,
                waiting: None,
                cover: None,
                playing: None,
                expected_ms: 0,
            })
        }

        pub fn poll(&self) -> Vec<Command> {
            let mut commands = Vec::new();
            while let Ok(event) = self.events.try_recv() {
                commands.push(match event {
                    MediaControlEvent::Play => Command::Play,
                    MediaControlEvent::Pause => Command::Pause,
                    MediaControlEvent::Toggle => Command::Toggle,
                    MediaControlEvent::Next => Command::Next,
                    MediaControlEvent::Previous => Command::Previous,
                    MediaControlEvent::SetPosition(MediaPosition(at)) => {
                        Command::Seek(at.as_millis() as u64)
                    }
                    _ => continue,
                });
            }
            commands
        }

        /// Tells the system what is playing. Cheap to call often: it only talks to Windows when
        /// the track (once it settles), the play state or the position (after a seek) changed.
        pub fn sync(&mut self, info: Option<Info>, playing: bool, position_ms: u64) {
            let track_changed = self.info != info;
            if !track_changed {
                // Back on the song Windows already shows: forget any that was waiting.
                self.waiting = None;
            } else if let Some(next) = &info {
                match &self.waiting {
                    Some((key, since)) if *key == next.key => {
                        if since.elapsed() < SETTLE {
                            return;
                        }
                    }
                    _ => {
                        self.waiting = Some((next.key.clone(), Instant::now()));
                        return;
                    }
                }
            }
            if track_changed {
                match &info {
                    Some(info) => {
                        let cover = info
                            .artwork
                            .as_deref()
                            .filter(|url| self.cover.as_deref() != Some(*url));
                        let sent = self.controls.set_metadata(MediaMetadata {
                            title: Some(&info.title),
                            artist: Some(&info.artist),
                            album: None,
                            cover_url: cover,
                            duration: Some(Duration::from_millis(info.duration_ms)),
                        });
                        if sent.is_ok()
                            && let Some(url) = cover
                        {
                            self.cover = Some(url.to_owned());
                        }
                    }
                    None => {
                        self.waiting = None;
                        let _ = self.controls.set_playback(MediaPlayback::Stopped);
                    }
                }
                self.info = info;
                self.playing = None;
            }
            if self.info.is_none() {
                return;
            }
            // While playing, the expected position advances on its own; a jump means a seek.
            let jumped = self.playing == Some(true) && position_ms.abs_diff(self.expected_ms) > 2500;
            if track_changed || self.playing != Some(playing) || jumped {
                let progress = Some(MediaPosition(Duration::from_millis(position_ms)));
                let _ = self.controls.set_playback(if playing {
                    MediaPlayback::Playing { progress }
                } else {
                    MediaPlayback::Paused { progress }
                });
                self.playing = Some(playing);
                self.expected_ms = position_ms;
            } else if playing {
                self.expected_ms = position_ms;
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub use imp::Media;

#[cfg(not(target_os = "windows"))]
pub struct Media;

#[cfg(not(target_os = "windows"))]
impl Media {
    pub fn new(_window: isize) -> Option<Self> {
        None
    }

    pub fn poll(&self) -> Vec<Command> {
        Vec::new()
    }

    pub fn sync(&mut self, _info: Option<Info>, _playing: bool, _position_ms: u64) {}
}
