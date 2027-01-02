//! Reports listening to SoundCloud the way its website does, so that a play here counts there:
//! `play` when sound starts, `checkpoint` every 30 seconds, `pause` when it stops.
//! Only audio that is really being heard is reported.

use std::collections::BTreeSet;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

use crate::api::{ApiError, PlayInfo, Session, Tab};
use crate::audio::Status;

const CHECKPOINT: Duration = Duration::from_secs(30);
/// A shorter gap than this (a seek, a slow segment) is not reported as a stop.
const STALL: Duration = Duration::from_secs(1);
/// The website's application number, and the release its reports were modelled on.
const APPLICATION: u64 = 46941;
const APP_VERSION: &str = "1797597402";

/// Where a listen was started from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Origin {
    Feed,
    Likes,
    /// One of the tabs of this person's profile.
    Profile {
        user: u64,
        page: &'static str,
        source: &'static str,
    },
    /// The All tab of this person's profile, and whether they reposted the song.
    ProfileMain {
        user: u64,
        repost: bool,
    },
    /// The search results under no filter.
    Search,
    /// The search results filtered to tracks.
    SearchTracks,
    /// The song's own page.
    Track,
    History,
    /// A playlist started from the library's Playlists page.
    Playlists,
    /// An album started from the library's Albums page.
    Albums,
    /// The page of the playlist with this id.
    PlaylistPage(u64),
    /// The page of a mix or station SoundCloud made, which has no playlist number.
    Mix,
    /// Picked by autoplay after the queue ran out.
    Recommended,
    /// The related songs of the track with this id.
    Related(u64),
    /// A row of the home page, under SoundCloud's name for it.
    Home(&'static str),
}

impl Origin {
    /// A tab of `user`'s profile.
    pub fn profile(user: u64, tab: Tab) -> Self {
        let (page, source) = match tab {
            Tab::Popular => ("users:popular-tracks", "user-popular_tracks"),
            Tab::Tracks => ("users:tracks", "user-tracks"),
            Tab::Albums => ("users:albums", "user-albums"),
            Tab::Playlists => ("users:playlists", "user-playlists"),
            Tab::Reposts => ("users:reposts", "user-reposts"),
            Tab::Likes => ("users:likes", "user-likes"),
            Tab::All => {
                return Origin::ProfileMain {
                    user,
                    repost: false,
                };
            }
        };
        Origin::Profile { user, page, source }
    }

    /// A play from the home row with this id.
    pub fn home(row: &str) -> Self {
        match row {
            // The app's own rows, of liked and of recently played songs.
            "likes" => Origin::Likes,
            "recent" => Origin::Home("recently-played"),
            _ => {
                let known = [
                    "personalized-tracks",
                    "your-moods",
                    "your-playback",
                    "liked-by",
                ];
                // Any other row goes by the name in the id SoundCloud gave it.
                let name = known
                    .into_iter()
                    .find(|name| row.contains(name))
                    .unwrap_or_else(|| {
                        let name = row.strip_prefix("soundcloud:selections:").unwrap_or(row);
                        keep(name.split(':').next().unwrap_or(name))
                    });
                Origin::Home(name)
            }
        }
    }

    /// The All tab mixes a person's own songs with their reposts, so that is told per song.
    pub fn with_repost(self, repost: bool) -> Self {
        match self {
            Origin::ProfileMain { user, .. } => Origin::ProfileMain { user, repost },
            other => other,
        }
    }

    fn source(self) -> &'static str {
        match self {
            Origin::Feed => "stream",
            Origin::Likes => "user-track_likes",
            Origin::Profile { source, .. } => source,
            Origin::Search
            | Origin::SearchTracks
            | Origin::Track
            | Origin::PlaylistPage(_)
            | Origin::Mix => "single",
            Origin::History => "history",
            Origin::Playlists => "user-playlists",
            Origin::Albums => "user-liked-albums",
            Origin::Recommended | Origin::Related(_) => "recommender",
            Origin::Home(row) => row,
            Origin::ProfileMain { .. } => "tracks",
        }
    }

    /// The website's `page_name` and `page_urn` for a play of `track`.
    fn page(self, track: u64) -> (&'static str, Option<String>) {
        match self {
            Origin::Feed => ("stream:main", None),
            Origin::Profile { user, page, .. } => (page, Some(format!("soundcloud:users:{user}"))),
            Origin::Likes => ("collection:likes", None),
            Origin::ProfileMain { user, .. } => {
                ("users:main", Some(format!("soundcloud:users:{user}")))
            }
            Origin::Search => ("search:everything", None),
            Origin::History => ("collection:history", None),
            Origin::Playlists => ("collection:playlists", None),
            Origin::Albums => ("collection:albums", None),
            Origin::Home(_) => ("discovery:main", None),
            Origin::Related(id) => ("tracks:related", Some(format!("soundcloud:tracks:{id}"))),
            Origin::SearchTracks => ("search:tracks", None),
            Origin::PlaylistPage(id) => {
                ("playlists:main", Some(format!("soundcloud:playlists:{id}")))
            }
            Origin::Mix => ("playlists:main", None),
            Origin::Track | Origin::Recommended => {
                ("tracks:main", Some(format!("soundcloud:tracks:{track}")))
            }
        }
    }

    /// Whose repost it was, when played from a profile.
    fn reposted_by(self) -> Option<String> {
        match self {
            Origin::Profile {
                user,
                source: "user-reposts",
                ..
            }
            | Origin::ProfileMain { user, repost: true } => {
                Some(format!("soundcloud:users:{user}"))
            }
            _ => None,
        }
    }
}

/// Row names arrive while the app runs; there are only a handful, so each is kept once for good.
fn keep(name: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut names = NAMES.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(&known) = names.get(name) {
        return known;
    }
    let kept: &'static str = Box::leak(Box::<str>::from(name));
    names.insert(kept);
    kept
}

/// The track the player is on. `request` changes every time a track is started.
#[derive(Clone)]
pub struct Playing {
    pub request: u64,
    pub track: u64,
    pub user: u64,
    pub permalink: Option<String>,
    /// Where in the queue the track sits.
    pub position: usize,
    pub origin: Origin,
    /// The playlist or album being played, and the track's place in it.
    pub playlist: Option<(String, usize)>,
    /// Clicked by the person, rather than reached because the queue moved on.
    pub picked: bool,
}

impl Playing {
    fn trigger(&self) -> &'static str {
        if self.picked { "manual" } else { "auto" }
    }
}

struct Listen {
    playing: Playing,
    session: Arc<Session>,
    position_ms: u64,
    duration_ms: u64,
    moved_at: Instant,
    reported_at: Instant,
    /// Between a `play` and its `pause`.
    active: bool,
    finished: bool,
    /// Going round again under Repeat One.
    looped: bool,
}

impl Listen {
    fn trigger(&self) -> &'static str {
        if self.looped {
            "repeat"
        } else {
            self.playing.trigger()
        }
    }
}

struct Report {
    session: Arc<Session>,
    playing: Playing,
    action: &'static str,
    reason: Option<&'static str>,
    trigger: &'static str,
    position_ms: u64,
    duration_ms: u64,
    ts: u64,
}

pub struct Plays {
    listen: Option<Listen>,
    reports: Sender<Report>,
}

impl Plays {
    pub fn new() -> Self {
        let (reports, receiver) = mpsc::channel::<Report>();
        let _ = std::thread::Builder::new()
            .name("plays".into())
            .spawn(move || {
                let visit = random_uuid();
                let queue = random_uuid();
                let mut known: Option<(u64, PlayInfo, String)> = None;
                for report in receiver {
                    deliver(&report, &visit, &queue, &mut known);
                }
            });
        Self {
            listen: None,
            reports,
        }
    }

    /// Call on every look at the player.
    pub fn observe(
        &mut self,
        session: &Arc<Session>,
        playing: Playing,
        status: Status,
        repeating: bool,
    ) {
        let now = Instant::now();
        if self.listen.as_ref().is_none_or(|listen| {
            listen.playing.request != playing.request || listen.playing.track != playing.track
        }) {
            self.stop("context_change");
            self.listen = Some(Listen {
                playing,
                session: session.clone(),
                position_ms: status.position_ms,
                duration_ms: status.duration_ms,
                moved_at: now,
                reported_at: now,
                active: false,
                finished: false,
                looped: false,
            });
            return;
        }
        let Some(listen) = self.listen.as_mut() else {
            return;
        };
        let advanced = status.position_ms > listen.position_ms;
        if status.position_ms != listen.position_ms {
            listen.position_ms = status.position_ms;
            listen.moved_at = now;
        }
        if status.duration_ms > 0 {
            listen.duration_ms = status.duration_ms;
        }
        let audible =
            status.loaded && status.playing && !status.buffering && !status.ended && !status.failed;
        listen.finished |= status.ended;
        if !listen.active {
            if audible && advanced {
                if listen.finished {
                    listen.looped = repeating;
                }
                let trigger = listen.trigger();
                listen.active = true;
                listen.finished = false;
                listen.reported_at = now;
                send(&self.reports, listen, "play", None, trigger);
            }
            return;
        }
        let stopped = if status.failed {
            Some("playback_error")
        } else if status.ended {
            listen.position_ms = listen.duration_ms;
            Some("track_finished")
        } else if !status.playing {
            Some("pause")
        } else if now.duration_since(listen.moved_at) >= STALL {
            Some("buffer_underrun")
        } else {
            None
        };
        if let Some(reason) = stopped {
            listen.active = false;
            // The website reports the end of a loop as "repeat", with no pause reason.
            let looping = status.ended && !status.failed && repeating;
            listen.looped |= looping;
            let reason = (!looping).then_some(reason);
            send(&self.reports, listen, "pause", reason, listen.trigger());
        } else if audible && now.duration_since(listen.reported_at) >= CHECKPOINT {
            listen.reported_at = now;
            send(&self.reports, listen, "checkpoint", None, listen.trigger());
        }
    }

    /// The current track is being left.
    pub fn stop(&mut self, reason: &'static str) {
        if let Some(listen) = self.listen.take()
            && listen.active
        {
            let trigger = listen.trigger();
            send(&self.reports, &listen, "pause", Some(reason), trigger);
        }
    }

    /// Forgets the current track without reporting, for a change of account.
    pub fn reset(&mut self) {
        self.listen = None;
    }
}

fn send(
    reports: &Sender<Report>,
    listen: &Listen,
    action: &'static str,
    reason: Option<&'static str>,
    trigger: &'static str,
) {
    let _ = reports.send(Report {
        session: listen.session.clone(),
        playing: listen.playing.clone(),
        action,
        reason,
        trigger,
        position_ms: listen.position_ms,
        duration_ms: listen.duration_ms,
        ts: since_epoch().as_millis() as u64,
    });
}

fn deliver(report: &Report, visit: &str, queue: &str, known: &mut Option<(u64, PlayInfo, String)>) {
    let playing = &report.playing;
    let track = playing.track;
    // One lookup per listen; a new `play` asks again, for a fresh authorization.
    if report.action == "play" || known.as_ref().is_none_or(|k| k.0 != playing.request) {
        match report.session.play_info(track) {
            Ok(info) => *known = Some((playing.request, info, random_uuid())),
            Err(error) => {
                log!(
                    "track {track}: {} not reported, lookup failed: {error:?}",
                    report.action
                );
                return;
            }
        }
    }
    let Some((_, info, source)) = known else {
        return;
    };
    let urn = format!("soundcloud:tracks:{track}");
    let (page_name, page_urn) = playing.origin.page(track);
    let mut payload = serde_json::json!({
        "page_name": page_name,
        "track_length": report.duration_ms,
        "player_type": "MaestroHLSMSE",
        "quality": quality(info.preset.as_deref()),
        "audio_quality_mode": "standard",
        "app_state": "foreground",
        "action": report.action,
        "trigger": report.trigger,
        "query_position": playing.position,
        "queue_id": queue,
        "queue_source_id": source,
        "track": urn,
        "playhead_position": report.position_ms,
        "anonymous_id": anonymous_id(playing.user),
        "client_id": APPLICATION,
        "ts": report.ts,
        "url": playing.permalink.as_deref().unwrap_or("https://soundcloud.com/"),
        "session_id": visit,
        "app_version": APP_VERSION,
        "user": format!("soundcloud:users:{}", playing.user),
        "referrer": "https://soundcloud.com/",
    });
    let optional = [
        ("preset", info.preset.clone()),
        ("page_urn", page_urn),
        ("source", Some(playing.origin.source().to_owned())),
        ("reposted_by", playing.origin.reposted_by()),
        ("policy", info.policy.clone()),
        ("monetization_model", info.monetization_model.clone()),
        (
            "track_owner",
            info.owner.map(|id| format!("soundcloud:users:{id}")),
        ),
        (
            "track_authorization",
            info.authorization
                .clone()
                .filter(|_| report.action == "play"),
        ),
        ("pause_reason", report.reason.map(str::to_owned)),
    ];
    for (key, value) in optional {
        if let Some(value) = value {
            payload[key] = value.into();
        }
    }
    if let Some((urn, at)) = &playing.playlist {
        add_playlist(&mut payload, urn, *at);
    }
    let mut retried = false;
    loop {
        match report
            .session
            .send_play_event(&payload, &iso_time(since_epoch()))
        {
            Ok(()) => {
                log!(
                    "track {track}: reported {} at {} ms, from {} (page {page_name})",
                    report.action,
                    report.position_ms,
                    playing.origin.source()
                );
                return;
            }
            Err(error) => {
                log!(
                    "track {track}: reporting {} failed: {error:?}",
                    report.action
                );
                // A refused playlist play is sent again in the shape the likes use,
                // so that the listen still counts.
                if matches!(error, ApiError::Status(400)) && drop_playlist(&mut payload) {
                    log!("track {track}: trying again without the playlist fields");
                    continue;
                }
                let transient = matches!(error, ApiError::Network | ApiError::Status(500..));
                if retried || !transient {
                    return;
                }
                retried = true;
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    }
}

/// Names the playlist in a report. The website sends the place as a number, and text is refused.
fn add_playlist(payload: &mut serde_json::Value, urn: &str, at: usize) {
    payload["in_playlist"] = urn.into();
    payload["playlist_position"] = at.into();
}

/// Takes the playlist out of a report. False if it had none.
fn drop_playlist(payload: &mut serde_json::Value) -> bool {
    let Some(fields) = payload.as_object_mut() else {
        return false;
    };
    let had = fields.remove("in_playlist").is_some();
    fields.remove("playlist_position");
    had
}

/// The website calls its 96 kbps stream low quality, and the better ones standard.
fn quality(preset: Option<&str>) -> &'static str {
    if preset == Some("aac_96k") {
        "lq"
    } else {
        "sq"
    }
}

fn since_epoch() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

/// `2026-12-26T01:38:33.749Z`
fn iso_time(time: Duration) -> String {
    let seconds = time.as_secs();
    let days = seconds / 86_400 + 719_468;
    let era = days / 146_097;
    let day_of_era = days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // Months counted from March, which puts the leap day at the end of the year.
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60,
        time.subsec_millis()
    )
}

/// The same for an account on every run: four groups of six digits, as the website makes them.
fn anonymous_id(user: u64) -> String {
    let digest = Sha256::digest(format!("asaph-anonymous:{user}"));
    digest
        .chunks_exact(4)
        .take(4)
        .map(|c| {
            format!(
                "{:06}",
                u32::from_be_bytes([c[0], c[1], c[2], c[3]]) % 1_000_000
            )
        })
        .collect::<Vec<_>>()
        .join("-")
}

fn random_uuid() -> String {
    use std::hash::{BuildHasher, RandomState};
    let a = RandomState::new().hash_one(since_epoch().as_nanos());
    let b = RandomState::new().hash_one(a);
    format!(
        "{:08X}-{:04X}-4{:03X}-{:04X}-{:012X}",
        a >> 32,
        (a >> 16) & 0xffff,
        a & 0xfff,
        0x8000 | ((b >> 48) & 0x3fff),
        b & 0xffff_ffff_ffff
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_named_as_the_website_names_them() {
        assert_eq!(Origin::Feed.source(), "stream");
        assert_eq!(Origin::Feed.page(1), ("stream:main", None));
        assert_eq!(Origin::Likes.page(1), ("collection:likes", None));
        let popular = Origin::profile(2, Tab::Popular);
        assert_eq!(popular.source(), "user-popular_tracks");
        assert_eq!(
            popular.page(1),
            ("users:popular-tracks", Some("soundcloud:users:2".into()))
        );
        assert_eq!(popular.reposted_by(), None);
        assert_eq!(
            Origin::profile(2, Tab::Reposts).reposted_by(),
            Some("soundcloud:users:2".into())
        );
        let all = Origin::profile(2, Tab::All);
        assert_eq!(all.source(), "tracks");
        assert_eq!(all.reposted_by(), None);
        assert_eq!(
            all.with_repost(true).reposted_by(),
            Some("soundcloud:users:2".into())
        );
        assert_eq!(Origin::Feed.with_repost(true), Origin::Feed);
        assert_eq!(
            all.page(1),
            ("users:main", Some("soundcloud:users:2".into()))
        );
        assert_eq!(Origin::Search.source(), "single");
        assert_eq!(Origin::Search.page(1), ("search:everything", None));
        assert_eq!(Origin::Track.source(), "single");
        assert_eq!(
            Origin::Track.page(1),
            ("tracks:main", Some("soundcloud:tracks:1".into()))
        );
        assert_eq!(Origin::History.source(), "history");
        assert_eq!(Origin::History.page(1), ("collection:history", None));
        assert_eq!(Origin::Playlists.source(), "user-playlists");
        assert_eq!(Origin::Playlists.page(1), ("collection:playlists", None));
        assert_eq!(Origin::Albums.source(), "user-liked-albums");
        assert_eq!(Origin::Albums.page(1), ("collection:albums", None));
        assert_eq!(Origin::SearchTracks.page(1), ("search:tracks", None));
        assert_eq!(Origin::PlaylistPage(3).source(), "single");
        assert_eq!(
            Origin::PlaylistPage(3).page(1),
            ("playlists:main", Some("soundcloud:playlists:3".into()))
        );
        assert_eq!(Origin::Recommended.source(), "recommender");
        assert_eq!(Origin::Related(4).source(), "recommender");
        assert_eq!(
            Origin::Related(4).page(1),
            ("tracks:related", Some("soundcloud:tracks:4".into()))
        );
        let likes = Origin::profile(2, Tab::Likes);
        assert_eq!(likes.source(), "user-likes");
        assert_eq!(
            likes.page(1),
            ("users:likes", Some("soundcloud:users:2".into()))
        );
        let moods = Origin::home("soundcloud:selections:your-moods");
        assert_eq!(moods, Origin::Home("your-moods"));
        assert_eq!(Origin::Home("liked-by").page(1), ("discovery:main", None));
        assert_eq!(Origin::home("likes"), Origin::Likes);
        assert_eq!(Origin::home("recent"), Origin::Home("recently-played"));
        assert_eq!(
            Origin::home("soundcloud:selections:made-for:5").source(),
            "made-for"
        );
        assert_eq!(Origin::Mix.source(), "single");
        assert_eq!(Origin::Mix.page(1), ("playlists:main", None));
    }

    #[test]
    fn a_playlist_is_named_with_a_number_and_dropped_only_once() {
        let mut payload = serde_json::json!({ "track": "soundcloud:tracks:1" });
        add_playlist(&mut payload, "soundcloud:playlists:2", 3);
        assert_eq!(payload["in_playlist"], "soundcloud:playlists:2");
        assert_eq!(payload["playlist_position"], serde_json::json!(3));
        assert!(drop_playlist(&mut payload));
        assert_eq!(payload, serde_json::json!({ "track": "soundcloud:tracks:1" }));
        assert!(!drop_playlist(&mut payload));
    }

    #[test]
    fn quality_follows_the_stream() {
        assert_eq!(quality(Some("aac_96k")), "lq");
        assert_eq!(quality(Some("aac_160k")), "sq");
        assert_eq!(quality(None), "sq");
    }

    #[test]
    fn times_are_written_as_the_website_writes_them() {
        assert_eq!(iso_time(Duration::ZERO), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            iso_time(Duration::from_millis(1_798_249_113_749)),
            "2026-12-26T01:38:33.749Z"
        );
    }
}
