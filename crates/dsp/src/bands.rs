//! Watches the signal in four bands for patch surfaces: each band's level, and a **hit** pulse
//! when the band jumps (a kick in the lows, a snare or a clap in the high mids). It only listens:
//! nothing here touches the audio. Runs on the audio thread, allocation-free; the surface reads
//! the values once per frame, so a hit is a pulse that jumps to its strength and fades over
//! [`HIT_FADE_MS`]: a hit between two frames is still seen.
//!
//! Detection: per band a fast and a slow peak follower. A hit is the fast one rising
//! [`HIT_DB`] above the slow one (the band got louder much faster than it was), above
//! [`FLOOR`] and within [`OF_LOUDEST_DB`] of the loudest band; it re-arms once the two are back within [`REARM_DB`] and [`HOLDOFF_MS`] passed.

use crate::{Biquad, EqShape, Frame};

/// The bands' names, in order (`Meters.LOW` … in Luau).
pub const BANDS: [&str; 4] = ["low", "low_mid", "high_mid", "high"];
/// The crossovers between them, Hz.
pub const CROSSOVERS: [f32; 3] = [150.0, 1000.0, 5000.0];

const LEVEL_RELEASE_MS: f32 = 300.0;
const FAST_ATTACK_MS: f32 = 0.5;
/// Per band: long enough to ride over a cycle of the band's lowest frequency.
const FAST_RELEASE_MS: [f32; 4] = [45.0, 20.0, 12.0, 10.0];
const SLOW_ATTACK_MS: f32 = 80.0;
const SLOW_RELEASE_MS: f32 = 400.0;
pub const HIT_DB: f32 = 6.0;
pub const REARM_DB: f32 = 2.0;
pub const HOLDOFF_MS: f32 = 60.0;
pub const HIT_FADE_MS: f32 = 180.0;
/// −50 dBFS: quieter jumps don't count.
pub const FLOOR: f32 = 0.003;
/// A band more than this far below the loudest band right now doesn't hit.
pub const OF_LOUDEST_DB: f32 = 24.0;
/// How long after the jump a hit is confirmed (and shows).
pub const CONFIRM_MS: f32 = 10.0;

pub struct BandWatch {
    filters: [[Biquad; 2]; 4],
    level: [f32; 4],
    fast: [f32; 4],
    slow: [f32; 4],
    hit: [f32; 4],
    armed: [bool; 4],
    since_hit: [u32; 4],
    /// A jump waiting for its confirmation: samples left, strength, the band's peak since.
    pending: [Option<(u32, f32, f32)>; 4],
    coeffs: Coeffs,
}

#[derive(Default)]
struct Coeffs {
    level_rel: f32,
    fast_att: f32,
    fast_rel: [f32; 4],
    slow_att: f32,
    slow_rel: f32,
    hit_fade: f32,
    holdoff: u32,
    confirm: u32,
}

fn one_pole(ms: f32, sr: f32) -> f32 {
    (-1.0 / (ms * 0.001 * sr).max(1.0)).exp()
}

impl BandWatch {
    pub fn new(sr: f32) -> Self {
        let mut w = Self {
            filters: [[Biquad::default(); 2]; 4],
            level: [0.0; 4],
            fast: [0.0; 4],
            slow: [0.0; 4],
            hit: [0.0; 4],
            armed: [true; 4],
            since_hit: [u32::MAX; 4],
            pending: [None; 4],
            coeffs: Coeffs::default(),
        };
        w.set_sample_rate(sr);
        w
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let q = std::f32::consts::FRAC_1_SQRT_2;
        let [a, b, c] = CROSSOVERS;
        // low: two low-passes; the middle bands: a high-pass then a low-pass; high: two high-passes
        let shapes = [
            [(EqShape::LowPass, a), (EqShape::LowPass, a)],
            [(EqShape::HighPass, a), (EqShape::LowPass, b)],
            [(EqShape::HighPass, b), (EqShape::LowPass, c)],
            [(EqShape::HighPass, c), (EqShape::HighPass, c)],
        ];
        for (band, s) in self.filters.iter_mut().zip(shapes) {
            for (f, (shape, freq)) in band.iter_mut().zip(s) {
                f.set(shape, freq, q, 0.0, sr);
                f.clear();
            }
        }
        self.coeffs = Coeffs {
            level_rel: one_pole(LEVEL_RELEASE_MS, sr),
            fast_att: one_pole(FAST_ATTACK_MS, sr),
            fast_rel: FAST_RELEASE_MS.map(|ms| one_pole(ms, sr)),
            slow_att: one_pole(SLOW_ATTACK_MS, sr),
            slow_rel: one_pole(SLOW_RELEASE_MS, sr),
            hit_fade: one_pole(HIT_FADE_MS, sr),
            holdoff: (HOLDOFF_MS * 0.001 * sr) as u32,
            confirm: (CONFIRM_MS * 0.001 * sr) as u32,
        };
    }

    pub fn process(&mut self, frames: &[Frame]) {
        let c = std::mem::take(&mut self.coeffs);
        for f in frames {
            let x = 0.5 * (f[0] + f[1]);
            for b in 0..4 {
                let z = self.filters[b][0].tick(x, 0);
                let y = self.filters[b][1].tick(z, 0).abs();
                self.level[b] = if y > self.level[b] { y } else { self.level[b] * c.level_rel };
                let follow = |env: f32, att: f32, rel: f32| if y > env { y + (env - y) * att } else { env * rel };
                self.fast[b] = follow(self.fast[b], c.fast_att, c.fast_rel[b]);
                self.slow[b] = follow(self.slow[b], c.slow_att, c.slow_rel);
            }
            // A jump becomes a hit CONFIRM_MS later, if the band still matters then: its loudest
            // moment in that window within OF_LOUDEST_DB of the loudest band. At a kick's first
            // millisecond the lows haven't risen yet and its attack is all mids.
            let loudest = self.fast.iter().fold(0.0f32, |m, v| m.max(*v));
            for b in 0..4 {
                self.hit[b] *= c.hit_fade;
                self.since_hit[b] = self.since_hit[b].saturating_add(1);
                let (fast, slow) = (self.fast[b], self.slow[b].max(FLOOR * 0.1));
                if let Some((left, strength, peak)) = &mut self.pending[b] {
                    *peak = peak.max(fast);
                    *left -= 1;
                    if *left == 0 {
                        if *peak > loudest * db(-OF_LOUDEST_DB) {
                            self.hit[b] = self.hit[b].max(*strength);
                        }
                        self.pending[b] = None;
                    }
                } else if self.armed[b] {
                    if fast > FLOOR && fast > slow * db(HIT_DB) && self.since_hit[b] > c.holdoff {
                        // 6 dB jump = a soft hit (0.5), 18 dB and more = full strength
                        let strength = (0.5 + (gain_db(fast / slow) - HIT_DB) / 24.0).clamp(0.5, 1.0);
                        self.pending[b] = Some((c.confirm.max(1), strength, fast));
                        self.armed[b] = false;
                        self.since_hit[b] = 0;
                    }
                } else if fast < slow * db(REARM_DB) {
                    self.armed[b] = true;
                }
            }
        }
        for v in self.level.iter_mut().chain(self.fast.iter_mut()).chain(self.slow.iter_mut()).chain(self.hit.iter_mut()) {
            if *v < 1e-9 {
                *v = 0.0; // no denormals in silence
            }
        }
        self.coeffs = c;
    }

    /// Each band's peak level (linear, falls back over 300 ms like the in/out meters).
    pub fn levels(&self) -> [f32; 4] {
        self.level
    }

    /// Each band's hit pulse, 0..1: jumps to the hit's strength (0.5..1), fades over 180 ms.
    pub fn hits(&self) -> [f32; 4] {
        self.hit
    }
}

fn db(d: f32) -> f32 {
    10f32.powf(d / 20.0)
}

fn gain_db(g: f32) -> f32 {
    20.0 * g.max(1e-9).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    /// A decaying sine burst at `freq` (a crude kick or snare), `at` seconds in, faded in over 2 ms
    /// (an instant start is a click, which rightly hits the upper bands too).
    fn burst(out: &mut [Frame], at: f32, freq: f32, amp: f32, decay_ms: f32) {
        let start = (at * SR) as usize;
        for (i, f) in out[start..].iter_mut().enumerate() {
            let t = i as f32 / SR;
            let fade_in = 0.5 - 0.5 * (std::f32::consts::PI * (t / 0.002).min(1.0)).cos(); // 2 ms, smooth: no click
            let v = amp * fade_in * (-t * 1000.0 / decay_ms).exp() * (std::f32::consts::TAU * freq * t).sin();
            f[0] += v;
            f[1] += v;
        }
    }

    /// The hit pulses after running `signal`: the largest value each band reached.
    fn peak_hits(signal: &[Frame]) -> [f32; 4] {
        let mut w = BandWatch::new(SR);
        let mut peak = [0.0f32; 4];
        for chunk in signal.chunks(64) {
            w.process(chunk);
            for (p, h) in peak.iter_mut().zip(w.hits()) {
                *p = p.max(h);
            }
        }
        peak
    }

    #[test]
    fn a_kick_hits_the_lows_only() {
        let mut s = vec![[0.0; 2]; (SR * 0.6) as usize];
        burst(&mut s, 0.1, 55.0, 0.8, 120.0);
        let h = peak_hits(&s);
        assert!(h[0] >= 0.5, "low {h:?}");
        assert!(h[2] < 0.5 && h[3] < 0.5, "high mid / high stay quiet {h:?}");
    }

    #[test]
    fn a_snare_like_burst_hits_the_high_mids() {
        let mut s = vec![[0.0; 2]; (SR * 0.6) as usize];
        burst(&mut s, 0.1, 2500.0, 0.5, 60.0);
        let h = peak_hits(&s);
        assert!(h[2] >= 0.5, "high mid {h:?}");
        assert!(h[0] < 0.5, "low stays quiet {h:?}");
    }

    #[test]
    fn a_steady_tone_is_no_hit_after_its_start() {
        let mut s = vec![[0.0; 2]; (SR * 2.0) as usize];
        for (i, f) in s.iter_mut().enumerate() {
            let v = 0.5 * (std::f32::consts::TAU * 80.0 * i as f32 / SR).sin();
            *f = [v, v];
        }
        let mut w = BandWatch::new(SR);
        let mut late = 0.0f32;
        for (n, chunk) in s.chunks(64).enumerate() {
            w.process(chunk);
            if n * 64 > (SR * 0.8) as usize {
                late = late.max(w.hits()[0]);
            }
        }
        assert!(late < 0.05, "a held note keeps no pulse alive: {late}");
        assert!(gain_db(w.levels()[0]) > -8.0, "but its level shows: {}", w.levels()[0]);
    }

    #[test]
    fn repeated_hits_each_pulse() {
        let mut s = vec![[0.0; 2]; (SR * 2.0) as usize];
        for k in 0..4 {
            burst(&mut s, 0.1 + k as f32 * 0.5, 55.0, 0.8, 90.0); // four on the floor at 120 BPM
        }
        let mut w = BandWatch::new(SR);
        let (mut count, mut prev) = (0, 0.0);
        for chunk in s.chunks(64) {
            w.process(chunk);
            let h = w.hits()[0];
            if h > prev + 0.3 {
                count += 1;
            }
            prev = h;
        }
        assert_eq!(count, 4);
    }

    #[test]
    fn silence_is_quiet() {
        let s = vec![[0.0; 2]; 4800];
        assert_eq!(peak_hits(&s), [0.0; 4]);
    }
}
