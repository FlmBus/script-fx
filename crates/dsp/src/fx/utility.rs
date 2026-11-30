//! The elementary layer (`docs/research/blocks.md` §5): small, generic blocks that let a patch
//! build what there is no block for. The routing containers of that layer (`TransientSplit`,
//! `Feedback`) live in `lib.rs` with the other containers.

use patch::chain::BlockKind;

use super::{Args, Fx, Line, Rng};
use crate::{Ctx, Frame, P, db_to_gain};

/// Longest `DelayLine` time, ms.
pub(crate) const DELAY_LINE_MAX_MS: f32 = 50.0;

pub(super) fn build(kind: &BlockKind, a: &Args) -> Box<dyn Fx> {
    match kind {
        BlockKind::DelayLine { time } => {
            let max = a.samples(DELAY_LINE_MAX_MS) + 4;
            Box::new(DelayLine { time: a.p(time), lines: [Line::new(max), Line::new(max)], cur: f32::NAN })
        }
        BlockKind::Noise { level, color, follow } => Box::new(Noise {
            level: a.p(level),
            color: a.p(color),
            follow: a.p(follow),
            rng: [Rng::new(0x9e37_79b9), Rng::new(0x85eb_ca6b)],
            pink: [[0.0; 7]; 2],
            env: 0.0,
            gain: 0.0,
        }),
        _ => unreachable!(),
    }
}

/// `Noise`'s lowest level, dB: off (exactly silent), not just quiet.
pub const NOISE_OFF_DB: f32 = -90.0;
/// Uniform noise −1..1 → RMS 1.
const WHITE_RMS: f32 = 1.732_050_8;
/// The input level at which `follow` lets the noise be as loud as `level` (−6 dBFS peak).
const NOISE_FULL: f32 = 0.5;

/// Adds white or pink noise, each channel its own. `follow` mixes a steady level with one that
/// tracks the input's envelope (fast up, slow down), so hiss can breathe with the music as on
/// tape. The level glides per block, so automating it doesn't click.
struct Noise {
    level: P,
    color: P,
    follow: P,
    rng: [Rng; 2],
    /// Paul Kellet's pink filter state, per channel.
    pink: [[f32; 7]; 2],
    /// The input's envelope (peak, both channels).
    env: f32,
    /// The noise gain at the end of the last block.
    gain: f32,
}

impl Fx for Noise {
    fn process(&mut self, frames: &mut [Frame], ctx: &Ctx) {
        let db = self.level.update(ctx);
        let target = if db <= NOISE_OFF_DB { 0.0 } else { db_to_gain(db) };
        let pink = self.color.update(ctx) > 0.5;
        let follow = (self.follow.update(ctx) / 100.0).clamp(0.0, 1.0);
        if target == 0.0 && self.gain == 0.0 {
            return;
        }
        let attack = 1.0 - (-1.0 / (0.005 * ctx.sr)).exp();
        let release = 1.0 - (-1.0 / (0.2 * ctx.sr)).exp();
        let step = (target - self.gain) / frames.len() as f32;
        for f in frames.iter_mut() {
            let peak = f[0].abs().max(f[1].abs());
            self.env += (peak - self.env) * if peak > self.env { attack } else { release };
            self.gain += step;
            let g = self.gain * ((1.0 - follow) + follow * (self.env / NOISE_FULL).min(1.0));
            for (ch, x) in f.iter_mut().enumerate() {
                // Uniform −1..1 has an RMS of 1/√3: scaled to 1, so `level` is the noise's RMS.
                let w = self.rng[ch].bipolar() * WHITE_RMS;
                let n = if pink { pink_sample(&mut self.pink[ch], w) } else { w };
                *x += g * n;
            }
        }
        self.gain = target;
    }
}

/// White in, pink out (−3 dB/octave) at the same RMS (measured: `noise_is_at_its_level…`): Paul
/// Kellet's refined filter.
fn pink_sample(b: &mut [f32; 7], white: f32) -> f32 {
    b[0] = 0.99886 * b[0] + white * 0.0555179;
    b[1] = 0.99332 * b[1] + white * 0.0750759;
    b[2] = 0.96900 * b[2] + white * 0.1538520;
    b[3] = 0.86650 * b[3] + white * 0.3104856;
    b[4] = 0.55000 * b[4] + white * 0.5329522;
    b[5] = -0.7616 * b[5] - white * 0.0168980;
    let out = b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + white * 0.5362;
    b[6] = white * 0.115926;
    out * 0.321
}

/// Both channels delayed by `time`, cubic-interpolated; the time glides per sample, so a
/// modulated time bends the pitch smoothly (vibrato) instead of stepping.
struct DelayLine {
    time: P,
    lines: [Line; 2],
    /// Current delay, samples.
    cur: f32,
}

impl Fx for DelayLine {
    fn process(&mut self, frames: &mut [Frame], ctx: &Ctx) {
        let target = self.time.update(ctx).clamp(0.0, DELAY_LINE_MAX_MS) * 0.001 * ctx.sr;
        if self.cur.is_nan() {
            self.cur = target;
        }
        let step = (target - self.cur) / frames.len() as f32;
        for f in frames {
            self.cur += step;
            // A knob's value comes back from its normalized form a hair off (1 ms = 47.99997
            // samples): within a thousandth of a sample, take the whole one, so a fixed time
            // aligns bit-exactly.
            let whole = self.cur.round();
            let d = if (self.cur - whole).abs() < 1e-3 { whole } else { self.cur };
            for (x, line) in f.iter_mut().zip(&mut self.lines) {
                line.push(*x);
                *x = line.tap_cubic(d);
            }
        }
    }
}
