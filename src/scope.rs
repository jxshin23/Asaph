//! What the mini player's spectrum analyser and its kbps and kHz readouts are drawn from: the
//! last few milliseconds that were played, and the format of the stream being decoded.

use std::f32::consts::PI;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

/// As many bars as Winamp's analyser has.
pub const BARS: usize = 19;
const SIZE: usize = 1024;

static RING: [AtomicU32; SIZE] = [const { AtomicU32::new(0) }; SIZE];
static WRITTEN: AtomicUsize = AtomicUsize::new(0);
static KBPS: AtomicU32 = AtomicU32::new(0);
static KHZ: AtomicU32 = AtomicU32::new(0);

/// Takes one sample of the first channel. Called from the audio thread, so it never waits.
pub fn push(sample: f32) {
    let at = WRITTEN.fetch_add(1, Relaxed);
    RING[at % SIZE].store(sample.to_bits(), Relaxed);
}

/// How many samples have gone by. When this stands still nothing is being heard through us.
pub fn written() -> usize {
    WRITTEN.load(Relaxed)
}

/// Notes the stream's format: `bytes` of compressed audio made `frames` frames at `rate`.
pub fn stream(bytes: u64, frames: u64, rate: u32) {
    if frames == 0 {
        return;
    }
    let measured = (bytes as f64 * 8. * f64::from(rate) / frames as f64 / 1000.) as f32;
    // The measured rate wobbles a little around the one the stream was encoded at.
    let nearest = [32., 48., 64., 96., 128., 160., 192., 224., 256., 320.]
        .into_iter()
        .min_by(|a: &f32, b: &f32| (a - measured).abs().total_cmp(&(b - measured).abs()))
        .unwrap_or(measured);
    KBPS.store(nearest as u32, Relaxed);
    KHZ.store(rate / 1000, Relaxed);
}

/// The stream's kilobits per second and kilohertz, 0 while unknown.
pub fn readout() -> (u32, u32) {
    (KBPS.load(Relaxed), KHZ.load(Relaxed))
}

/// The height of every bar right now, from 0 to 1, lowest frequencies first.
pub fn bars() -> [f32; BARS] {
    let start = WRITTEN.load(Relaxed);
    let mut re = [0f32; SIZE];
    let mut im = [0f32; SIZE];
    for i in 0..SIZE {
        let sample = f32::from_bits(RING[start.wrapping_add(i) % SIZE].load(Relaxed));
        re[i] = sample * (0.5 - 0.5 * (2. * PI * i as f32 / SIZE as f32).cos());
    }
    fft(&mut re, &mut im);
    let mut bars = [0.; BARS];
    let mut low = 1;
    for (i, bar) in bars.iter_mut().enumerate() {
        // Bands spaced evenly by pitch, each at least one bin wide.
        let high = (2. * 200f32.powf((i + 1) as f32 / BARS as f32)).round() as usize;
        let high = high.max(low + 1);
        let peak = (low..high)
            .map(|bin| re[bin].hypot(im[bin]) * 4. / SIZE as f32)
            .fold(0f32, f32::max);
        // Music has less in the higher notes, so they are lifted a little.
        let db = 20. * peak.max(1e-6).log10() + 2.5 * (low as f32).log2();
        *bar = ((db + 54.) / 54.).clamp(0., 1.);
        low = high;
    }
    bars
}

/// A plain radix-2 Fourier transform, in place.
fn fft(re: &mut [f32; SIZE], im: &mut [f32; SIZE]) {
    let mut j = 0;
    for i in 1..SIZE {
        let mut bit = SIZE >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= SIZE {
        let angle = -2. * PI / len as f32;
        for start in (0..SIZE).step_by(len) {
            for k in 0..len / 2 {
                let (sin, cos) = (angle * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let (x, y) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                re[b] = re[a] - x;
                im[b] = im[a] - y;
                re[a] += x;
                im[a] += y;
            }
        }
        len <<= 1;
    }
}
