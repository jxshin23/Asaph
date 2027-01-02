use std::collections::VecDeque;
use std::io::{self, Read};
use std::num::NonZero;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::widget::Widget;

use rodio::{ChannelCount, DeviceSinkBuilder, MixerDeviceSink, Player, SampleRate, Source};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions, ReadOnlySource};
use symphonia::core::meta::MetadataOptions;

use crate::api::{self, Hls};

const BUFFER_SECONDS: usize = 6;
const CHUNK: usize = 4096;
const FETCH_ATTEMPTS: usize = 3;
const TICK: Duration = Duration::from_millis(10);
const PLAY_TICK: Duration = Duration::from_millis(50);
const PAUSE_TICK: Duration = Duration::from_millis(250);
const WEB_IDLE: Duration = Duration::from_secs(60);
const RELEASE_AFTER: Duration = Duration::from_secs(30);
pub const MAX_GAIN: f32 = 6.25;
const KNEE: f32 = 0.9;
const CEILING: f32 = 0.95;
const RELEASE_SECONDS: f32 = 0.06;
const DRIVE: f32 = 0.7;
const BASS_DRIVE: f32 = 1.2;
const BASS_HZ: f32 = 80.;
const BASS_DB: f32 = 18.;
const BASS_RAMP: f32 = 1. / 4096.;
const MAX_CHANNELS: usize = 8;

static BOOST: AtomicU32 = AtomicU32::new(0x3f80_0000);
static BASS: AtomicBool = AtomicBool::new(false);

pub fn set_bass(on: bool) {
    BASS.store(on, Ordering::Relaxed);
}

struct Shelf {
    b: [f32; 3],
    a: [f32; 2],
    state: [[f32; 4]; MAX_CHANNELS],
    mix: f32,
    target: f32,
    channel: usize,
    channels: usize,
}

impl Shelf {
    fn new(rate: u32, channels: usize) -> Self {
        let gain = 10f32.powf(BASS_DB / 40.);
        let w0 = std::f32::consts::TAU * BASS_HZ / rate.max(1) as f32;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / 2. * std::f32::consts::SQRT_2;
        let root = 2. * gain.sqrt() * alpha;
        let a0 = (gain + 1.) + (gain - 1.) * cos + root;
        Self {
            b: [
                gain * ((gain + 1.) - (gain - 1.) * cos + root) / a0,
                2. * gain * ((gain - 1.) - (gain + 1.) * cos) / a0,
                gain * ((gain + 1.) - (gain - 1.) * cos - root) / a0,
            ],
            a: [
                -2. * ((gain - 1.) + (gain + 1.) * cos) / a0,
                ((gain + 1.) + (gain - 1.) * cos - root) / a0,
            ],
            state: [[0.; 4]; MAX_CHANNELS],
            mix: 0.,
            target: 0.,
            channel: 0,
            channels: channels.clamp(1, MAX_CHANNELS),
        }
    }

    fn idle(&self) -> bool {
        self.mix == 0. && self.target == 0.
    }

    fn step(&mut self) -> usize {
        let channel = self.channel;
        self.channel = (channel + 1) % self.channels;
        channel
    }

    fn process(&mut self, channel: usize, sample: f32) -> f32 {
        let s = &mut self.state[channel];
        let wet = self.b[0] * sample + self.b[1] * s[0] + self.b[2] * s[1]
            - self.a[0] * s[2]
            - self.a[1] * s[3];
        *s = [sample, s[0], wet, s[2]];
        if self.mix != self.target {
            self.mix = if self.mix < self.target {
                (self.mix + BASS_RAMP).min(self.target)
            } else {
                (self.mix - BASS_RAMP).max(self.target)
            };
        }
        sample + (wet - sample) * self.mix
    }
}

struct Leveler {
    reduction: f32,
    release: f32,
}

impl Leveler {
    fn new(rate: u32, channels: usize) -> Self {
        let samples = RELEASE_SECONDS * rate.max(1) as f32 * channels.max(1) as f32;
        Self {
            reduction: 1.,
            release: 1. - (-1. / samples).exp(),
        }
    }

    fn idle(&self) -> bool {
        self.reduction >= 0.9999
    }

    fn process(&mut self, sample: f32, ceiling: f32) -> f32 {
        let size = sample.abs();
        let wanted = if size > ceiling { ceiling / size } else { 1. };
        if wanted < self.reduction {
            self.reduction = wanted;
        } else {
            self.reduction += (wanted - self.reduction) * self.release;
        }
        drive(sample * self.reduction, ceiling)
    }
}

fn drive(sample: f32, ceiling: f32) -> f32 {
    if ceiling <= 1. {
        return limit(sample);
    }
    sample.tanh() / ceiling.tanh()
}

fn ceiling(gain: f32, bass: bool) -> f32 {
    CEILING + DRIVE * (gain - 1.).max(0.) + if bass { BASS_DRIVE } else { 0. }
}

pub(crate) fn limit(sample: f32) -> f32 {
    let size = sample.abs();
    if size <= KNEE {
        return sample;
    }
    let room = 1. - KNEE;
    sample.signum() * (KNEE + room * ((size - KNEE) / room).tanh())
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Status {
    pub loaded: bool,
    pub playing: bool,
    pub buffering: bool,
    pub ended: bool,
    pub failed: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
}

enum Command {
    Load(Arc<Hls>, u64, Vec<Vec<u8>>),
    Pause,
    Resume,
    Seek(u64),
    Stop,
    Volume(f32),
}

pub struct Audio {
    commands: Sender<Command>,
    status: Arc<Mutex<Status>>,
    web: std::cell::RefCell<Web>,
    volume: std::cell::Cell<f32>,
}

impl Audio {
    pub fn new() -> Self {
        let (commands, receiver) = mpsc::channel();
        let status = Arc::new(Mutex::new(Status::default()));
        let shared = status.clone();
        let _ = std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || run(receiver, shared));
        Self {
            commands,
            status,
            web: Default::default(),
            volume: std::cell::Cell::new(1.),
        }
    }

    pub fn load(&self, hls: Arc<Hls>, position_ms: u64, head: Vec<Vec<u8>>) {
        self.web.take();
        let _ = self.commands.send(Command::Load(hls, position_ms, head));
    }

    pub fn load_web(&self, track_id: u64, position_ms: u64) {
        let _ = self.commands.send(Command::Stop);
        let mut web = self.web.borrow_mut();
        web.track = track_id;
        web.parked = None;
        web.paused = None;
        if web
            .widget
            .as_ref()
            .is_some_and(|widget| widget.load(track_id, position_ms))
        {
            return;
        }
        web.widget.take();
        web.widget = Some(Widget::open(track_id, position_ms, self.volume.get()));
    }

    pub fn pause(&self) {
        let mut web = self.web.borrow_mut();
        if web.active() {
            if let Some(widget) = &web.widget {
                widget.pause();
                web.paused = Some(Instant::now());
            }
            return;
        }
        drop(web);
        self.mark_playing(false);
        let _ = self.commands.send(Command::Pause);
    }

    pub fn resume(&self) {
        let mut web = self.web.borrow_mut();
        if let Some(parked) = web.parked.take() {
            let track = web.track;
            drop(web);
            self.load_web(track, parked.position_ms);
            return;
        }
        if let Some(widget) = &web.widget {
            widget.play();
            web.paused = None;
            return;
        }
        drop(web);
        self.mark_playing(true);
        let _ = self.commands.send(Command::Resume);
    }

    fn mark_playing(&self, playing: bool) {
        if let Ok(mut status) = self.status.lock()
            && status.loaded
            && !status.failed
        {
            status.playing = playing;
        }
    }

    pub fn seek(&self, position_ms: u64) {
        let mut web = self.web.borrow_mut();
        if let Some(parked) = web.parked.as_mut() {
            let ended = parked.ended;
            parked.position_ms = position_ms;
            parked.ended = false;
            if ended {
                let track = web.track;
                drop(web);
                self.load_web(track, position_ms);
            }
            return;
        }
        if let Some(widget) = &web.widget {
            widget.seek(position_ms);
            return;
        }
        drop(web);
        let _ = self.commands.send(Command::Seek(position_ms));
    }

    pub fn reset_session(&self) {
        self.web.take();
        let _ = self.commands.send(Command::Stop);
    }
    pub fn stop(&self) {
        let mut web = self.web.borrow_mut();
        web.parked = None;
        match web.widget.as_ref() {
            Some(widget) if widget.ready() => {
                widget.stop();
                web.paused = Some(Instant::now());
            }
            Some(_) => drop(web.widget.take()),
            None => {}
        }
        drop(web);
        let _ = self.commands.send(Command::Stop);
    }

    pub fn tick(&self) {
        let mut web = self.web.borrow_mut();
        let idle = web.paused.is_some_and(|at| at.elapsed() > WEB_IDLE);
        if !idle {
            return;
        }
        web.paused = None;
        if let Some(widget) = web.widget.take() {
            let status = widget.status();
            if status.loaded && !status.failed {
                web.parked = Some(Status {
                    playing: false,
                    buffering: false,
                    ..status
                });
            }
        }
    }

    pub fn set_volume(&self, gain: f32) {
        let gain = if gain.is_finite() {
            gain.clamp(0., MAX_GAIN)
        } else {
            1.
        };
        BOOST.store(gain.max(1.).to_bits(), Ordering::Relaxed);
        let volume = gain.min(1.);
        self.volume.set(volume);
        if let Some(widget) = &self.web.borrow().widget {
            widget.volume(volume);
        }
        let _ = self.commands.send(Command::Volume(volume));
    }

    pub fn web(&self) -> bool {
        self.web.borrow().active()
    }

    pub fn status(&self) -> Status {
        let web = self.web.borrow();
        if let Some(parked) = web.parked {
            return parked;
        }
        if let Some(widget) = &web.widget {
            return widget.status();
        }
        drop(web);
        self.status.lock().map(|status| *status).unwrap_or_default()
    }
}

#[derive(Default)]
struct Web {
    widget: Option<Widget>,
    track: u64,
    paused: Option<Instant>,
    parked: Option<Status>,
}

impl Web {
    fn active(&self) -> bool {
        self.widget.is_some() || self.parked.is_some()
    }
}

struct Queue {
    samples: Mutex<VecDeque<f32>>,
    space: Condvar,
    format: OnceLock<(u32, u16)>,
    done: AtomicBool,
    failed: AtomicBool,
    cancel: AtomicBool,
    played: AtomicU64,
}

impl Queue {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            samples: Mutex::new(VecDeque::new()),
            space: Condvar::new(),
            format: OnceLock::new(),
            done: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            played: AtomicU64::new(0),
        })
    }

    fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        self.space.notify_all();
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    fn push(&self, data: &[f32], capacity: usize) -> bool {
        let Ok(mut samples) = self.samples.lock() else {
            return false;
        };
        while samples.len() >= capacity && !self.cancelled() {
            samples = match self.space.wait_timeout(samples, Duration::from_millis(200)) {
                Ok((guard, _)) => guard,
                Err(_) => return false,
            };
        }
        if self.cancelled() {
            return false;
        }
        samples.extend(data.iter().copied());
        true
    }

    fn empty(&self) -> bool {
        self.samples
            .lock()
            .map(|samples| samples.is_empty())
            .unwrap_or(true)
    }
}

struct QueueSource {
    queue: Arc<Queue>,
    chunk: Vec<f32>,
    cursor: usize,
    channels: ChannelCount,
    rate: SampleRate,
    gain: f32,
    ceiling: f32,
    shelf: Shelf,
    eq: crate::eq::Equalizer,
    leveler: Leveler,
    /// Speed and pitch. It stays out of the way (and the audio stays bit-for-bit as decoded)
    /// until the first time either is changed, and after that for the rest of the track.
    tempo: crate::tempo::Tempo,
    warm: bool,
    finishing: bool,
    raw: Vec<f32>,
    /// Samples of silence still owed after the decoder fell behind.
    silence: usize,
}

impl QueueSource {
    /// Sets the per-chunk parameters of the later stages.
    fn refresh(&mut self) {
        self.gain = f32::from_bits(BOOST.load(Ordering::Relaxed));
        let bass = BASS.load(Ordering::Relaxed);
        self.ceiling = ceiling(self.gain, bass);
        self.shelf.target = if bass { 1. } else { 0. };
        self.eq.update();
    }

    /// Fills `chunk` with the next stretch of audio. `Some(true)` when it has some,
    /// `Some(false)` when the decoder has not caught up yet, `None` at the end of the track.
    fn refill(&mut self) -> Option<bool> {
        let channels = (self.channels.get() as usize).max(1);
        let engine = self.warm || !crate::tempo::is_default();
        loop {
            // Looked at before the queue is emptied: once it is set, nothing more is coming.
            let over = self.queue.done.load(Ordering::SeqCst) || self.queue.cancelled();
            self.raw.clear();
            if let Ok(mut samples) = self.queue.samples.lock() {
                let mut take = samples.len().min(CHUNK);
                take -= take % channels;
                self.raw.extend(samples.drain(..take));
            }
            self.queue.space.notify_all();
            if !self.raw.is_empty() {
                self.queue
                    .played
                    .fetch_add(self.raw.len() as u64, Ordering::Relaxed);
            }
            if !engine {
                if self.raw.is_empty() {
                    return if over { None } else { Some(false) };
                }
                std::mem::swap(&mut self.chunk, &mut self.raw);
                self.refresh();
                return Some(true);
            }
            self.warm = true;
            self.tempo.push(&self.raw);
            let ending = self.raw.is_empty() && over;
            if ending && !self.finishing {
                self.finishing = true;
                self.tempo.finish();
            }
            self.tempo.pull(&mut self.chunk);
            if !self.chunk.is_empty() {
                self.refresh();
                return Some(true);
            }
            if ending {
                return None;
            }
            if self.raw.is_empty() {
                return Some(false);
            }
            // Took in audio but not enough yet for a first frame: take more.
        }
    }
}

impl Iterator for QueueSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.silence > 0 {
            self.silence -= 1;
            return Some(0.0);
        }
        if self.cursor >= self.chunk.len() {
            self.chunk.clear();
            self.cursor = 0;
            match self.refill() {
                Some(true) => {}
                Some(false) => {
                    // Whole frames of silence, so the channels stay in step. Asking again for
                    // every single sample would take the queue's lock ~90,000 times a second.
                    self.silence = (self.channels.get() as usize).max(1) * 64 - 1;
                    return Some(0.0);
                }
                None => return None,
            }
        }
        let mut sample = self.chunk[self.cursor];
        self.cursor += 1;
        let channel = self.shelf.step();
        let mut shaped = !self.shelf.idle();
        if shaped {
            sample = self.shelf.process(channel, sample);
        }
        if !self.eq.idle() {
            sample = self.eq.process(channel, sample);
            shaped = true;
        }
        if shaped || self.gain > 1. || !self.leveler.idle() {
            sample = self
                .leveler
                .process(sample * self.gain.max(1.), self.ceiling);
        }
        // The mini player's analyser listens to the first channel.
        if channel == 0 {
            crate::scope::push(sample);
        }
        Some(sample)
    }
}

impl Source for QueueSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        self.channels
    }

    fn sample_rate(&self) -> SampleRate {
        self.rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

struct Playback {
    hls: Arc<Hls>,
    queue: Arc<Queue>,
    base_ms: u64,
    attached: bool,
}

fn open_output() -> Option<MixerDeviceSink> {
    DeviceSinkBuilder::open_default_sink()
        .map_err(|e| log!("cannot open the audio output: {e:?}"))
        .ok()
        .map(|mut device| {
            // Closing it after a quiet spell is routine, not worth rodio's warning.
            device.log_on_drop(false);
            device
        })
}

fn run(commands: Receiver<Command>, status: Arc<Mutex<Status>>) {
    // Open only while there is something to hear: an open output keeps Windows from sleeping.
    let mut device: Option<MixerDeviceSink> = None;
    // The last try to open it failed.
    let mut unavailable = false;
    let mut quiet_since: Option<Instant> = None;
    // One per song, made once its sample rate is known (see below).
    let mut player: Option<Player> = None;
    let mut volume = 1.;
    let mut current: Option<Playback> = None;
    let mut paused = false;
    // Once a track has ended or failed its status cannot change until the next command, so the
    // thread sleeps on the channel instead of waking 20 times a second for nothing.
    let mut settled = false;
    loop {
        let wait = match &current {
            _ if settled => None,
            None => None,
            Some(playback)
                if !paused
                    && !playback.attached
                    && !playback.queue.failed.load(Ordering::SeqCst) =>
            {
                Some(TICK)
            }
            Some(_) if paused => Some(PAUSE_TICK),
            Some(_) => Some(PLAY_TICK),
        };
        // A quiet output that is still open has to be let go on time.
        let wait = match quiet_since {
            Some(since) if device.is_some() => {
                let left = RELEASE_AFTER.saturating_sub(since.elapsed());
                Some(wait.map_or(left, |wait| wait.min(left)))
            }
            _ => wait,
        };
        let received = match wait {
            Some(wait) => commands.recv_timeout(wait),
            None => commands.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match received {
            Ok(command) => {
                settled = false;
                let load = match command {
                    Command::Load(hls, position, head) => {
                        paused = false;
                        // Opened now, while the first segment downloads.
                        if device.is_none() {
                            device = open_output();
                            unavailable = device.is_none();
                        }
                        Some((hls, position, head))
                    }
                    Command::Seek(position) => current
                        .as_ref()
                        .map(|playback| (playback.hls.clone(), position, Vec::new())),
                    Command::Pause => {
                        paused = true;
                        None
                    }
                    Command::Resume => {
                        paused = false;
                        None
                    }
                    Command::Stop => {
                        if let Some(playback) = current.take() {
                            playback.queue.cancel();
                        }
                        // Dropping the player silences it.
                        player = None;
                        None
                    }
                    Command::Volume(level) => {
                        volume = level;
                        if let Some(player) = &player {
                            player.set_volume(level);
                        }
                        None
                    }
                };
                if let Some((hls, position, head)) = load {
                    if let Some(playback) = current.take() {
                        playback.queue.cancel();
                    }
                    player = None;
                    current = Some(start(hls, position, head));
                }
                if let Some(player) = &player {
                    if paused {
                        player.pause()
                    } else {
                        player.play()
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if let Some(playback) = current.as_mut()
            && !paused
            && !playback.attached
            && let Some(&(rate, channels)) = playback.queue.format.get()
            && let (Some(rate), Some(channels)) = (NonZero::new(rate), NonZero::new(channels))
        {
            // Resuming after the output was let go.
            if device.is_none() && !unavailable {
                device = open_output();
                unavailable = device.is_none();
            }
            if let Some(device) = &device {
                // rodio reads a player's sample rate and channel count once, when its first sound
                // starts, and keeps them. A reused player plays a 48 kHz song that follows a
                // 44.1 kHz one slow and low, so each song gets its own, and it joins the mixer
                // only after the song is on it, so the first samples are read right too.
                let (fresh, output) = Player::new();
                fresh.set_volume(volume);
                fresh.append(QueueSource {
                    queue: playback.queue.clone(),
                    chunk: Vec::new(),
                    cursor: 0,
                    channels,
                    rate,
                    gain: 1.,
                    ceiling: CEILING,
                    shelf: Shelf::new(rate.get(), channels.get() as usize),
                    eq: crate::eq::Equalizer::new(rate.get(), channels.get() as usize),
                    leveler: Leveler::new(rate.get(), channels.get() as usize),
                    tempo: crate::tempo::Tempo::new(rate.get(), channels.get() as usize),
                    warm: false,
                    finishing: false,
                    raw: Vec::new(),
                    silence: 0,
                });
                device.mixer().add(output);
                player = Some(fresh);
                playback.attached = true;
                log!("decoding works: {rate} Hz, {channels} channels");
            }
        }
        let next = match &current {
            None => Status::default(),
            Some(playback) => {
                let queue = &playback.queue;
                let failed = queue.failed.load(Ordering::SeqCst) || unavailable;
                let done = queue.done.load(Ordering::SeqCst);
                let empty = queue.empty();
                let played_ms = queue
                    .format
                    .get()
                    .map(|&(rate, channels)| {
                        queue.played.load(Ordering::Relaxed) * 1000
                            / (u64::from(rate) * u64::from(channels.max(1))).max(1)
                    })
                    .unwrap_or(0);
                // A paused song whose output was let go keeps its place, even when the last
                // of its audio had already left the queue.
                let held = paused && !playback.attached && played_ms > 0;
                let ended = !failed
                    && !held
                    && done
                    && empty
                    && player.as_ref().is_none_or(|player| player.empty());
                Status {
                    loaded: true,
                    playing: !paused && !failed && !ended,
                    buffering: !paused && !done && empty,
                    ended,
                    failed,
                    position_ms: (playback.base_ms + played_ms).min(playback.hls.duration_ms),
                    duration_ms: playback.hls.duration_ms,
                }
            }
        };
        settled = next.ended || next.failed;
        if paused || settled || current.is_none() {
            let since = *quiet_since.get_or_insert_with(Instant::now);
            if device.is_some() && since.elapsed() >= RELEASE_AFTER {
                player = None;
                device = None;
                // A paused song gets a new player on the same buffered audio when it resumes.
                if paused
                    && !settled
                    && let Some(playback) = &mut current
                {
                    playback.attached = false;
                }
            }
        } else {
            quiet_since = None;
        }
        if let Ok(mut shared) = status.lock() {
            *shared = next;
        }
    }
}

fn start(hls: Arc<Hls>, position_ms: u64, head: Vec<Vec<u8>>) -> Playback {
    let position_ms = position_ms.min(hls.duration_ms.saturating_sub(1000));
    let first = hls
        .segments
        .iter()
        .rposition(|segment| segment.start_ms <= position_ms)
        .unwrap_or(0);
    let skip_ms = position_ms - hls.segments[first].start_ms;
    let queue = Queue::new();
    let worker_queue = queue.clone();
    let worker_hls = hls.clone();
    let _ = std::thread::Builder::new()
        .name("decoder".into())
        .spawn(move || {
            let head = if first == 0 { head } else { Vec::new() };
            if let Err(reason) = decode(&worker_hls, first, skip_ms, head, &worker_queue)
                && !worker_queue.cancelled()
            {
                log!("decoder FAILED: {reason}");
                worker_queue.failed.store(true, Ordering::SeqCst);
            }
            worker_queue.done.store(true, Ordering::SeqCst);
        });
    Playback {
        hls,
        queue,
        base_ms: position_ms,
        attached: false,
    }
}

fn decode(
    hls: &Hls,
    first: usize,
    skip_ms: u64,
    head: Vec<Vec<u8>>,
    queue: &Arc<Queue>,
) -> Result<(), String> {
    let mut urls: VecDeque<String> = VecDeque::with_capacity(hls.segments.len() - first + 1);
    urls.extend(hls.init.clone());
    urls.extend(
        hls.segments[first..]
            .iter()
            .map(|segment| segment.url.clone()),
    );
    urls.drain(..head.len().min(urls.len()));
    let reader = SegmentReader {
        ready: head.into(),
        urls,
        buffer: Vec::new(),
        cursor: 0,
        queue: queue.clone(),
    };
    let stream = MediaSourceStream::new(
        Box::new(ReadOnlySource::new(reader)),
        MediaSourceStreamOptions::default(),
    );
    let mut hint = Hint::new();
    hint.with_extension(if hls.init.is_some() { "mp4" } else { "mp3" });
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| format!("unrecognized audio: {e}"))?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or("no audio track")?;
    let track_id = track.id;
    let Some(CodecParameters::Audio(params)) = track.codec_params.clone() else {
        return Err("no audio codec".into());
    };
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .map_err(|e| format!("no decoder for this format: {e}"))?;
    let mut interleaved: Vec<f32> = Vec::new();
    let mut skip_samples: Option<usize> = None;
    let mut capacity = 0;
    let (mut bytes, mut frames) = (0u64, 0u64);
    while !queue.cancelled() {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(_) if queue.cancelled() => break,
            Err(e) => return Err(format!("reading audio: {e}")),
        };
        if packet.track_id != track_id {
            continue;
        }
        let Ok(buffer) = decoder.decode(&packet) else {
            continue;
        };
        let rate = buffer.spec().rate();
        let channels = buffer.spec().channels().count() as u16;
        if rate == 0 || channels == 0 {
            continue;
        }
        if queue.format.get().is_none() {
            let _ = queue.format.set((rate, channels));
            capacity = rate as usize * channels as usize * BUFFER_SECONDS;
        }
        interleaved.clear();
        buffer.copy_to_vec_interleaved(&mut interleaved);
        bytes += packet.data.len() as u64;
        frames += (interleaved.len() / channels as usize) as u64;
        crate::scope::stream(bytes, frames, rate);
        let skip = skip_samples
            .get_or_insert((skip_ms * u64::from(rate) / 1000) as usize * channels as usize);
        let start = (*skip).min(interleaved.len());
        *skip -= start;
        if start < interleaved.len() && !queue.push(&interleaved[start..], capacity) {
            break;
        }
    }
    if queue.format.get().is_none() && !queue.cancelled() {
        log!("the decoder reached the end without producing any sound");
    }
    Ok(())
}

struct SegmentReader {
    ready: VecDeque<Vec<u8>>,
    urls: VecDeque<String>,
    buffer: Vec<u8>,
    cursor: usize,
    queue: Arc<Queue>,
}

impl Read for SegmentReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.cursor >= self.buffer.len() {
            if self.queue.cancelled() {
                return Ok(0);
            }
            let data = match self.ready.pop_front() {
                Some(data) => data,
                None => {
                    let Some(url) = self.urls.pop_front() else {
                        return Ok(0);
                    };
                    (0..FETCH_ATTEMPTS)
                        .take_while(|_| !self.queue.cancelled())
                        .find_map(|_| api::fetch_media(&url))
                        .ok_or_else(|| io::Error::other("segment download failed"))?
                }
            };
            self.buffer = data;
            self.cursor = 0;
        }
        let count = out.len().min(self.buffer.len() - self.cursor);
        out[..count].copy_from_slice(&self.buffer[self.cursor..self.cursor + count]);
        self.cursor += count;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Session;

    #[test]
    #[ignore]
    fn first_seconds_decode() {
        let session = Session::new(crate::token::load());
        let library = session.library().unwrap();
        let track = library
            .shelves
            .iter()
            .flat_map(|shelf| &shelf.items)
            .find_map(|item| item.track_id)
            .unwrap();
        let hls = session.stream(track).unwrap();
        println!(
            "segments {} duration {} ms",
            hls.segments.len(),
            hls.duration_ms
        );
        let queue = Queue::new();
        let worker = queue.clone();
        let handle = std::thread::spawn(move || decode(&hls, 1, 2500, Vec::new(), &worker));
        std::thread::sleep(Duration::from_secs(4));
        let buffered = queue.samples.lock().unwrap().len();
        queue.cancel();
        let _ = handle.join();
        println!("format {:?} buffered {buffered}", queue.format.get());
        assert!(queue.format.get().is_some() && buffered > 44_100);
    }

    // A public track that SoundCloud serves only as MP3 HLS.
    #[test]
    #[ignore]
    fn mp3_only_track_decodes() {
        let hls = Session::new(None).stream(1302311629).unwrap();
        assert!(hls.init.is_none());
        let queue = Queue::new();
        let worker = queue.clone();
        let handle = std::thread::spawn(move || decode(&hls, 1, 500, Vec::new(), &worker));
        std::thread::sleep(Duration::from_secs(4));
        let buffered = queue.samples.lock().unwrap().len();
        queue.cancel();
        let _ = handle.join();
        println!("format {:?} buffered {buffered}", queue.format.get());
        assert!(queue.format.get().is_some() && buffered > 44_100);
    }
}
