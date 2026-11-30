//! The plugin's most recent output for patch surfaces' live displays (`Series` in Luau): a
//! spectrum, a waveform window and stereo samples. Like [`bands`](crate::bands) it only listens.
//!
//! Two halves:
//! - [`Scope`]: a ring of the last [`SCOPE_FRAMES`] output frames. The audio thread writes it
//!   ([`Scope::write`], atomics only, no allocation, no lock); the editor reads the newest frames
//!   once per frame. A read can race a write and see a few frames from the next block: harmless
//!   for a picture.
//! - [`Analyser`]: the editor's side, turning those frames into the numbers a surface draws.
//!   The FFT runs here, on the UI thread, never on the audio thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use atomic_float::AtomicF32;
use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};

use crate::Frame;

/// Frames the ring keeps (≈ 170 ms at 48 kHz): one FFT window.
pub const SCOPE_FRAMES: usize = 8192;
/// The spectrum's FFT size (≈ 85 ms at 48 kHz, 11.7 Hz per bin).
pub const FFT_SIZE: usize = 4096;
/// Values in the spectrum: log-spaced bands from [`SPECTRUM_LOW`] to [`SPECTRUM_HIGH`].
pub const SPECTRUM_BANDS: usize = 96;
pub const SPECTRUM_LOW: f32 = 20.0;
pub const SPECTRUM_HIGH: f32 = 20_000.0;
/// The spectrum's floor: this many dB below full scale is 0, full scale is 1.
pub const SPECTRUM_RANGE_DB: f32 = 78.0;
/// Tilt, dB per octave around 1 kHz, so a mix looks roughly flat (music falls off by about this
/// much towards the highs; analysers in mixing plugins do the same).
pub const SPECTRUM_TILT_DB: f32 = 4.5;
/// Valleys up to three bands wide are filled to this far (0..1, ≈ 3 dB) below the lower of the
/// peaks around them ([`VALLEY_REACH`] bands to each side): the gaps between a chord's harmonics
/// would otherwise cut deep, narrow notches. Peaks never change.
pub const VALLEY_FILL: f32 = 0.04;
pub const VALLEY_REACH: usize = 2;
/// How fast a band falls once its level drops (0..1 per second); rising is instant.
pub const SPECTRUM_FALL: f32 = 1.2;
/// The waveform: this many frames shown (≈ 43 ms at 48 kHz) as [`WAVE_POINTS`] values.
pub const WAVE_FRAMES: usize = 2048;
pub const WAVE_POINTS: usize = 256;
/// Stereo: the newest this many frames, as left/right pairs.
pub const STEREO_FRAMES: usize = 512;

pub struct Scope {
    left: Box<[AtomicF32]>,
    right: Box<[AtomicF32]>,
    /// Frames written so far (the next one goes to `written % SCOPE_FRAMES`).
    written: AtomicUsize,
}

impl Scope {
    pub fn new() -> Self {
        let zeros = || (0..SCOPE_FRAMES).map(|_| AtomicF32::new(0.0)).collect::<Vec<_>>().into_boxed_slice();
        Scope { left: zeros(), right: zeros(), written: AtomicUsize::new(0) }
    }

    /// Audio thread: appends `frames`. Real-time safe.
    pub fn write(&self, frames: &[Frame]) {
        let mut w = self.written.load(Ordering::Relaxed);
        for f in frames {
            let i = w % SCOPE_FRAMES;
            self.left[i].store(f[0], Ordering::Relaxed);
            self.right[i].store(f[1], Ordering::Relaxed);
            w = w.wrapping_add(1);
        }
        self.written.store(w, Ordering::Release);
    }

    /// The newest `n` frames (at most [`SCOPE_FRAMES`]), oldest first, into `out`.
    pub fn latest(&self, n: usize, out: &mut Vec<Frame>) {
        let n = n.min(SCOPE_FRAMES);
        let end = self.written.load(Ordering::Acquire);
        out.clear();
        out.extend((0..n).map(|k| {
            let i = end.wrapping_sub(n).wrapping_add(k) % SCOPE_FRAMES;
            [self.left[i].load(Ordering::Relaxed), self.right[i].load(Ordering::Relaxed)]
        }));
    }
}

impl Default for Scope {
    fn default() -> Self {
        Self::new()
    }
}

/// The editor's side: what each `Series` is, computed from a [`Scope`].
pub struct Analyser {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    /// Sum of the window: a full-scale sine reads as 1 after dividing by half of it.
    window_gain: f32,
    buf: Vec<Complex32>,
    frames: Vec<Frame>,
    /// The spectrum as last shown (it falls at [`SPECTRUM_FALL`]).
    spectrum: Vec<f32>,
}

impl Analyser {
    pub fn new() -> Self {
        let fft = FftPlanner::new().plan_fft_forward(FFT_SIZE);
        // Hann: low leakage, so a quiet band next to a loud one still shows.
        let window: Vec<f32> =
            (0..FFT_SIZE).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / FFT_SIZE as f32).cos()).collect();
        let window_gain = window.iter().sum();
        Analyser {
            fft,
            window,
            window_gain,
            buf: vec![Complex32::new(0.0, 0.0); FFT_SIZE],
            frames: Vec::with_capacity(SCOPE_FRAMES),
            spectrum: vec![0.0; SPECTRUM_BANDS],
        }
    }

    /// [`SPECTRUM_BANDS`] values 0..1, lows first: each band's level (the loudest FFT bin in it,
    /// or between the two nearest where a band is narrower than a bin), tilted by
    /// [`SPECTRUM_TILT_DB`], over [`SPECTRUM_RANGE_DB`]. `dt`: seconds since the last call (how
    /// far a band may have fallen).
    pub fn spectrum(&mut self, scope: &Scope, sample_rate: f32, dt: f32) -> Vec<f32> {
        scope.latest(FFT_SIZE, &mut self.frames);
        for (k, (b, f)) in self.buf.iter_mut().zip(&self.frames).enumerate() {
            *b = Complex32::new(0.5 * (f[0] + f[1]) * self.window[k], 0.0);
        }
        self.fft.process(&mut self.buf);
        let scale = 2.0 / self.window_gain;
        let mag = |k: usize| self.buf[k.min(FFT_SIZE / 2)].norm() * scale;
        let bin_hz = sample_rate.max(1.0) / FFT_SIZE as f32;
        let high = SPECTRUM_HIGH.min(sample_rate * 0.5);
        let ratio = (high / SPECTRUM_LOW).max(1.0);
        let fall = SPECTRUM_FALL * dt.clamp(0.0, 0.25);
        let mut now = [0.0f32; SPECTRUM_BANDS];
        for (b, out) in now.iter_mut().enumerate() {
            let edge = |x: f32| SPECTRUM_LOW * ratio.powf(x / SPECTRUM_BANDS as f32);
            let (lo, hi) = (edge(b as f32), edge(b as f32 + 1.0));
            let (k0, k1) = ((lo / bin_hz).ceil() as usize, (hi / bin_hz).floor() as usize);
            let amp = if k1 >= k0 {
                (k0..=k1).map(mag).fold(0.0, f32::max)
            } else {
                // Narrower than a bin (the lows): between the two bins around its centre.
                let x = (lo * hi).sqrt() / bin_hz;
                let (k, t) = (x.floor() as usize, x.fract());
                mag(k) * (1.0 - t) + mag(k + 1) * t
            };
            let centre = (lo * hi).sqrt();
            let db = 20.0 * amp.max(1e-9).log10() + SPECTRUM_TILT_DB * (centre / 1000.0).log2();
            *out = ((db + SPECTRUM_RANGE_DB) / SPECTRUM_RANGE_DB).clamp(0.0, 1.0);
        }
        // Fill narrow valleys: up to the lower of the highest bands on either side, nearby.
        let raw = now;
        for b in 1..SPECTRUM_BANDS - 1 {
            let left = raw[b.saturating_sub(VALLEY_REACH)..b].iter().copied().fold(0.0, f32::max);
            let right = raw[b + 1..(b + 1 + VALLEY_REACH).min(SPECTRUM_BANDS)].iter().copied().fold(0.0, f32::max);
            now[b] = raw[b].max(left.min(right) - VALLEY_FILL);
        }
        for (shown, v) in self.spectrum.iter_mut().zip(now) {
            *shown = v.max(*shown - fall);
        }
        self.spectrum.clone()
    }

    /// [`WAVE_POINTS`] values −1..1: [`WAVE_FRAMES`] of the mono signal, starting at a rising zero
    /// crossing so a steady tone stands still instead of sliding. The crossing is found between
    /// samples and the points are read at exact positions from it (linear interpolation), so the
    /// picture doesn't wobble by a sample; a peak narrower than the points' spacing (8 frames)
    /// can fall between two of them.
    pub fn waveform(&mut self, scope: &Scope) -> Vec<f32> {
        scope.latest(2 * WAVE_FRAMES, &mut self.frames);
        let len = self.frames.len();
        let mono = |i: usize| self.frames.get(i).map_or(0.0, |f| 0.5 * (f[0] + f[1]));
        // The newest crossing that still leaves a whole window after it.
        let latest_start = len.saturating_sub(WAVE_FRAMES + 1);
        let start = (1..=latest_start)
            .rev()
            .find(|&i| mono(i - 1) < 0.0 && mono(i) >= 0.0)
            .map_or(latest_start as f32, |i| {
                let (a, b) = (mono(i - 1), mono(i));
                (i - 1) as f32 + -a / (b - a)
            });
        let per = WAVE_FRAMES as f32 / WAVE_POINTS as f32;
        (0..WAVE_POINTS)
            .map(|p| {
                let x = start + p as f32 * per;
                let (i, t) = (x.floor() as usize, x.fract());
                (mono(i) * (1.0 - t) + mono(i + 1) * t).clamp(-1.0, 1.0)
            })
            .collect()
    }

    /// The newest [`STEREO_FRAMES`] as pairs, oldest first: left, right, left, right, …
    /// (−1..1). A vectorscope draws `x = (right − left) / √2, y = (left + right) / √2`.
    pub fn stereo(&mut self, scope: &Scope) -> Vec<f32> {
        scope.latest(STEREO_FRAMES, &mut self.frames);
        self.frames.iter().flat_map(|f| [f[0].clamp(-1.0, 1.0), f[1].clamp(-1.0, 1.0)]).collect()
    }
}

impl Default for Analyser {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    fn sine(scope: &Scope, hz: f32, amp: f32, frames: usize) {
        let block: Vec<Frame> = (0..frames)
            .map(|i| {
                let x = amp * (std::f32::consts::TAU * hz * i as f32 / SR).sin();
                [x, x]
            })
            .collect();
        scope.write(&block);
    }

    fn band_of(hz: f32) -> usize {
        ((hz / SPECTRUM_LOW).ln() / (SPECTRUM_HIGH / SPECTRUM_LOW).ln() * SPECTRUM_BANDS as f32) as usize
    }

    #[test]
    fn the_ring_returns_the_newest_frames_in_order() {
        let s = Scope::new();
        let frames: Vec<Frame> = (0..SCOPE_FRAMES + 100).map(|i| [i as f32, -(i as f32)]).collect();
        s.write(&frames);
        let mut out = Vec::new();
        s.latest(3, &mut out);
        let last = (SCOPE_FRAMES + 99) as f32;
        assert_eq!(out, vec![[last - 2.0, 2.0 - last], [last - 1.0, 1.0 - last], [last, -last]]);
    }

    #[test]
    fn a_tone_peaks_in_its_own_band() {
        let s = Scope::new();
        let mut a = Analyser::new();
        for hz in [100.0, 1000.0, 8000.0] {
            sine(&s, hz, 0.5, SCOPE_FRAMES);
            let mut sp = vec![0.0; SPECTRUM_BANDS];
            // The display falls slowly: give the previous tone time to go.
            for _ in 0..20 {
                sp = a.spectrum(&s, SR, 0.1);
            }
            let peak = (0..SPECTRUM_BANDS).max_by(|&x, &y| sp[x].total_cmp(&sp[y])).unwrap();
            assert!(peak.abs_diff(band_of(hz)) <= 1, "{hz} Hz peaked in band {peak}, expected {}", band_of(hz));
            // −6 dBFS at 1 kHz (no tilt there) reads 6 dB below the top.
            if hz == 1000.0 {
                let want = (SPECTRUM_RANGE_DB - 6.0) / SPECTRUM_RANGE_DB;
                assert!((sp[peak] - want).abs() < 0.03, "{} vs {want}", sp[peak]);
            }
            // Far away from the tone, the floor.
            let far = if peak > SPECTRUM_BANDS / 2 { 0 } else { SPECTRUM_BANDS - 1 };
            assert!(sp[far] < 0.2, "band {far}: {}", sp[far]);
        }
    }

    #[test]
    fn narrow_valleys_fill_but_peaks_keep_their_height() {
        let s = Scope::new();
        let mut a = Analyser::new();
        // Two tones a few bands apart: the dip between them fills, both peaks stay.
        let (f1, f2) = (1000.0, 1250.0);
        let block: Vec<Frame> = (0..SCOPE_FRAMES)
            .map(|i| {
                let t = i as f32 / SR;
                let x = 0.25 * (std::f32::consts::TAU * f1 * t).sin() + 0.25 * (std::f32::consts::TAU * f2 * t).sin();
                [x, x]
            })
            .collect();
        s.write(&block);
        let sp = a.spectrum(&s, SR, 0.0);
        let (b1, b2) = (band_of(f1), band_of(f2));
        assert!(b2 - b1 <= 4, "{b1} {b2}");
        let lower = sp[b1].min(sp[b2]);
        for b in b1..=b2 {
            assert!(sp[b] >= lower - VALLEY_FILL - 1e-4, "band {b}: {} under {lower}", sp[b]);
        }
        let want = (SPECTRUM_RANGE_DB - 12.0) / SPECTRUM_RANGE_DB;
        assert!((sp[b1] - want).abs() < 0.04, "{} vs {want}", sp[b1]);
    }

    #[test]
    fn the_spectrum_rises_at_once_and_falls_slowly() {
        let s = Scope::new();
        let mut a = Analyser::new();
        sine(&s, 1000.0, 0.5, SCOPE_FRAMES);
        let b = band_of(1000.0);
        let loud = a.spectrum(&s, SR, 0.016)[b];
        s.write(&vec![[0.0; 2]; SCOPE_FRAMES]);
        let after = a.spectrum(&s, SR, 0.1)[b];
        assert!((loud - after - SPECTRUM_FALL * 0.1).abs() < 1e-4, "{loud} → {after}");
    }

    #[test]
    fn a_steady_tone_stands_still_in_the_waveform() {
        let s = Scope::new();
        let mut a = Analyser::new();
        sine(&s, 440.0, 0.8, SCOPE_FRAMES);
        let first = a.waveform(&s);
        // A few blocks later (not a whole number of periods), the picture is the same.
        let more: Vec<Frame> = (SCOPE_FRAMES..SCOPE_FRAMES + 777)
            .map(|i| {
                let x = 0.8 * (std::f32::consts::TAU * 440.0 * i as f32 / SR).sin();
                [x, x]
            })
            .collect();
        s.write(&more);
        let second = a.waveform(&s);
        assert_eq!(first.len(), WAVE_POINTS);
        let diff = first.iter().zip(&second).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max);
        assert!(diff < 0.05, "moved by {diff}");
        assert!(first[0].abs() < 0.1 && first.iter().cloned().fold(0.0, f32::max) > 0.75);
    }

    #[test]
    fn stereo_is_left_right_pairs() {
        let s = Scope::new();
        let mut a = Analyser::new();
        s.write(&[[0.25, -0.5], [2.0, 0.0]]);
        let st = a.stereo(&s);
        assert_eq!(st.len(), 2 * STEREO_FRAMES);
        assert_eq!(&st[st.len() - 4..], &[0.25, -0.5, 1.0, 0.0]);
    }
}
