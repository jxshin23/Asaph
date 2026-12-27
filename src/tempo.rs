//! Speed and pitch, set apart from each other.
//!
//! Speed is changed by WSOLA (waveform-similarity overlap-add): the song is cut into long
//! overlapping Hann-windowed frames, and each next frame is taken from where the waveform best
//! lines up with the end of the previous one, so beats and notes stay in phase and nothing
//! flutters or sounds robotic. Pitch is then changed by reading that result back at another
//! rate with a windowed-sinc resampler, which is clean (no aliasing, no zipper noise).
//!
//! At normal speed and pitch both stages are exact copies, so the song is left untouched. The
//! settings glide to their new values, so moving a slider never clicks.

use std::sync::atomic::{AtomicU32, Ordering};

pub const MIN_SPEED: f32 = 0.5;
pub const MAX_SPEED: f32 = 2.0;
pub const MAX_SEMITONES: f32 = 12.;

/// Frame length, in seconds. Long enough for low notes, short enough to keep drums crisp.
const FRAME_SECONDS: f32 = 0.036;
/// How far, in seconds, the next frame may move to find a better join.
const SEARCH_SECONDS: f32 = 0.012;
/// Per hop, the share of the distance to the new speed or pitch that is covered.
const GLIDE: f32 = 0.1;
/// Resampler reach, in input frames, on each side.
const HALF_TAPS: usize = 8;
/// Per output frame, the share of the distance to the new pitch ratio that is covered.
const RATIO_GLIDE: f32 = 0.0015;
/// Input kept behind the read point before the buffers are compacted, in frames.
const TRIM: usize = 1 << 15;

static SPEED: AtomicU32 = AtomicU32::new(0x3f80_0000);
static PITCH: AtomicU32 = AtomicU32::new(0);

/// `speed` is a multiplier (1 is normal); `semitones` shifts the pitch (0 is normal).
pub fn set(speed: f32, semitones: f32) {
    SPEED.store(clean_speed(speed).to_bits(), Ordering::Relaxed);
    PITCH.store(clean_pitch(semitones).to_bits(), Ordering::Relaxed);
}

pub fn clean_speed(speed: f32) -> f32 {
    if speed.is_finite() {
        // Whole hundredths, so "1.00x" really is normal and the engine can step aside.
        ((speed.clamp(MIN_SPEED, MAX_SPEED)) * 100.).round() / 100.
    } else {
        1.
    }
}

pub fn clean_pitch(semitones: f32) -> f32 {
    if semitones.is_finite() {
        (semitones.clamp(-MAX_SEMITONES, MAX_SEMITONES) * 10.).round() / 10.
    } else {
        0.
    }
}

pub fn speed() -> f32 {
    f32::from_bits(SPEED.load(Ordering::Relaxed))
}

pub fn pitch() -> f32 {
    f32::from_bits(PITCH.load(Ordering::Relaxed))
}

pub fn is_default() -> bool {
    speed() == 1. && pitch() == 0.
}

fn ratio_of(semitones: f32) -> f32 {
    (semitones / 12.).exp2()
}

pub struct Tempo {
    channels: usize,
    /// Frame length and the step between frames, in sample frames.
    frame: usize,
    hop: usize,
    reach: usize,
    window: Vec<f32>,
    /// Source audio not yet used up, interleaved; `base` is the absolute frame number of its
    /// first frame.
    input: Vec<f32>,
    base: usize,
    /// Where the next frame would start at the exact speed, and where the last one did start.
    ideal: f64,
    last: Option<usize>,
    /// The overlapping tail of the frames laid down so far.
    tail: Vec<f32>,
    /// Absolute end of the real audio once the source has run out.
    end: Option<usize>,
    stretched_out: bool,
    speed: f32,
    semitones: f32,
    /// Time-stretched audio waiting for the resampler, as `input` above.
    middle: Vec<f32>,
    middle_base: usize,
    read: f64,
    ratio: f32,
    resampled_out: bool,
}

impl Tempo {
    pub fn new(rate: u32, channels: usize) -> Self {
        let channels = channels.max(1);
        let rate = rate.max(8000) as f32;
        let frame = (((rate * FRAME_SECONDS) as usize) / 8 * 8).max(64);
        let hop = frame / 2;
        Self {
            channels,
            frame,
            hop,
            reach: ((rate * SEARCH_SECONDS) as usize).max(4),
            window: (0..frame)
                .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / frame as f32).cos())
                .collect(),
            input: Vec::new(),
            base: 0,
            ideal: 0.,
            last: None,
            tail: vec![0.; frame * channels],
            end: None,
            stretched_out: false,
            speed: speed(),
            semitones: pitch(),
            middle: Vec::new(),
            middle_base: 0,
            read: 0.,
            ratio: ratio_of(pitch()),
            resampled_out: false,
        }
    }

    /// Adds source samples (whole frames, interleaved).
    pub fn push(&mut self, samples: &[f32]) {
        self.input.extend_from_slice(samples);
    }

    /// Tells the engine the source is over, so it plays out what it holds.
    pub fn finish(&mut self) {
        if self.end.is_some() {
            return;
        }
        self.end = Some(self.base + self.input.len() / self.channels);
        let padding = (self.frame + self.reach * 2 + HALF_TAPS * 4) * self.channels;
        self.input.resize(self.input.len() + padding, 0.);
    }

    /// True once everything pushed, after `finish`, has been pulled.
    #[allow(dead_code)]
    pub fn drained(&self) -> bool {
        self.resampled_out
    }

    /// Appends all the output that the input so far allows.
    pub fn pull(&mut self, out: &mut Vec<f32>) {
        self.stretch();
        self.resample(out);
    }

    fn frames_in(&self) -> usize {
        self.base + self.input.len() / self.channels
    }

    fn mono(&self, frame: usize) -> f32 {
        let at = (frame - self.base) * self.channels;
        let slice = &self.input[at..at + self.channels];
        slice.iter().sum::<f32>() / self.channels as f32
    }

    /// Time-stretches by `speed / pitch ratio`: the resampler after it makes up the rest.
    fn stretch(&mut self) {
        while !self.stretched_out {
            // Glide toward the wanted speed and pitch.
            let next_speed = approach(self.speed, speed(), GLIDE, 1e-3);
            let next_semitones = approach(self.semitones, pitch(), GLIDE, 1e-2);
            let stretch = (next_speed / ratio_of(next_semitones)).clamp(0.2, 5.);
            let exact = next_speed == 1. && next_semitones == 0.;

            let (start, next_ideal) = match self.last {
                None => (0usize, 0.),
                Some(last) if exact => (last + self.hop, (last + self.hop) as f64),
                Some(last) => {
                    let ideal = self.ideal + self.hop as f64 * f64::from(stretch);
                    let low = (ideal - self.reach as f64).max(0.) as usize;
                    let high = (ideal + self.reach as f64) as usize;
                    // The room the search needs must be there, or else it waits.
                    if self.end.is_none() && self.frames_in() < high + self.frame + 1 {
                        return;
                    }
                    (self.best_start(last, low, high), ideal)
                }
            };
            if let Some(end) = self.end {
                if start >= end || (self.last.is_some() && next_ideal >= end as f64 + 1.) {
                    // The last frame's second half is still waiting in the tail.
                    let done = self.hop * self.channels;
                    self.middle.extend_from_slice(&self.tail[..done]);
                    self.stretched_out = true;
                    break;
                }
            }
            if self.end.is_none() && self.frames_in() < start + self.frame {
                return;
            }
            self.speed = next_speed;
            self.semitones = next_semitones;
            self.lay(start);
            self.last = Some(start);
            self.ideal = next_ideal;
            self.compact();
        }
    }

    /// Of the starts from `low` to `high`, the one whose opening best continues the last frame.
    fn best_start(&self, last: usize, low: usize, high: usize) -> usize {
        let natural = last + self.hop;
        let hop = self.hop;
        // The last frame's untaken second half, as the music itself would go on.
        let template: Vec<f32> = (0..hop).map(|i| self.mono(natural + i)).collect();
        let energy = template.iter().map(|x| x * x).sum::<f32>();
        if energy < 1e-9 {
            // Silence: nothing to line up with, so keep the natural flow.
            return natural.clamp(low, high);
        }
        let score = |this: &Self, start: usize, step: usize| -> f32 {
            let mut dot = 0.;
            let mut power = 1e-6;
            let mut i = 0;
            while i < hop {
                let sample = this.mono(start + i);
                dot += template[i] * sample;
                power += sample * sample;
                i += step;
            }
            dot / power.sqrt()
        };
        let mut best = (low, f32::MIN);
        let mut start = low;
        while start <= high {
            let value = score(self, start, 4);
            if value > best.1 {
                best = (start, value);
            }
            start += 4;
        }
        let mut chosen = (best.0, f32::MIN);
        for start in best.0.saturating_sub(3).max(low)..=(best.0 + 3).min(high) {
            let value = score(self, start, 1);
            if value > chosen.1 {
                chosen = (start, value);
            }
        }
        chosen.0
    }

    /// Windows the frame starting at `start` and adds it onto the tail; the finished first half
    /// goes on to the resampler.
    fn lay(&mut self, start: usize) {
        let channels = self.channels;
        let at = (start - self.base) * channels;
        for i in 0..self.frame {
            // The very first frame has nothing to fade from, so it opens at full level: that
            // way the engine can take over from plain playback without a dip.
            let weight = if self.last.is_none() && i < self.hop {
                1.
            } else {
                self.window[i]
            };
            for c in 0..channels {
                self.tail[i * channels + c] += weight * self.input[at + i * channels + c];
            }
        }
        let done = self.hop * channels;
        self.middle.extend_from_slice(&self.tail[..done]);
        self.tail.copy_within(done.., 0);
        let len = self.tail.len();
        self.tail[len - done..].fill(0.);
    }

    fn compact(&mut self) {
        let keep = match self.last {
            Some(last) => (last + self.hop)
                .min((self.ideal as usize).saturating_sub(self.reach + self.hop))
                .max(self.base),
            None => self.base,
        };
        if keep > self.base + TRIM {
            let drop = keep - self.base;
            self.input.drain(..drop * self.channels);
            self.base = keep;
        }
    }

    /// Reads the stretched audio at the pitch ratio, with a windowed sinc.
    fn resample(&mut self, out: &mut Vec<f32>) {
        let channels = self.channels;
        let target = ratio_of(self.semitones);
        let middle_end = |this: &Self| this.middle_base + this.middle.len() / this.channels;
        let mut taps = [0f32; HALF_TAPS * 2];
        while !self.resampled_out {
            // The pitch glides per frame, not per hop, so bends are smooth.
            if self.ratio != target {
                self.ratio += (target - self.ratio) * RATIO_GLIDE;
                // Not much smaller: near 1.0 an f32 stops moving a few 1e-5 short.
                if (self.ratio - target).abs() < 1e-4 {
                    self.ratio = target;
                }
            }
            let whole = self.read.floor();
            let index = whole as usize;
            let fraction = (self.read - whole) as f32;
            let available = middle_end(self);
            if self.stretched_out {
                if index >= available {
                    self.resampled_out = true;
                    break;
                }
            } else if index + HALF_TAPS + 1 >= available {
                break;
            }
            if self.ratio == 1. && target == 1. && fraction == 0. {
                // Plain copy: the exact case.
                let at = (index - self.middle_base) * channels;
                out.extend_from_slice(&self.middle[at..at + channels]);
                self.read += 1.;
                continue;
            }
            // Below the new Nyquist when going up in pitch, so nothing folds back.
            let cutoff = (1. / self.ratio).min(1.);
            let mut total = 0.;
            for (k, tap) in taps.iter_mut().enumerate() {
                let distance = k as f32 - (HALF_TAPS as f32 - 1.) - fraction;
                let x = distance * cutoff;
                let sinc = if x.abs() < 1e-6 {
                    1.
                } else {
                    (std::f32::consts::PI * x).sin() / (std::f32::consts::PI * x)
                };
                let place = (distance / HALF_TAPS as f32).clamp(-1., 1.);
                // Blackman: far side lobes, so little leaks through.
                let angle = std::f32::consts::PI * (place + 1.);
                let window = 0.42 - 0.5 * angle.cos() + 0.08 * (2. * angle).cos();
                *tap = sinc * window * cutoff;
                total += *tap;
            }
            for tap in taps.iter_mut() {
                *tap /= total;
            }
            for c in 0..channels {
                let mut sum = 0.;
                for (k, tap) in taps.iter().enumerate() {
                    let frame = index as isize + k as isize - (HALF_TAPS as isize - 1);
                    if frame < self.middle_base as isize || frame as usize >= available {
                        continue;
                    }
                    sum += tap * self.middle[(frame as usize - self.middle_base) * channels + c];
                }
                out.push(sum);
            }
            self.read += f64::from(self.ratio);
            if self.ratio == target && target == 1. {
                // Settled back to normal: land on a whole frame so the copy can take over.
                self.read = self.read.round();
            }
        }
        // Forget what has been read.
        let keep = (self.read.floor() as usize).saturating_sub(HALF_TAPS + 1);
        if keep > self.middle_base + TRIM {
            let drop = keep - self.middle_base;
            self.middle.drain(..drop * channels);
            self.middle_base = keep;
        }
    }
}

fn approach(now: f32, target: f32, share: f32, close: f32) -> f32 {
    if (now - target).abs() <= close {
        target
    } else {
        now + (target - now) * share
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// The settings are global, so the tests take turns.
    static TURN: Mutex<()> = Mutex::new(());

    fn run(speed_to: f32, semitones: f32, seconds: f32) -> Vec<f32> {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let rate = 44100;
        set(speed_to, semitones);
        let mut tempo = Tempo::new(rate, 1);
        tempo.speed = clean_speed(speed_to);
        tempo.semitones = clean_pitch(semitones);
        tempo.ratio = ratio_of(tempo.semitones);
        let count = (rate as f32 * seconds) as usize;
        let signal: Vec<f32> = (0..count)
            .map(|n| (std::f32::consts::TAU * 440. * n as f32 / rate as f32).sin() * 0.5)
            .collect();
        let mut out = Vec::new();
        for chunk in signal.chunks(2048) {
            tempo.push(chunk);
            tempo.pull(&mut out);
        }
        tempo.finish();
        tempo.pull(&mut out);
        assert!(tempo.drained());
        set(1., 0.);
        out
    }

    #[test]
    fn normal_is_untouched() {
        let out = run(1., 0., 1.);
        assert!(out.len() >= 44100 && out.len() < 44100 + 2000, "{}", out.len());
        for (n, sample) in out.iter().enumerate().skip(1000).take(5000) {
            let wanted = (std::f32::consts::TAU * 440. * n as f32 / 44100.).sin() * 0.5;
            assert!((sample - wanted).abs() < 1e-3, "frame {n}");
        }
    }

    #[test]
    fn going_back_to_normal_settles_exactly() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        set(0.85, -3.);
        let mut tempo = Tempo::new(44100, 1);
        let mut out = Vec::new();
        tempo.push(&vec![0.25; 44100]);
        tempo.pull(&mut out);
        set(1., 0.);
        tempo.push(&vec![0.25; 44100 * 3]);
        tempo.pull(&mut out);
        assert_eq!(tempo.speed, 1.);
        assert_eq!(tempo.semitones, 0.);
        assert_eq!(tempo.ratio, 1.);
    }

    #[test]
    fn speed_changes_length_not_pitch() {
        let out = run(1.5, 0., 2.);
        let expected = 44100. * 2. / 1.5;
        assert!((out.len() as f32 - expected).abs() < 3000., "{}", out.len());
        // Still a 440 Hz tone: count the rising zero crossings in the steady part.
        let part = &out[10000..10000 + 44100 / 2];
        let crossings = part.windows(2).filter(|w| w[0] < 0. && w[1] >= 0.).count();
        assert!((crossings as i32 - 220).abs() <= 3, "{crossings}");
    }

    #[test]
    fn pitch_changes_tone_not_length() {
        let out = run(1., 12., 2.);
        assert!((out.len() as f32 - 88200.).abs() < 3000., "{}", out.len());
        let part = &out[10000..10000 + 44100 / 2];
        let crossings = part.windows(2).filter(|w| w[0] < 0. && w[1] >= 0.).count();
        assert!((crossings as i32 - 440).abs() <= 4, "{crossings}");
    }
}
