//! The elementary layer (`docs/research/blocks.md` §5): small, generic blocks that let a patch
//! build what there is no block for. The routing containers of that layer (`TransientSplit`,
//! `Feedback`) live in `lib.rs` with the other containers.

use patch::chain::BlockKind;

use super::{Args, Fx, Line};
use crate::{Ctx, Frame, P};

/// Longest `DelayLine` time, ms.
pub(crate) const DELAY_LINE_MAX_MS: f32 = 50.0;

pub(super) fn build(kind: &BlockKind, a: &Args) -> Box<dyn Fx> {
    match kind {
        BlockKind::DelayLine { time } => {
            let max = a.samples(DELAY_LINE_MAX_MS) + 4;
            Box::new(DelayLine { time: a.p(time), lines: [Line::new(max), Line::new(max)], cur: f32::NAN })
        }
        _ => unreachable!(),
    }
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
