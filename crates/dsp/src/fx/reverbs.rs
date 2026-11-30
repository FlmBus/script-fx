//! The Reverb block's other algorithms (`algorithm = "Plate" | "Spring"`; "Room" is the FDN in
//! `space.rs`). Each is an engine: mono in (the block's pre-delayed input), stereo out, the
//! block's settings once per block ([`Engine::set`]).
//!
//! - [`Plate`]: Jon Dattorro's plate ("Effect Design, Part 1", JAES 1997): input diffusion, then a
//!   figure-eight "tank" of two halves (a modulated all-pass, a delay, damping, an all-pass, a
//!   delay), each feeding the other; the output is a sum of taps inside the tank. Dense from the
//!   first milliseconds, bright and smooth: what a steel plate does.
//! - [`Spring`]: two springs (left, right), each a loop of a dispersive all-pass cascade and a
//!   delay. The cascade's all-passes are *stretched* (`z^-K` instead of `z^-1`), so the higher a
//!   frequency, the longer it takes (up to the spring's cut-off, ~4.3 kHz): every pass through the
//!   loop arrives as a chirp, the "boing" (Välimäki, Parker, Abel: "Parametric spring reverberation
//!   effect", JAES 2010, much simplified).
//!
//! Like everything on the audio thread: buffers sized in the constructors, nothing allocated in
//! `frame`.

use super::{Lfo, Line};

/// What the Reverb block hands an engine once per block.
#[derive(Clone, Copy)]
pub(crate) struct Settings {
    /// 0..1 (the block's `size` %).
    pub size: f32,
    /// RT60, seconds.
    pub rt60: f32,
    /// 0..0.85: how much the highs lose per pass.
    pub damp: f32,
    /// Freeze: no decay (the block feeds no input then).
    pub frozen: bool,
}

pub(crate) trait Engine: Send {
    fn set(&mut self, s: Settings, sr: f32);
    /// One sample: mono in, left and right out.
    fn frame(&mut self, x: f32) -> (f32, f32);
}

/// −60 dB after `rt60` seconds: the gain for one pass of `samples` samples.
fn pass_gain(samples: f32, sr: f32, s: Settings) -> f32 {
    if s.frozen { 1.0 } else { 10f32.powf(-3.0 * samples / sr / s.rt60.max(0.05)) }
}

/// A Schroeder all-pass with a fractional, movable delay (`w = x + g·w[n−d]`, `y = w[n−d] − g·w`).
struct Ap {
    line: Line,
    g: f32,
}

impl Ap {
    fn new(max: usize, g: f32) -> Self {
        Ap { line: Line::new(max + 2), g }
    }
    #[inline]
    fn tick(&mut self, x: f32, d: f32) -> f32 {
        let delayed = self.line.tap((d - 1.0).max(0.0));
        let w = x + self.g * delayed;
        self.line.push(w);
        delayed - self.g * w
    }
    /// The all-pass's inside, `ago` samples back (Dattorro's output taps read these).
    #[inline]
    fn inside(&self, ago: f32) -> f32 {
        self.line.tap(ago)
    }
}

// ---------------------------------------------------------------- plate

/// Dattorro's lengths are given at 29761 Hz.
const DATTORRO_SR: f32 = 29_761.0;
/// Input diffusers: length, coefficient.
const PLATE_INPUT: [(f32, f32); 4] = [(142.0, 0.75), (107.0, 0.75), (379.0, 0.625), (277.0, 0.625)];
/// Per tank half (left, right): modulated all-pass, delay, all-pass, delay.
const PLATE_TANK: [[f32; 4]; 2] = [[672.0, 4453.0, 1800.0, 3720.0], [908.0, 4217.0, 2656.0, 3163.0]];
/// The modulated all-passes' swing (samples at 29761 Hz) and rate.
const PLATE_EXCURSION: f32 = 16.0;
const PLATE_MOD_HZ: f32 = 0.9;
/// Output taps (Dattorro's table): which node, where, sign. Nodes: 0 left delay 1, 1 left
/// all-pass 2, 2 left delay 2, 3 right delay 1, 4 right all-pass 2, 5 right delay 2.
const PLATE_LEFT_TAPS: [(usize, f32, f32); 7] =
    [(3, 266.0, 1.0), (3, 2974.0, 1.0), (4, 1913.0, -1.0), (5, 1996.0, 1.0), (0, 1990.0, -1.0), (1, 187.0, -1.0), (2, 1066.0, -1.0)];
const PLATE_RIGHT_TAPS: [(usize, f32, f32); 7] =
    [(0, 353.0, 1.0), (0, 3627.0, 1.0), (1, 1228.0, -1.0), (2, 2673.0, 1.0), (3, 2111.0, -1.0), (4, 335.0, -1.0), (5, 121.0, -1.0)];
/// Size 0 → the tank at this fraction of Dattorro's lengths; size 1 → all of them.
const PLATE_SMALLEST: f32 = 0.35;

pub(crate) struct Plate {
    /// Our rate over Dattorro's.
    k: f32,
    input: [Ap; 4],
    mod_ap: [Ap; 2],
    delay1: [Line; 2],
    ap2: [Ap; 2],
    delay2: [Line; 2],
    damp_state: [f32; 2],
    /// Each half's end, fed to the other half on the next sample.
    end: [f32; 2],
    lfo: Lfo,
    /// Tank lengths now (samples) and the gains after each delay.
    len: [[f32; 4]; 2],
    gain: [[f32; 2]; 2],
    damp: f32,
    scale: f32,
}

impl Plate {
    pub fn new(sr: f32) -> Self {
        let k = sr / DATTORRO_SR;
        let n = |len: f32| (len * k).ceil() as usize + 4;
        Plate {
            k,
            input: PLATE_INPUT.map(|(len, g)| Ap::new(n(len), g)),
            mod_ap: [0, 1].map(|h| Ap::new(n(PLATE_TANK[h][0] + 2.0 * PLATE_EXCURSION), 0.7)),
            delay1: [0, 1].map(|h| Line::new(n(PLATE_TANK[h][1]))),
            ap2: [0, 1].map(|h| Ap::new(n(PLATE_TANK[h][2]), 0.5)),
            delay2: [0, 1].map(|h| Line::new(n(PLATE_TANK[h][3]))),
            damp_state: [0.0; 2],
            end: [0.0; 2],
            lfo: Lfo { phase: 0.0 },
            len: [[0.0; 4]; 2],
            gain: [[0.0; 2]; 2],
            damp: 0.0,
            scale: 1.0,
        }
    }
}

impl Engine for Plate {
    fn set(&mut self, s: Settings, sr: f32) {
        self.scale = PLATE_SMALLEST + (1.0 - PLATE_SMALLEST) * s.size.clamp(0.0, 1.0);
        for h in 0..2 {
            for i in 0..4 {
                self.len[h][i] = PLATE_TANK[h][i] * self.k * self.scale;
            }
            // Each gain covers the stretch of the loop before it: all-pass + delay.
            self.gain[h][0] = pass_gain(self.len[h][0] + self.len[h][1], sr, s);
            self.gain[h][1] = pass_gain(self.len[h][2] + self.len[h][3], sr, s);
        }
        self.damp = s.damp;
    }

    fn frame(&mut self, x: f32) -> (f32, f32) {
        let mut v = x;
        for (ap, (len, _)) in self.input.iter_mut().zip(PLATE_INPUT) {
            v = ap.tick(v, len * self.k);
        }
        let swing = (std::f32::consts::TAU * self.lfo.step(PLATE_MOD_HZ, DATTORRO_SR * self.k)).sin() * PLATE_EXCURSION * self.k;
        let ends = self.end;
        for h in 0..2 {
            // The other half's end comes back in (the figure eight); the two all-passes swing
            // in opposite directions.
            let inp = v + ends[1 - h];
            let sw = if h == 0 { swing } else { -swing };
            let a = self.mod_ap[h].tick(inp, self.len[h][0] + sw);
            self.delay1[h].push(a);
            let b = self.delay1[h].tap(self.len[h][1] - 1.0);
            self.damp_state[h] += (1.0 - self.damp) * (b - self.damp_state[h]);
            let c = self.damp_state[h] * self.gain[h][0];
            let e = self.ap2[h].tick(c, self.len[h][2]);
            self.delay2[h].push(e);
            self.end[h] = self.delay2[h].tap(self.len[h][3] - 1.0) * self.gain[h][1];
        }
        let s = self.k * self.scale;
        let node = |p: &Plate, n: usize, at: f32| -> f32 {
            let at = at * s;
            match n {
                0 => p.delay1[0].tap(at),
                1 => p.ap2[0].inside(at),
                2 => p.delay2[0].tap(at),
                3 => p.delay1[1].tap(at),
                4 => p.ap2[1].inside(at),
                _ => p.delay2[1].tap(at),
            }
        };
        let sum = |taps: &[(usize, f32, f32); 7]| taps.iter().map(|&(n, at, sign)| sign * node(self, n, at)).sum::<f32>();
        (0.6 * sum(&PLATE_LEFT_TAPS), 0.6 * sum(&PLATE_RIGHT_TAPS))
    }
}

// ---------------------------------------------------------------- spring

/// All-passes per spring, their coefficient, and the frequency the stretch puts the dispersion
/// under (above it the pattern would repeat: the loop's low-pass removes that).
const SPRING_STAGES: usize = 80;
const SPRING_A: f32 = 0.7;
const SPRING_CUTOFF_HZ: f32 = 4300.0;
/// Longest stretch (samples): `sr / (2 · cut-off)` up to 192 kHz.
const SPRING_K_MAX: usize = 24;
/// The springs' loop delays at size 50 %, ms (left, right: two springs, a little apart).
const SPRING_LOOP_MS: [f32; 2] = [33.0, 41.0];
/// The input's high-pass (springs carry little bass), Hz.
const SPRING_HP_HZ: f32 = 120.0;

struct OneSpring {
    /// Per stage: its input and output history (a ring of `k` samples, shared index).
    xs: Vec<[f32; SPRING_K_MAX]>,
    ys: Vec<[f32; SPRING_K_MAX]>,
    loop_line: Line,
    loop_len: f32,
    /// The damping low-pass in the loop, the output's low-pass (the spring's cut-off).
    damp_lp: f32,
    out_lp: f32,
    fb: f32,
    gain: f32,
}

pub(crate) struct Spring {
    springs: [OneSpring; 2],
    /// The stretch, samples (the same for both springs) and the rings' position.
    k: usize,
    pos: usize,
    /// One-pole coefficients: the loop's damping (1 = none), the output's cut-off, the input's
    /// high-pass, and that high-pass's state (shared: the input is mono).
    damp_coef: f32,
    out_coef: f32,
    hp_coef: f32,
    hp_in: f32,
    hp_out: f32,
}

impl Spring {
    pub fn new(sr: f32) -> Self {
        let k = ((sr / (2.0 * SPRING_CUTOFF_HZ)).round() as usize).clamp(1, SPRING_K_MAX);
        let one = |i: usize| OneSpring {
            xs: vec![[0.0; SPRING_K_MAX]; SPRING_STAGES],
            ys: vec![[0.0; SPRING_K_MAX]; SPRING_STAGES],
            loop_line: Line::new((SPRING_LOOP_MS[i] * 2.0 * 0.001 * sr) as usize + 4),
            loop_len: 1.0,
            damp_lp: 0.0,
            out_lp: 0.0,
            fb: 0.0,
            gain: 0.0,
        };
        Spring {
            springs: [one(0), one(1)],
            k,
            pos: 0,
            damp_coef: 1.0,
            out_coef: 1.0 - (-std::f32::consts::TAU * SPRING_CUTOFF_HZ / sr).exp(),
            hp_coef: (-std::f32::consts::TAU * SPRING_HP_HZ / sr).exp(),
            hp_in: 0.0,
            hp_out: 0.0,
        }
    }
}

impl Engine for Spring {
    fn set(&mut self, s: Settings, sr: f32) {
        // Size: shorter to longer springs (0.6× to 1.8× the loop at 50 %).
        let stretch = 0.6 + 1.2 * s.size.clamp(0.0, 1.0);
        // The cascade's delay per pass, averaged over its band: an all-pass delays by its order on
        // average over a whole cycle, so a stretched one by `k` samples per stage.
        let cascade = (SPRING_STAGES * self.k) as f32;
        for (i, sp) in self.springs.iter_mut().enumerate() {
            sp.loop_len = (SPRING_LOOP_MS[i] * stretch * 0.001 * sr).clamp(1.0, sp.loop_line.max_delay());
            sp.gain = pass_gain(sp.loop_len + cascade, sr, s);
        }
        // Damping darkens the tail: a one-pole low-pass in the loop, the same per pass as Room's
        // (none at 0, so the decay is exactly what the knob says).
        self.damp_coef = 1.0 - s.damp;
    }

    fn frame(&mut self, x: f32) -> (f32, f32) {
        let (k, pos) = (self.k, self.pos);
        // The sample `k` back in a ring of `k`: the slot about to be overwritten.
        let back = pos;
        // One-pole high-pass on the way in: y = c·(y + x − x₁)
        self.hp_out = self.hp_coef * (self.hp_out + x - self.hp_in);
        self.hp_in = x;
        let x = self.hp_out;
        let mut out = [0.0f32; 2];
        for (i, sp) in self.springs.iter_mut().enumerate() {
            let mut u = x + sp.fb;
            for st in 0..SPRING_STAGES {
                // y = a·x + x[n−k] − a·y[n−k]
                let y = SPRING_A * u + sp.xs[st][back] - SPRING_A * sp.ys[st][back];
                sp.xs[st][pos] = u;
                sp.ys[st][pos] = y;
                u = y;
            }
            sp.loop_line.push(u);
            let t = sp.loop_line.tap(sp.loop_len - 1.0);
            sp.damp_lp += self.damp_coef * (t - sp.damp_lp);
            sp.fb = sp.damp_lp * sp.gain;
            // The spring's cut-off on the way out (above it the stretched all-passes repeat).
            sp.out_lp += self.out_coef * (u - sp.out_lp);
            out[i] = sp.out_lp;
        }
        self.pos = if pos + 1 == k { 0 } else { pos + 1 };
        (0.5 * out[0], 0.5 * out[1])
    }
}
