//! The displays that need the audio (`docs/research/block-displays.md` §1, step 3): drawn from
//! the open block's tap (`dsp::taps`: its input and output in 5 ms buckets, its output as L/R
//! pairs), on fixed axes like the rest.
//!
//! - **Gain**: the last 2 s scrolling, the output as bars (ink), the input as an outline (grey);
//!   dashed at full scale, so it shows at a glance whether the gain pushes peaks to the top.
//! - **Width**: a vectorscope of the output (a vertical line is mono, wider clouds are wider),
//!   with the L/R correlation.
//! - **DC block**: the input's waveform (grey) and the output's (ink) with their offsets.
//! - **Transient split**: the hits as they come, the attack part in ink over the whole (grey).
//! - **Feedback**: the loop's routing; below, what comes out (ink) over what goes in (grey).
//!
//! Without signal the split and the loop fall back to their pictures from the knobs.

use patch::chain::{BlockKind, ParamRef};
use patch::{TapBucket, TapData};

use super::params::{self, ink, inner, xtick, ytick};
use super::super::theme;
use super::{Plot, curve, dashed, faint, grid, label, muted, polyline, zero};
use nice_plug_iced::iced::{
    Point, Size,
    alignment,
    widget::canvas::{Frame, Path, Stroke},
};

/// How far back the scrolling displays look, seconds.
const SPAN_S: f32 = 2.0;
/// Quieter than this, the tap carries no signal (the host is stopped).
const SILENT: f32 = 1e-4;

/// Is this block's display live?
pub(super) fn draws(kind: &BlockKind) -> bool {
    matches!(kind, BlockKind::Gain { .. } | BlockKind::Width { .. } | BlockKind::DcBlock | BlockKind::TransientSplit { .. } | BlockKind::Feedback { .. })
}

/// The caption of the blocks only this module draws (the rest come from `params`).
pub(super) fn caption(kind: &BlockKind, show: &dyn Fn(&ParamRef) -> String, tap: &TapData) -> Option<String> {
    Some(match kind {
        BlockKind::Gain { db } => show(db),
        BlockKind::Width { width } => format!("width {}", show(width)),
        BlockKind::DcBlock => {
            let (input, _) = offsets(tap);
            format!("5 Hz high-pass · input offset {}", signed(input))
        }
        _ => return None,
    })
}

pub(super) fn draw(f: &mut Frame, plot: Plot, kind: &BlockKind, v: &dyn Fn(&ParamRef) -> f32, tap: &TapData) {
    let heard = tap.buckets.iter().rev().take(bucket_count(tap)).any(|b| b.in_peak.max(b.out_peak) > SILENT);
    match kind {
        BlockKind::Gain { .. } => waveform(f, plot, tap),
        BlockKind::Width { .. } => vectorscope(f, plot, &tap.pairs),
        BlockKind::DcBlock => dc(f, plot, tap),
        BlockKind::TransientSplit { sensitivity, length, attack, sustain, .. } => {
            if heard {
                params::split_legend(f, inner(plot), attack, sustain);
                split(f, Plot { y: plot.y + params::LEGEND_H, h: plot.h - params::LEGEND_H, ..plot }, tap);
            } else {
                params::transient_split(f, plot, v(sensitivity), v(length), attack, sustain);
            }
        }
        BlockKind::Feedback { amount, delay, chain } => {
            let below = params::feedback_routing(f, plot, v(amount) / 100.0, v(delay), chain);
            if heard {
                waveform(f, Plot { x: below.x - 28.0, w: below.w + 28.0, h: below.h + 13.0, ..below }, tap);
            } else {
                params::feedback_repeats(f, below, v(amount) / 100.0, v(delay));
            }
        }
        _ => {}
    }
}

/// How many buckets [`SPAN_S`] is.
fn bucket_count(tap: &TapData) -> usize {
    (SPAN_S * 1000.0 / tap.bucket_ms.max(0.1)).round() as usize
}

/// The columns of a scrolling display, newest on the right: each column's x and its buckets
/// (empty where the tap doesn't reach back that far yet).
fn columns(p: Plot, tap: &TapData, width: f32) -> Vec<(f32, &[TapBucket])> {
    let span = bucket_count(tap);
    let n = (p.w / width).floor().max(1.0) as usize;
    let len = tap.buckets.len();
    (0..n)
        .map(|c| {
            // Ages (buckets back from the newest) this column covers.
            let (old, new) = (span * (n - c) / n, span * (n - c - 1) / n);
            let (a, b) = (len.saturating_sub(old), len.saturating_sub(new));
            (p.x + c as f32 * p.w / n as f32, &tap.buckets[a..b])
        })
        .collect()
}

/// The time axis under a scrolling display: −2 s … now.
fn time_ticks(f: &mut Frame, p: Plot) {
    xtick(f, p, 0.0, "-2 s");
    xtick(f, p, 0.5, "-1 s");
    label(f, "now", Point::new(p.x + p.w, p.y + p.h + 3.0), alignment::Horizontal::Right, faint());
}

/// Output bars (ink) and the input's outline (grey), symmetric around the centre, full scale
/// dashed.
fn waveform(f: &mut Frame, plot: Plot, tap: &TapData) {
    let p = inner(plot);
    let mid = p.y + p.h / 2.0;
    let amp = p.h / 2.0 - 2.0;
    // Short (under the loop's routing): full scale only.
    let ticks: &[(f32, &str)] = if p.h < 80.0 { &[(1.0, "0"), (0.0, "0")] } else { &[(1.0, "0"), (0.75, "-6"), (0.25, "-6"), (0.0, "0")] };
    for (t, s) in ticks {
        ytick(f, p, *t, s);
    }
    if p.h >= 80.0 {
        params::unit(f, p, "dB");
    }
    time_ticks(f, p);
    f.stroke(&Path::line(Point::new(p.x, mid), Point::new(p.x + p.w, mid)), zero());
    for y in [mid - amp, mid + amp] {
        f.stroke(&Path::line(Point::new(p.x, y), Point::new(p.x + p.w, y)), dashed(muted()));
    }
    let cols = columns(p, tap, 3.0);
    let bars = Path::new(|b| {
        for (x, bs) in &cols {
            let peak = bs.iter().fold(0.0f32, |m, b| m.max(b.out_peak)).min(1.06);
            if peak > 0.0 {
                b.rectangle(Point::new(*x, mid - peak * amp), Size::new(1.8, 2.0 * peak * amp));
            }
        }
    });
    f.fill(&bars, ink(0.85));
    let outline = |sign: f32| {
        Path::new(|b| polyline(b, cols.iter().filter(|(_, bs)| !bs.is_empty()).map(|(x, bs)| {
            let peak = bs.iter().fold(0.0f32, |m, b| m.max(b.in_peak)).min(1.06);
            Point::new(*x + 0.9, mid - sign * peak * amp)
        })))
    };
    for sign in [1.0, -1.0] {
        let line = outline(sign);
        f.stroke(&line, Stroke::default().with_color(theme::c().frame_raised).with_width(3.0));
        f.stroke(&line, Stroke::default().with_color(muted()).with_width(1.2));
    }
}

/// The output's L/R pairs on a half circle: mid up, sides out (left to the left); scaled to the
/// loudest pair, so the shape reads at any level. Below: the correlation.
fn vectorscope(f: &mut Frame, plot: Plot, pairs: &[[f32; 2]]) {
    let r = (plot.h - 22.0).min(plot.w / 2.0 - 30.0).max(20.0);
    let c = Point::new(plot.x + plot.w / 2.0, plot.y + plot.h - 12.0);
    let rim = Stroke::default().with_color(ink(0.16)).with_width(1.2);
    f.stroke(&Path::new(|b| b.arc(nice_plug_iced::iced::widget::canvas::path::Arc {
        center: c,
        radius: r,
        start_angle: nice_plug_iced::iced::Radians(std::f32::consts::PI),
        end_angle: nice_plug_iced::iced::Radians(2.0 * std::f32::consts::PI),
    })), rim);
    let d = std::f32::consts::FRAC_1_SQRT_2;
    for (dx, dy, s, al) in [(0.0, -1.0, "M", alignment::Horizontal::Center), (-d, -d, "L", alignment::Horizontal::Right), (d, -d, "R", alignment::Horizontal::Left)] {
        f.stroke(&Path::line(c, Point::new(c.x + dx * r, c.y + dy * r)), grid());
        label(f, s, Point::new(c.x + dx * (r + 6.0), c.y + dy * (r + 6.0) - 6.0), al, faint());
    }
    f.stroke(&Path::line(Point::new(c.x - r, c.y), Point::new(c.x + r, c.y)), zero());
    // Mid up, side across; a point below the line is the same direction mirrored.
    let ms: Vec<(f32, f32)> = pairs.iter().map(|[l, r]| ((l + r) * d, (r - l) * d)).collect();
    let loudest = ms.iter().fold(0.0f32, |m, (a, b)| m.max(a.hypot(*b)));
    if loudest > SILENT {
        let dots = Path::new(|b| {
            for (m, s) in &ms {
                let (m, s) = if *m < 0.0 { (-m, -s) } else { (*m, *s) };
                let k = 0.92 * r / loudest;
                b.rectangle(Point::new(c.x + s * k - 0.75, c.y - m * k - 0.75), Size::new(1.5, 1.5));
            }
        });
        f.fill(&dots, ink(0.45));
        // Correlation: +1 mono, 0 unrelated, −1 out of phase.
        let (lr, ll, rr) = pairs.iter().fold((0.0f32, 0.0f32, 0.0f32), |(a, b, c), [l, r]| (a + l * r, b + l * l, c + r * r));
        let corr = lr / (ll * rr).sqrt().max(1e-12);
        label(f, &format!("correlation {}", signed2(corr)), Point::new(plot.x + 4.0, plot.y + plot.h - 12.0), alignment::Horizontal::Left, muted());
    } else {
        label(f, "no signal", Point::new(c.x, c.y - r / 2.0), alignment::Horizontal::Center, faint());
    }
}

/// The input's and the output's mean over the span (their DC offsets).
fn offsets(tap: &TapData) -> (f32, f32) {
    let bs: Vec<&TapBucket> = tap.buckets.iter().rev().take(bucket_count(tap)).collect();
    if bs.is_empty() {
        return (0.0, 0.0);
    }
    let n = bs.len() as f32;
    let input = bs.iter().map(|b| b.in_mean).sum::<f32>() / n;
    // The output's mean isn't recorded; its band's middle, averaged, is close enough for a label.
    let output = bs.iter().map(|b| 0.5 * (b.out_lo + b.out_hi)).sum::<f32>() / n;
    (input, output)
}

/// The input's waveform (a grey band) and the output's (ink outline), on −1…1, the centre
/// dashed; the input's offset marked.
fn dc(f: &mut Frame, plot: Plot, tap: &TapData) {
    let p = inner(plot);
    let y = |v: f32| p.y + p.h * (0.5 - 0.5 * v.clamp(-1.0, 1.0));
    for (t, s) in [(1.0, "+1"), (0.5, "0"), (0.0, "-1")] {
        ytick(f, p, t, s);
    }
    time_ticks(f, p);
    f.stroke(&Path::line(Point::new(p.x, y(0.0)), Point::new(p.x + p.w, y(0.0))), dashed(muted()));
    let cols: Vec<_> = columns(p, tap, 2.0).into_iter().filter(|(_, bs)| !bs.is_empty()).collect();
    let band = |lo: fn(&TapBucket) -> f32, hi: fn(&TapBucket) -> f32| {
        let top: Vec<Point> = cols.iter().map(|(x, bs)| Point::new(*x, y(bs.iter().map(hi).fold(f32::MIN, f32::max)))).collect();
        let bottom: Vec<Point> = cols.iter().map(|(x, bs)| Point::new(*x, y(bs.iter().map(lo).fold(f32::MAX, f32::min)))).collect();
        (top, bottom)
    };
    let (it, ib) = band(|b| b.in_lo, |b| b.in_hi);
    if it.len() > 1 {
        let area = Path::new(|b| {
            polyline(b, it.iter().copied());
            ib.iter().rev().for_each(|pt| b.line_to(*pt));
            b.close();
        });
        f.fill(&area, ink(0.12));
    }
    let (ot, ob) = band(|b| b.out_lo, |b| b.out_hi);
    for line in [ot, ob] {
        f.stroke(&Path::new(|b| polyline(b, line.into_iter())), curve().with_width(1.3));
    }
    let (input, _) = offsets(tap);
    if input.abs() > 0.001 {
        f.stroke(&Path::line(Point::new(p.x, y(input)), Point::new(p.x + p.w, y(input))), dashed(faint()));
        label(f, &format!("in {}", signed(input)), Point::new(p.x + p.w, y(input) - 13.0), alignment::Horizontal::Right, muted());
    }
}

/// The hits as they come: each column's peak (grey) with its attack part (ink), from the bottom.
fn split(f: &mut Frame, plot: Plot, tap: &TapData) {
    let p = Plot { h: plot.h - 13.0, ..plot };
    time_ticks(f, p);
    let base = p.y + p.h;
    let h = p.h - 4.0;
    let cols = columns(p, tap, 3.0);
    let whole = Path::new(|b| {
        for (x, bs) in &cols {
            let peak = bs.iter().fold(0.0f32, |m, b| m.max(b.in_peak)).min(1.0);
            b.rectangle(Point::new(*x, base - peak * h), Size::new(1.8, peak * h));
        }
    });
    f.fill(&whole, ink(0.28));
    let attack = Path::new(|b| {
        for (x, bs) in &cols {
            let peak = bs.iter().fold(0.0f32, |m, b| m.max(b.extra)).min(1.0);
            b.rectangle(Point::new(*x, base - peak * h), Size::new(1.8, peak * h));
        }
    });
    f.fill(&attack, theme::c().frame_ink);
}

fn signed(v: f32) -> String {
    format!("{}{:.3}", if v >= 0.0 { "+" } else { "−" }, v.abs())
}

fn signed2(v: f32) -> String {
    format!("{}{:.2}", if v >= 0.0 { "+" } else { "−" }, v.abs())
}
