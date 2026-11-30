//! Loudness (ITU-R BS.1770 / EBU R128) and true peak, live on the audio thread: what the
//! `LoudnessMeter` block shows, what `AutoGain` steers by, what the `Limiter`'s true-peak mode
//! watches. Allocation-free after construction.
//!
//! - [`Loudness`]: K-weighting (a high shelf and a high-pass, the standard's two stages, for any
//!   sample rate), then the mean square in 100 ms blocks; **momentary** = the last 400 ms,
//!   **short-term** = the last 3 s, in LUFS (`−0.691 + 10·log10(Σ channels)`). No gating: that
//!   belongs to *integrated* loudness, which needs the whole programme.
//! - [`TruePeak`]: the signal 4× oversampled (a 48-tap windowed-sinc interpolator, as the
//!   standard's Annex 2 suggests 48; 64 here, flatter up to 16 kHz) and the largest absolute value, so a peak *between* two samples
//!   counts. It looks [`TRUE_PEAK_DELAY`] samples into the past (the interpolator needs a few
//!   samples on either side).

/// A biquad, direct form I, one per channel.
#[derive(Clone, Copy, Default)]
struct Bq {
    b: [f64; 3],
    a: [f64; 2],
    x: [[f64; 2]; 2],
    y: [[f64; 2]; 2],
}

impl Bq {
    #[inline]
    fn tick(&mut self, ch: usize, x: f64) -> f64 {
        let y = self.b[0] * x + self.b[1] * self.x[ch][0] + self.b[2] * self.x[ch][1] - self.a[0] * self.y[ch][0] - self.a[1] * self.y[ch][1];
        self.x[ch] = [x, self.x[ch][0]];
        self.y[ch] = [y, self.y[ch][0]];
        y
    }
}

/// The K-weighting filter's two stages at `sr` (the standard's 48 kHz coefficients re-derived
/// from their analog prototypes, as libebur128 does).
fn k_weighting(sr: f32) -> [Bq; 2] {
    let sr = sr as f64;
    // Stage 1: the head's high shelf (+4 dB above ~1.7 kHz).
    let (f0, g, q) = (1681.974_450_955_533, 3.999_843_853_973_347, 0.707_175_236_955_419_6);
    let k = (std::f64::consts::PI * f0 / sr).tan();
    let vh = 10f64.powf(g / 20.0);
    let vb = vh.powf(0.499_666_774_154_541_6);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Bq {
        b: [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0],
        a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
        ..Default::default()
    };
    // Stage 2: the RLB high-pass (~38 Hz).
    let (f0, q) = (38.135_470_876_024_44, 0.500_327_037_323_877_3);
    let k = (std::f64::consts::PI * f0 / sr).tan();
    let a0 = 1.0 + k / q + k * k;
    let hp = Bq { b: [1.0, -2.0, 1.0], a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0], ..Default::default() };
    [shelf, hp]
}

/// 100 ms blocks kept: 3 s, the short-term window.
const BLOCKS: usize = 30;
/// Below this, "silence" (the standard's absolute gate), LUFS.
pub const SILENCE_LUFS: f32 = -70.0;

/// LUFS from a mean square (summed over the channels).
fn lufs(ms: f64) -> f32 {
    if ms <= 0.0 { f32::NEG_INFINITY } else { (-0.691 + 10.0 * ms.log10()) as f32 }
}

pub struct Loudness {
    k: [Bq; 2],
    /// Samples per 100 ms block, and how many of the current one are in.
    block_len: usize,
    filled: usize,
    /// The current block's sum of squares (both channels).
    acc: f64,
    /// Finished blocks' mean squares (a ring), where the next goes, how many there are.
    blocks: [f64; BLOCKS],
    next: usize,
    count: usize,
}

impl Loudness {
    pub fn new(sr: f32) -> Self {
        Loudness {
            k: k_weighting(sr),
            block_len: ((sr * 0.1).round() as usize).max(1),
            filled: 0,
            acc: 0.0,
            blocks: [0.0; BLOCKS],
            next: 0,
            count: 0,
        }
    }

    /// One stereo frame.
    #[inline]
    pub fn push(&mut self, f: [f32; 2]) {
        for (ch, &x) in f.iter().enumerate() {
            let shelved = self.k[0].tick(ch, x as f64);
            let y = self.k[1].tick(ch, shelved);
            self.acc += y * y;
        }
        self.filled += 1;
        if self.filled == self.block_len {
            self.blocks[self.next] = self.acc / self.block_len as f64;
            self.next = (self.next + 1) % BLOCKS;
            self.count = (self.count + 1).min(BLOCKS);
            self.filled = 0;
            self.acc = 0.0;
        }
    }

    /// The mean over the last `n` blocks (fewer while it is filling up).
    fn over(&self, n: usize) -> f32 {
        let n = n.min(self.count);
        if n == 0 {
            return f32::NEG_INFINITY;
        }
        let sum: f64 = (1..=n).map(|k| self.blocks[(self.next + BLOCKS - k) % BLOCKS]).sum();
        lufs(sum / n as f64)
    }

    /// The last 400 ms, LUFS (−∞ before any block is done).
    pub fn momentary(&self) -> f32 {
        self.over(4)
    }

    /// The last 3 s, LUFS.
    pub fn short_term(&self) -> f32 {
        self.over(BLOCKS)
    }
}

/// Interpolator: 4 phases × 16 taps.
const TP_PHASES: usize = 4;
const TP_TAPS: usize = 16;
/// How many samples [`TruePeak::push`] looks back: the interpolator's centre.
pub const TRUE_PEAK_DELAY: usize = TP_TAPS / 2;

pub struct TruePeak {
    /// Per phase (1..3; phase 0 is the sample itself), the taps.
    h: [[f32; TP_TAPS]; TP_PHASES],
    /// The last `TP_TAPS` samples per channel (a ring) and where the newest is.
    hist: [[f32; TP_TAPS]; 2],
    pos: usize,
}

impl TruePeak {
    pub fn new() -> Self {
        // A windowed sinc (Blackman) for 4× interpolation, cut-off at the original Nyquist.
        // (48 taps read a 12 kHz crest ~0.35 dB low at 48 kHz; 64 stay within ~0.1 dB.)
        let len = TP_PHASES * TP_TAPS;
        let centre = (len as f64 - 1.0) / 2.0;
        let mut h = [[0.0f32; TP_TAPS]; TP_PHASES];
        for n in 0..len {
            let t = (n as f64 - centre) / TP_PHASES as f64;
            let sinc = if t.abs() < 1e-9 { 1.0 } else { (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t) };
            let w = 0.42 - 0.5 * (std::f64::consts::TAU * n as f64 / (len - 1) as f64).cos()
                + 0.08 * (2.0 * std::f64::consts::TAU * n as f64 / (len - 1) as f64).cos();
            h[n % TP_PHASES][n / TP_PHASES] = (sinc * w) as f32;
        }
        // Each phase passes DC at 1.
        for p in h.iter_mut() {
            let s: f32 = p.iter().sum();
            p.iter_mut().for_each(|c| *c /= s);
        }
        TruePeak { h, hist: [[0.0; TP_TAPS]; 2], pos: 0 }
    }

    /// One frame in; the true peak (both channels, absolute) around the sample
    /// [`TRUE_PEAK_DELAY`] frames back.
    #[inline]
    pub fn push(&mut self, f: [f32; 2]) -> f32 {
        self.pos = (self.pos + 1) % TP_TAPS;
        let mut peak = 0.0f32;
        for (ch, &x) in f.iter().enumerate() {
            self.hist[ch][self.pos] = x;
            for p in &self.h {
                // Oldest tap first: hist[pos+1] is the oldest sample.
                let mut y = 0.0;
                for (t, c) in p.iter().enumerate() {
                    y += c * self.hist[ch][(self.pos + 1 + t) % TP_TAPS];
                }
                peak = peak.max(y.abs());
            }
        }
        peak
    }
}

impl Default for TruePeak {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    fn sine(hz: f32, db: f32, secs: f32, phase: f32) -> Vec<[f32; 2]> {
        let a = 10f32.powf(db / 20.0);
        (0..(secs * SR) as usize)
            .map(|i| {
                let x = a * (std::f32::consts::TAU * hz * i as f32 / SR + phase).sin();
                [x, x]
            })
            .collect()
    }

    fn reference(x: &[[f32; 2]]) -> (f64, f64) {
        let mut e = ebur128::EbuR128::new(2, SR as u32, ebur128::Mode::S | ebur128::Mode::TRUE_PEAK).unwrap();
        let flat: Vec<f32> = x.iter().flat_map(|f| *f).collect();
        e.add_frames_f32(&flat).unwrap();
        (e.loudness_shortterm().unwrap(), e.true_peak(0).unwrap().max(e.true_peak(1).unwrap()))
    }

    #[test]
    fn short_term_loudness_matches_libebur128() {
        for (hz, db) in [(1000.0, -20.0), (100.0, -12.0), (6000.0, -30.0)] {
            let x = sine(hz, db, 4.0, 0.0);
            let mut l = Loudness::new(SR);
            x.iter().for_each(|f| l.push(*f));
            let (want, _) = reference(&x);
            assert!((l.short_term() as f64 - want).abs() < 0.1, "{hz} Hz: {} vs {want}", l.short_term());
        }
    }

    #[test]
    fn true_peak_sees_the_peak_between_samples() {
        // A quarter of the sample rate, phased so every sample misses the crest by 45°: the
        // samples read −3 dB, the true peak is the sine's 0 dB.
        let x = sine(SR / 4.0, -6.0, 0.2, std::f32::consts::FRAC_PI_4);
        let sample_peak = x.iter().fold(0.0f32, |m, f| m.max(f[0].abs()));
        let mut tp = TruePeak::new();
        let peak = x.iter().fold(0.0f32, |m, f| m.max(tp.push(*f)));
        let (_, want) = reference(&x);
        assert!(20.0 * sample_peak.log10() < -8.5, "the samples miss the crest");
        assert!((20.0 * peak.log10() - 20.0 * want.log10() as f32).abs() < 0.3, "{} vs {}", 20.0 * peak.log10(), 20.0 * want.log10());
    }
}
