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
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::{Duration, Instant};

    use souvlaki::{
        MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
        PlatformConfig,
    };

    use super::{Command, Info};

    /// The shortest gap between two songs sent to Windows. A single skip goes out at once; only
    /// skipping faster than this is held back, so a burst of clicks does not flood the overlay.
    const GAP: Duration = Duration::from_millis(300);
    /// Cover files kept: the current song, its neighbours and a few just passed.
    const COVERS: usize = 8;

    /// A finished cover download: the address, and the file unless it failed.
    type Cover = (String, Option<PathBuf>);

    /// Cover files for the overlay. Given a web address, Windows downloads the picture itself
    /// after the overlay is already up, which is slow. A local file shows at once.
    struct Covers {
        dir: Option<PathBuf>,
        /// Finished downloads, least recently used first.
        ready: Vec<Cover>,
        loading: Vec<String>,
        sender: Sender<Cover>,
        finished: Receiver<Cover>,
    }

    impl Covers {
        fn new() -> Self {
            let dir = crate::storage::path("overlay-covers").ok();
            if let Some(dir) = &dir {
                // Left over from the last run.
                let _ = std::fs::remove_dir_all(dir);
            }
            let (sender, finished) = channel();
            Self {
                dir,
                ready: Vec::new(),
                loading: Vec::new(),
                sender,
                finished,
            }
        }

        /// Starts downloading a cover, unless it is here or on its way.
        fn fetch(&mut self, url: &str) {
            if self.loading.iter().any(|known| known == url)
                || self.ready.iter().any(|(known, _)| known == url)
            {
                return;
            }
            let Some(dir) = self.dir.clone() else {
                return;
            };
            let url = url.to_owned();
            self.loading.push(url.clone());
            let sender = self.sender.clone();
            std::thread::spawn(move || {
                let file = save(&url, &dir);
                let _ = sender.send((url, file));
            });
        }

        /// Takes in the downloads that finished, deleting the oldest files past `COVERS`.
        fn collect(&mut self) {
            while let Ok(cover) = self.finished.try_recv() {
                self.loading.retain(|url| *url != cover.0);
                self.ready.push(cover);
                if self.ready.len() > COVERS
                    && let (_, Some(path)) = self.ready.remove(0)
                {
                    let _ = std::fs::remove_file(path);
                }
            }
        }

        /// What to hand Windows for this cover: the file once it is here, the address if it
        /// could not be downloaded, and nothing while it is still on its way.
        fn source(&mut self, url: &str) -> Option<String> {
            if self.dir.is_none() {
                return Some(url.to_owned());
            }
            let Some(found) = self.ready.iter().position(|(known, _)| known == url) else {
                self.fetch(url);
                return None;
            };
            // Now the most recently used, so the file Windows holds is not the next one deleted.
            let cover = self.ready.remove(found);
            let source = match &cover.1 {
                Some(path) => format!("file://{}", path.display()),
                None => cover.0.clone(),
            };
            self.ready.push(cover);
            Some(source)
        }
    }

    fn save(url: &str, dir: &Path) -> Option<PathBuf> {
        let (format, bytes) = crate::api::image(url)?;
        let extension = match format {
            gpui::ImageFormat::Png => "png",
            gpui::ImageFormat::Webp => "webp",
            _ => "jpg",
        };
        let mut hasher = DefaultHasher::new();
        url.hash(&mut hasher);
        let path = dir.join(format!("{:016x}.{extension}", hasher.finish()));
        std::fs::create_dir_all(dir).ok()?;
        std::fs::write(&path, bytes).ok()?;
        Some(path)
    }

    fn metadata<'a>(info: &'a Info, cover_url: Option<&'a str>) -> MediaMetadata<'a> {
        MediaMetadata {
            title: Some(&info.title),
            artist: Some(&info.artist),
            album: None,
            cover_url,
            duration: Some(Duration::from_millis(info.duration_ms)),
        }
    }

    pub struct Media {
        controls: MediaControls,
        events: Receiver<MediaControlEvent>,
        covers: Covers,
        info: Option<Info>,
        /// When Windows was last told of another song.
        changed: Option<Instant>,
        /// The address of the cover Windows already has.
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
                covers: Covers::new(),
                info: None,
                changed: None,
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

        /// Gets a cover ready before its song is up, such as the next one in the queue.
        pub fn prefetch(&mut self, url: &str) {
            self.covers.fetch(url);
        }

        /// Tells the system what is playing. Cheap to call often: it only talks to Windows when
        /// the track, its cover, the play state or the position (after a seek) changed.
        pub fn sync(&mut self, info: Option<Info>, playing: bool, position_ms: u64) {
            self.covers.collect();
            let updated = self.info != info;
            let another = self.info.as_ref().map(|info| &info.key)
                != info.as_ref().map(|info| &info.key);
            let Some(info) = info else {
                if updated {
                    let _ = self.controls.set_playback(MediaPlayback::Stopped);
                    self.info = None;
                    self.playing = None;
                }
                return;
            };
            if another && self.changed.is_some_and(|at| at.elapsed() < GAP) {
                return;
            }
            // A cover can arrive after its title, so this is looked at on every call.
            let cover = info
                .artwork
                .as_deref()
                .filter(|url| self.cover.as_deref() != Some(*url))
                .and_then(|url| self.covers.source(url));
            if updated || cover.is_some() {
                let sent = self.controls.set_metadata(metadata(&info, cover.as_deref()));
                if cover.is_some() {
                    // A file Windows will not open: hand it the address instead.
                    if sent.is_err() {
                        let address = info.artwork.as_deref();
                        let _ = self.controls.set_metadata(metadata(&info, address));
                    }
                    self.cover = info.artwork.clone();
                }
            }
            if another {
                self.changed = Some(Instant::now());
            }
            if updated {
                self.info = Some(info);
                self.playing = None;
            }
            // While playing, the expected position advances on its own; a jump means a seek.
            let jumped = self.playing == Some(true) && position_ms.abs_diff(self.expected_ms) > 2500;
            if self.playing != Some(playing) || jumped {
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

    pub fn prefetch(&mut self, _url: &str) {}

    pub fn sync(&mut self, _info: Option<Info>, _playing: bool, _position_ms: u64) {}
}
