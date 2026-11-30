//! Behaviour of every block from `dsp::fx`: one or two measurable properties
//! each (levels, spectra, timing), not golden files.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use dsp::{Frame, Graph};
use patch::{MACRO_SLOTS, Patch};

const SR: f32 = 48_000.0;

struct TempDir(PathBuf);
impl TempDir {
    fn new() -> Self {
        use std::sync::atomic::AtomicU32;
        static N: AtomicU32 = AtomicU32::new(0);
        let p = std::env::temp_dir().join(format!("dsp-blocks-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn load(chain: &str, setup: &str) -> Patch {
    let d = TempDir::new();
    std::fs::write(d.0.join("init.luau"), format!("{setup}\nreturn Patch.new('T', {{ chain = Chain.new {{ {chain} }} }})"))
        .unwrap();
    Patch::load(&d.0).unwrap_or_else(|e| panic!("{chain}: {e}"))
}

fn graph(chain: &str) -> Graph {
    let p = load(chain, "");
    Graph::build(&p, SR, &p.default_param_values())
}

fn through(chain: &str, mut x: Vec<Frame>) -> Vec<Frame> {
    graph(chain).process_all(&[0.0; MACRO_SLOTS], &mut x);
    x
}

fn sine(freq: f32, db: f32, secs: f32) -> Vec<Frame> {
    let a = 10f32.powf(db / 20.0);
    (0..(secs * SR) as usize)
        .map(|i| {
            let x = a * (std::f32::consts::TAU * freq * i as f32 / SR).sin();
            [x, x]
        })
        .collect()
}

fn impulse(len: usize) -> Vec<Frame> {
    let mut x = vec![[0.0; 2]; len];
    x[0] = [1.0, 1.0];
    x
}

fn peak(x: &[Frame], ch: usize) -> f32 {
    x.iter().fold(0.0f32, |p, f| p.max(f[ch].abs()))
}

fn rms_db(x: &[Frame], ch: usize) -> f32 {
    let ms = x.iter().map(|f| (f[ch] as f64).powi(2)).sum::<f64>() / x.len() as f64;
    (10.0 * ms.max(1e-30).log10()) as f32
}

/// Level (dB re a full-scale sine) of `freq` in channel `ch` (Goertzel, Hann window).
fn tone_db(x: &[Frame], freq: f32, ch: usize) -> f32 {
    let w = std::f64::consts::TAU * freq as f64 / SR as f64;
    let c = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f64, 0.0f64);
    let n = x.len();
    for (i, f) in x.iter().enumerate() {
        let win = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
        let s0 = f[ch] as f64 * win + c * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let power = s1 * s1 + s2 * s2 - c * s1 * s2;
    (20.0 * (power.sqrt() / (n as f64 / 4.0)).max(1e-12).log10()) as f32
}

fn all_finite(x: &[Frame]) -> bool {
    x.iter().all(|f| f[0].is_finite() && f[1].is_finite())
}

// ---------------------------------------------------------------- distortion

#[test]
fn waveshaper_follows_the_curve() {
    let x = sine(1000.0, -6.0, 0.1);
    let inv = through("Blocks.Waveshaper.new('w', { curve = function(x) return -x end, oversampling = 1 })", x.clone());
    assert!(inv.iter().zip(&x).all(|(a, b)| (a[0] + b[0]).abs() < 1e-3), "function curve inverts");
    let list = through("Blocks.Waveshaper.new('w', { curve = { 1, 0, 1 }, oversampling = 1 })", x.clone());
    assert!(list.iter().zip(&x).all(|(a, b)| (a[0] - b[0].abs()).abs() < 1e-3), "list curve = |x|");
    let squash = through("Blocks.Waveshaper.new('w', { curve = function(x) return math.tanh(4 * x) end, drive = 6 })", x);
    assert!(tone_db(&squash[2400..], 3000.0, 0) > -30.0, "tanh adds a 3rd harmonic");
}

#[test]
fn wavefolder_and_clipper_add_harmonics_or_limit() {
    let x = sine(500.0, -6.0, 0.2);
    let folded = through("Blocks.Wavefolder.new('f', { amount = 18 })", x.clone());
    assert!(all_finite(&folded) && tone_db(&folded[4800..], 1500.0, 0) > -30.0);
    let clipped = through("Blocks.Clipper.new('c', { ceiling = -12, oversampling = 1 })", x.clone());
    assert!(peak(&clipped, 0) <= 10f32.powf(-12.0 / 20.0) + 1e-6);
    let soft = through("Blocks.Clipper.new('c', { ceiling = -12, softness = 100, oversampling = 1 })", x);
    assert!(peak(&soft, 0) <= 10f32.powf(-12.0 / 20.0) + 1e-6);
}

#[test]
fn rectifier_doubles_the_frequency() {
    let y = through("Blocks.Rectifier.new('r')", sine(200.0, -6.0, 0.5));
    let t = &y[12_000..];
    assert!(tone_db(t, 400.0, 0) > tone_db(t, 200.0, 0) + 30.0);
}

#[test]
fn bitcrusher_quantizes() {
    let x = sine(1000.0, -6.0, 0.1);
    let coarse = through("Blocks.Bitcrusher.new('b', { bits = 2 })", x.clone());
    let levels: std::collections::BTreeSet<i32> = coarse.iter().map(|f| (f[0] * 1000.0).round() as i32).collect();
    assert!(levels.len() <= 5, "{levels:?}");
    let fine = through("Blocks.Bitcrusher.new('b', { bits = 24 })", x.clone());
    assert!(fine.iter().zip(&x).all(|(a, b)| (a[0] - b[0]).abs() < 1e-5));
    let held = through("Blocks.Bitcrusher.new('b', { bits = 24, rate = 4800 })", x);
    assert!(held.windows(2).filter(|w| w[0] == w[1]).count() > 4000, "sample and hold repeats values");
}

#[test]
fn ring_mod_makes_sum_and_difference() {
    let y = through("Blocks.RingMod.new('r', { freq = 300 })", sine(1000.0, -6.0, 0.5));
    let t = &y[4800..];
    assert!(tone_db(t, 700.0, 0) > -20.0 && tone_db(t, 1300.0, 0) > -20.0);
    assert!(tone_db(t, 1000.0, 0) < -60.0, "{}", tone_db(t, 1000.0, 0));
}

#[test]
fn tape_saturates_wobbles_and_reports_its_delay() {
    let g = graph("Blocks.Tape.new('t', { drive = 12, wow = 100, flutter = 100, oversampling = 1 })");
    assert_eq!(g.latency(), (0.004 * SR).ceil() as usize);
    let y = through("Blocks.Tape.new('t', { drive = 12, wow = 100, flutter = 100 })", sine(1000.0, -6.0, 1.0));
    assert!(all_finite(&y));
    let level = rms_db(&y[24_000..], 0) - rms_db(&sine(1000.0, -6.0, 0.5), 0);
    assert!(level.abs() < 8.0, "{level}");
    assert!(tone_db(&y[24_000..], 2000.0, 0) > -50.0, "asymmetric: even harmonics");
}

// ---------------------------------------------------------------- filter

fn gain_through(chain: &str, freq: f32) -> f32 {
    let x = sine(freq, -24.0, 0.5);
    let y = through(chain, x.clone());
    rms_db(&y[12_000..], 0) - rms_db(&x[12_000..], 0)
}

#[test]
fn morph_filter_morphs() {
    let lp = "Blocks.MorphFilter.new('m', { freq = 1000, morph = 0 })";
    let bp = "Blocks.MorphFilter.new('m', { freq = 1000, morph = 50, resonance = 50 })";
    let hp = "Blocks.MorphFilter.new('m', { freq = 1000, morph = 100 })";
    assert!(gain_through(lp, 100.0).abs() < 0.5 && gain_through(lp, 10_000.0) < -30.0);
    assert!(gain_through(hp, 10_000.0).abs() < 0.5 && gain_through(hp, 100.0) < -30.0);
    assert!(gain_through(bp, 1000.0).abs() < 0.5 && gain_through(bp, 100.0) < -15.0 && gain_through(bp, 10_000.0) < -15.0);
}

#[test]
fn ladder_is_steep() {
    let c = "Blocks.LadderFilter.new('l', { freq = 500 })";
    assert!(gain_through(c, 50.0) > -3.0);
    assert!(gain_through(c, 5000.0) < -60.0, "{}", gain_through(c, 5000.0));
    let res = through("Blocks.LadderFilter.new('l', { freq = 1000, resonance = 90 })", sine(1000.0, -24.0, 0.5));
    assert!(all_finite(&res));
}

#[test]
fn comb_peaks_at_its_harmonics() {
    let c = "Blocks.CombFilter.new('c', { freq = 500, feedback = 90, mix = 100, oversampling = 1 })";
    assert!(gain_through(c, 1000.0) > gain_through(c, 750.0) + 20.0);
}

#[test]
fn formant_follows_the_vowel() {
    // "a" has F1 ≈ 730 Hz, "i" ≈ 270 Hz.
    let a = "Blocks.Formant.new('f', { vowel = 0 })";
    let i = "Blocks.Formant.new('f', { vowel = 2 })";
    assert!(gain_through(a, 730.0) > gain_through(a, 270.0) + 6.0);
    assert!(gain_through(i, 270.0) > gain_through(i, 730.0) + 6.0);
}

#[test]
fn resonator_rings_at_its_notes() {
    let y = through("Blocks.Resonator.new('r', { notes = { 'A4' }, decay = 1000, mix = 100 })", impulse(24_000));
    let t = &y[2400..];
    assert!(tone_db(t, 440.0, 0) > tone_db(t, 300.0, 0) + 30.0);
    assert!(rms_db(&y[19_200..], 0) < rms_db(&y[..4800], 0) - 20.0, "decays");
}

#[test]
fn dynamic_eq_cuts_only_when_loud() {
    let c = "Blocks.DynamicEq.new('d', { freq = 1000, threshold = -20, ratio = 4, range = 12 })";
    let mut g = graph(c);
    let mut loud = sine(1000.0, -6.0, 0.5);
    let reference = rms_db(&loud[12_000..], 0);
    g.process_all(&[0.0; MACRO_SLOTS], &mut loud);
    let cut = reference - rms_db(&loud[12_000..], 0);
    // Band at about -9 dB (sine envelope), 11 dB over: 11 × 0.75 ≈ 8 dB.
    assert!(cut > 5.0 && cut < 13.0, "cut {cut}");
    assert!(g.meters()[0].load(Ordering::Relaxed) > 0.2);
    assert!(gain_through(c, 1000.0).abs() < 0.5, "quiet (-24 dB, below the threshold) passes");
}

// ---------------------------------------------------------------- modulation

#[test]
fn modulation_blocks_move_but_keep_the_level() {
    for c in [
        "Blocks.Chorus.new('c')",
        "Blocks.Flanger.new('f', { feedback = 80 })",
        "Blocks.Phaser.new('p', { stages = 8, feedback = 50 })",
        "Blocks.Chorus.new('c', { sync = '1/4' })",
    ] {
        let x = sine(1000.0, -12.0, 1.0);
        let y = through(c, x.clone());
        assert!(all_finite(&y), "{c}");
        let level = rms_db(&y[12_000..], 0) - rms_db(&x[12_000..], 0);
        assert!(level.abs() < 9.0, "{c}: {level}");
        assert!(y.iter().zip(&x).any(|(a, b)| (a[0] - b[0]).abs() > 0.01), "{c} changes the signal");
        assert!(y[12_000..].iter().any(|f| (f[0] - f[1]).abs() > 1e-3), "{c} is stereo");
    }
}

#[test]
fn tremolo_and_auto_pan_modulate_level() {
    let y = through("Blocks.Tremolo.new('t', { rate = 10, depth = 100 })", vec![[0.5, 0.5]; 24_000]);
    let lo = y.iter().map(|f| f[0]).fold(1.0f32, f32::min);
    assert!(lo < 0.02 && peak(&y, 0) > 0.49, "{lo}");
    let y = through("Blocks.AutoPan.new('a', { rate = 10, shape = 'square' })", vec![[0.5, 0.5]; 24_000]);
    assert!(y.iter().any(|f| f[0] < 0.01 && f[1] > 0.49) && y.iter().any(|f| f[1] < 0.01 && f[0] > 0.49));
}

#[test]
fn synced_tremolo_locks_to_the_beat_grid_and_phase_offset_shifts_it() {
    // 1/4 square tremolo at 120 BPM: loud in the first half of every beat (250 ms).
    let level_at = |offset: f32, start_beat: f64, ms: f32| {
        let mut g = graph(&format!("Blocks.Tremolo.new('t', {{ sync = '1/4', shape = 'square', depth = 100, phase_offset = {offset} }})"));
        g.set_transport(Some(120.0), Some(start_beat));
        let mut x = vec![[1.0f32, 1.0]; 48_000];
        g.process_all(&[0.0; MACRO_SLOTS], &mut x);
        x[(ms * 0.001 * SR) as usize][0]
    };
    // Beat 0 starts at frame 0: loud at 100 ms (first half), silent at 350 ms (second half).
    assert!(level_at(0.0, 0.0, 100.0) > 0.99 && level_at(0.0, 0.0, 350.0) < 0.01);
    // 180° flips it; 360° is a full cycle (no change).
    assert!(level_at(180.0, 0.0, 100.0) < 0.01 && level_at(180.0, 0.0, 350.0) > 0.99);
    assert!(level_at(360.0, 0.0, 100.0) > 0.99 && level_at(360.0, 0.0, 350.0) < 0.01);
    // Starting mid-beat (host at beat 2.5): the grid, not the start, decides.
    assert!(level_at(0.0, 2.5, 100.0) < 0.01 && level_at(0.0, 2.5, 350.0) > 0.99);
    // AutoPan follows the same grid.
    let mut g = graph("Blocks.AutoPan.new('a', { sync = '1/4', shape = 'square', phase_offset = 90 })");
    g.set_transport(Some(120.0), Some(0.0));
    let mut x = vec![[1.0f32, 1.0]; 24_000];
    g.process_all(&[0.0; MACRO_SLOTS], &mut x);
    // Square + 90°: right (pan +1 → left silent) for 0..125 ms, left for 125..375 ms.
    assert!(x[2400][0] < 0.01 && x[2400][1] > 0.99, "{:?}", x[2400]);
    assert!(x[12_000][1] < 0.01 && x[12_000][0] > 0.99, "{:?}", x[12_000]);
}

// ---------------------------------------------------------------- space

#[test]
fn delay_repeats_with_feedback_and_chain() {
    let y = through("Blocks.Delay.new('d', { time = 10, feedback = 50, mix = 100 })", impulse(2000));
    assert!((y[480][0] - 1.0).abs() < 1e-3 && (y[960][0] - 0.5).abs() < 1e-3, "{} {}", y[480][0], y[960][0]);
    let y = through(
        "Blocks.Delay.new('d', { time = 10, feedback = 50, mix = 100, feedback_chain = Chain.new { Blocks.Gain.new('g', { db = -6.0206 }) } })",
        impulse(2000),
    );
    assert!((y[960][0] - 0.25).abs() < 1e-3, "{}", y[960][0]);
    let y = through("Blocks.Delay.new('d', { time = 10, feedback = 50, mix = 100, pingpong = true })", impulse(2000));
    assert!(y[480][0] > 0.9 && y[480][1].abs() < 1e-3 && y[960][1] > 0.4 && y[960][0].abs() < 1e-3);
}

#[test]
fn delay_syncs_to_the_host_tempo() {
    let mut g = graph("Blocks.Delay.new('d', { sync = '1/8', feedback = 0, mix = 100 })");
    g.set_transport(Some(150.0), None); // 1/8 at 150 BPM = 200 ms
    let mut x = impulse(20_000);
    g.process_all(&[0.0; MACRO_SLOTS], &mut x);
    let at = x.iter().position(|f| f[0].abs() > 0.5).unwrap();
    assert_eq!(at, 9600);
}

#[test]
fn delay_compensates_an_oversampled_feedback_chain() {
    let y = through(
        "Blocks.Delay.new('d', { time = 10, feedback = 50, mix = 100, feedback_chain = Chain.new { Blocks.Gain.new('g', { db = 0, oversampling = 2 }) } })",
        impulse(2000),
    );
    let second = y[600..].iter().enumerate().max_by(|a, b| a.1[0].abs().total_cmp(&b.1[0].abs())).unwrap().0 + 600;
    assert_eq!(second, 960);
}

#[test]
fn reverb_decays_in_about_its_rt60() {
    let y = through("Blocks.Reverb.new('r', { decay = 1, mix = 100 })", impulse((2.0 * SR) as usize));
    assert!(all_finite(&y));
    let early = rms_db(&y[(0.1 * SR) as usize..(0.2 * SR) as usize], 0);
    let late = rms_db(&y[(1.1 * SR) as usize..(1.2 * SR) as usize], 0);
    let drop = early - late;
    assert!((45.0..75.0).contains(&drop), "decay over 1 s: {drop} dB");
    assert!(y[(0.1 * SR) as usize..].iter().any(|f| (f[0] - f[1]).abs() > 1e-4), "stereo");
}

#[test]
fn frozen_reverb_sustains() {
    let p = load(
        "Blocks.Reverb.new('r', { decay = 0.5, mix = 100, freeze = 0 })",
        "",
    );
    let mut g = Graph::build(&p, SR, &p.default_param_values());
    let mut x = sine(300.0, -12.0, 0.3);
    g.process_all(&[0.0; MACRO_SLOTS], &mut x);
    g.free_values()[p.param_index("r.freeze").unwrap()].store(1.0, Ordering::Relaxed);
    let mut tail = vec![[0.0; 2]; (2.0 * SR) as usize];
    g.process_all(&[0.0; MACRO_SLOTS], &mut tail);
    let a = rms_db(&tail[(0.2 * SR) as usize..(0.4 * SR) as usize], 0);
    let b = rms_db(&tail[(1.6 * SR) as usize..(1.8 * SR) as usize], 0);
    assert!(a > -60.0 && (a - b).abs() < 3.0, "frozen: {a} → {b}");
}

#[test]
fn shimmer_adds_the_octave() {
    let y = through("Blocks.Shimmer.new('s', { decay = 4, mix = 100, amount = 100 })", sine(400.0, -12.0, 2.0));
    assert!(all_finite(&y) && peak(&y, 0) < 4.0);
    let t = &y[(1.0 * SR) as usize..];
    assert!(tone_db(t, 800.0, 0) > -50.0, "{}", tone_db(t, 800.0, 0));
}

// ---------------------------------------------------------------- pitch

#[test]
fn pitch_shift_moves_the_tone() {
    let y = through("Blocks.PitchShift.new('p', { semitones = 12 })", sine(500.0, -12.0, 1.0));
    let t = &y[4800..];
    assert!(tone_db(t, 1000.0, 0) > tone_db(t, 500.0, 0) + 15.0, "{} vs {}", tone_db(t, 1000.0, 0), tone_db(t, 500.0, 0));
    let y = through("Blocks.PitchShift.new('p', { semitones = -12 })", sine(1000.0, -12.0, 1.0));
    let t = &y[4800..];
    assert!(tone_db(t, 500.0, 0) > tone_db(t, 1000.0, 0) + 15.0);
}

#[test]
fn granular_makes_a_cloud() {
    let y = through(
        "Blocks.Granular.new('g', { density = 40, pitch = 12, reverse = 50, mix = 100 })",
        sine(500.0, -12.0, 2.0),
    );
    assert!(all_finite(&y));
    let t = &y[SR as usize..];
    assert!(rms_db(t, 0) > -40.0 && peak(t, 0) < 2.0, "{}", rms_db(t, 0));
    assert!(tone_db(t, 1000.0, 0) > tone_db(t, 500.0, 0), "pitched up");
}

// ---------------------------------------------------------------- rhythm

#[test]
fn stutter_repeats_the_last_slice() {
    let p = load(
        "Blocks.Stutter.new('s', { active = 0, length = 50 })",
        "",
    );
    let mut g = Graph::build(&p, SR, &p.default_param_values());
    // A rising ramp, so every sample is different.
    let mut x: Vec<Frame> = (0..24_000).map(|i| [i as f32 / 24_000.0; 2]).collect();
    g.process_all(&[0.0; MACRO_SLOTS], &mut x[..12_000]);
    g.free_values()[p.param_index("s.active").unwrap()].store(1.0, Ordering::Relaxed);
    g.process_all(&[0.0; MACRO_SLOTS], &mut x[12_000..]);
    // After the switch (smoothed, one sub-block + fade), output repeats every 2400 samples.
    let slice = 2400;
    for i in 15_000..19_000 {
        assert!((x[i][0] - x[i + slice][0]).abs() < 1e-4, "frame {i}: {} vs {}", x[i][0], x[i + slice][0]);
    }
    assert!(x[16_000][0] < 0.5, "plays the past (values from before the trigger)");
}

// ---------------------------------------------------------------- dynamics

#[test]
fn limiter_holds_the_ceiling_with_lookahead_latency() {
    let g = graph("Blocks.Limiter.new('l', { ceiling = -1, lookahead = 2 })");
    assert_eq!(g.latency(), 96);
    let mut x: Vec<Frame> = sine(100.0, 0.0, 1.0).into_iter().map(|f| [f[0] * 4.0, f[1] * 4.0]).collect();
    let mut g = g;
    g.process_all(&[0.0; MACRO_SLOTS], &mut x);
    let ceil = 10f32.powf(-1.0 / 20.0);
    assert!(peak(&x, 0) <= ceil + 1e-6, "{}", peak(&x, 0));
    assert!(peak(&x[24_000..], 0) > ceil * 0.95, "reaches the ceiling");
    assert!(g.meters()[0].load(Ordering::Relaxed) > 0.4);
    // Distortion stays low: no clipping, the gain moves slowly on a 100 Hz sine.
    let t = &x[24_000..];
    assert!(tone_db(t, 300.0, 0) < tone_db(t, 100.0, 0) - 25.0);
}

#[test]
fn gate_closes_below_the_threshold() {
    let c = "Blocks.Gate.new('g', { threshold = -40 })";
    assert!(gain_through(c, 1000.0).abs() < 0.5, "-24 dB passes");
    let quiet = through(c, sine(1000.0, -60.0, 0.5));
    assert!(rms_db(&quiet[12_000..], 0) < -110.0, "{}", rms_db(&quiet[12_000..], 0));
    let mut g = graph(c);
    let mut x = sine(1000.0, -60.0, 0.5);
    g.process_all(&[0.0; MACRO_SLOTS], &mut x);
    assert!(g.meters()[0].load(Ordering::Relaxed) > 0.9);
}

#[test]
fn de_esser_cuts_only_the_highs() {
    let c = "Blocks.DeEsser.new('d', { threshold = -30, range = 12 })";
    let hi = {
        let x = sine(8000.0, -45.0, 0.5);
        let y = through(c, x.clone());
        rms_db(&y[12_000..], 0) - rms_db(&x[12_000..], 0)
    };
    let loud_hi = {
        let x = sine(8000.0, -6.0, 0.5);
        let y = through(c, x.clone());
        rms_db(&y[12_000..], 0) - rms_db(&x[12_000..], 0)
    };
    assert!(loud_hi < -6.0, "loud sibilance cut: {loud_hi}");
    assert!(hi.abs() < 1.0, "quiet highs pass: {hi}");
    let lo = {
        let x = sine(200.0, -6.0, 0.5);
        let y = through(c, x.clone());
        rms_db(&y[12_000..], 0) - rms_db(&x[12_000..], 0)
    };
    assert!(lo.abs() < 0.5, "lows untouched: {lo}");
}

// ---- the versatile compressor -----------------------------------------------------------------

/// Gain reduction (dB) on a 1 kHz sine at `db` dBFS once settled.
fn comp_gr(chain: &str, db: f32) -> f32 {
    let x = sine(1000.0, db, 1.0);
    let y = through(chain, x.clone());
    rms_db(&x[36_000..], 0) - rms_db(&y[36_000..], 0)
}

#[test]
fn compressor_feedback_keeps_the_dialled_ratio() {
    // -6 dBFS, threshold -20, 4:1, hard knee: 14 dB over → 10.5 dB reduction, either topology.
    let ff = comp_gr("Blocks.Compressor.new('c', { threshold = -20, ratio = 4, knee = 0 })", -6.0);
    let fb = comp_gr("Blocks.Compressor.new('c', { threshold = -20, ratio = 4, knee = 0, feedback = 100 })", -6.0);
    assert!((ff - 10.5).abs() < 1.0, "feed-forward {ff}");
    assert!((fb - 10.5).abs() < 1.0, "feedback {fb}");
    // A fast, hard feedback compressor stays stable (no blow-up, no NaN).
    let y = through("Blocks.Compressor.new('c', { threshold = -40, ratio = 100, attack = 0.05, feedback = 100 })", sine(100.0, 0.0, 0.5));
    assert!(all_finite(&y) && peak(&y, 0) < 1.0);
}

#[test]
fn compressor_ratio_curve_compresses_gently_first() {
    // Vari-mu: a little over the threshold it barely compresses, far over it reaches the ratio.
    let c = |curve: f32| format!("Blocks.Compressor.new('c', {{ threshold = -30, ratio = 6, knee = 0, ratio_curve = {curve} }})");
    let (fixed_low, vari_low) = (comp_gr(&c(0.0), -24.0), comp_gr(&c(100.0), -24.0));
    assert!(vari_low < fixed_low * 0.4, "6 dB over: fixed {fixed_low}, vari {vari_low}");
    // 30 dB over, the local ratio has reached 6:1; the reduction so far is its integral,
    // 15 · (1 − 1/6) = 12.5 dB. The peak detector follows the waveform, and with a rising ratio
    // the troughs of each cycle count for less: a little under that.
    let vari_high = comp_gr(&c(100.0), 0.0);
    assert!((10.5..=13.0).contains(&vari_high), "30 dB over: {vari_high}");
    // The output never falls as the input rises.
    let curve = |over: f32| over - dsp::comp_static(over, 6.0, 0.0, 1.0);
    assert!((0..60).all(|o| curve(o as f32 + 1.0) >= curve(o as f32)));
}

#[test]
fn compressor_link_decides_whether_a_loud_channel_ducks_the_other() {
    let loud_left = |link: f32| {
        let x: Vec<Frame> = sine(1000.0, -6.0, 1.0).into_iter().map(|f| [f[0], f[1] * 0.01]).collect();
        let y = through(&format!("Blocks.Compressor.new('c', {{ threshold = -30, ratio = 10, link = {link} }})"), x.clone());
        rms_db(&x[36_000..], 1) - rms_db(&y[36_000..], 1)
    };
    assert!(loud_left(0.0).abs() < 0.5, "unlinked: the quiet right channel is untouched");
    assert!(loud_left(100.0) > 15.0, "linked: it follows the left");
}

#[test]
fn compressor_lookahead_catches_the_onset_and_reports_its_latency() {
    let onset_peak = |extra: &str| {
        let mut x = vec![[0.0; 2]; 4800];
        x.extend(sine(1000.0, -6.0, 0.2));
        let g = graph(&format!("Blocks.Compressor.new('c', {{ threshold = -30, ratio = 20, attack = 2, knee = 0{extra} }})"));
        let lat = g.latency();
        let mut g = g;
        let mut y = x.clone();
        g.process_all(&[0.0; MACRO_SLOTS], &mut y);
        // The first 2 ms after the onset, wherever the latency put it.
        (peak(&y[4800 + lat..4800 + lat + 96], 0), lat)
    };
    let (without, lat0) = onset_peak("");
    let (with, lat) = onset_peak(", lookahead = 5");
    assert_eq!((lat0, lat), (0, 240));
    assert!(20.0 * (without / with).log10() > 6.0, "without {without}, with {with}");
}

#[test]
fn compressor_saturation_adds_even_harmonics() {
    let h2 = |sat: f32| {
        let y = through(&format!("Blocks.Compressor.new('c', {{ threshold = 0, saturation = {sat} }})"), sine(1000.0, -3.0, 0.5));
        tone_db(&y[12_000..], 2000.0, 0) - tone_db(&y[12_000..], 1000.0, 0)
    };
    assert!(h2(0.0) < -80.0 && h2(100.0) > -40.0, "clean {}, saturated {}", h2(0.0), h2(100.0));
}

#[test]
fn compressor_presets_load_and_compress() {
    for b in ["Compressor", "FETCompressor", "OptoCompressor", "VariMuCompressor"] {
        let gr = comp_gr(&format!("Blocks.{b}.new('c', {{ threshold = -30 }})"), -6.0);
        assert!(gr > 6.0, "{b}: {gr}");
    }
}

#[test]
fn dynamics_lookahead_is_latency() {
    for b in ["Gate", "DeEsser", "Transient", "FETCompressor"] {
        assert_eq!(graph(&format!("Blocks.{b}.new('x', {{ lookahead = 2 }})")).latency(), 96, "{b}");
    }
}

// ---- linear phase -----------------------------------------------------------------------------

/// `y` against `x` delayed by `lat` and scaled by `g`: the largest difference after `from`.
fn delayed_error(x: &[Frame], y: &[Frame], lat: usize, g: f32, from: usize) -> f32 {
    (from..x.len()).map(|i| (y[i][0] - g * x[i - lat][0]).abs()).fold(0.0, f32::max)
}

#[test]
fn linear_phase_eq_matches_the_magnitude_without_phase_shift() {
    let lin = "Blocks.PeakEq.new('e', { freq = 1000, q = 1, gain = 6, phase = 'linear' })";
    let min = "Blocks.PeakEq.new('e', { freq = 1000, q = 1, gain = 6 })";
    let lat = graph(lin).latency();
    assert_eq!(lat, 4096 + 256);
    for f in [100.0, 700.0, 1000.0, 5000.0] {
        // The same gain as the minimum-phase EQ…
        let (gl, gm) = (gain_through(lin, f), gain_through(min, f));
        assert!((gl - gm).abs() < 0.1, "{f} Hz: linear {gl}, minimum {gm}");
        // …and the output is the input, delayed by the latency and scaled: no phase shift.
        let x = sine(f, -12.0, 0.5);
        let y = through(lin, x.clone());
        let g = 10f32.powf(gl / 20.0);
        let err = delayed_error(&x, &y, lat, g, 12_000);
        assert!(err < 0.003, "{f} Hz: {err}");
    }
}

#[test]
fn linear_phase_high_pass_keeps_its_slope() {
    let c = |slope: f32| format!("Blocks.HighPass.new('h', {{ freq = 1000, slope = {slope}, phase = 'linear' }})");
    assert!((gain_through(&c(24.0), 1000.0) + 3.0).abs() < 0.3);
    assert!((gain_through(&c(24.0), 250.0) + 48.0).abs() < 3.0, "{}", gain_through(&c(24.0), 250.0));
}

#[test]
fn linear_phase_band_split_reconstructs_exactly() {
    let split = "Blocks.BandSplit.new('s', { crossovers = { 120, 800, 4000 }, phase = 'linear',
        bands = { Chain.new(), Chain.new(), Chain.new(), Chain.new() } })";
    let lat = graph(split).latency();
    let x: Vec<Frame> = (0..24_000).map(|i| {
        let t = i as f32 / SR;
        let s = 0.3 * (6.28 * 90.0 * t).sin() + 0.2 * (6.28 * 1300.0 * t).sin() + 0.1 * (6.28 * 7000.0 * t).sin();
        [s, s]
    }).collect();
    let y = through(split, x.clone());
    let err = delayed_error(&x, &y, lat, 1.0, lat + 1);
    assert!(err < 1e-3, "{err}");
    // Muting the middle bands takes out 800 Hz–4 kHz and keeps the outside.
    let muted = "Blocks.BandSplit.new('s', { crossovers = { 200, 3000 }, phase = 'linear',
        bands = { Chain.new(), Chain.new { Blocks.Gain.new('m', { db = -120 }) }, Chain.new() } })";
    assert!(gain_through(muted, 800.0) < -20.0);
    assert!(gain_through(muted, 50.0).abs() < 0.5 && gain_through(muted, 12000.0).abs() < 0.5);
}

// ---------------------------------------------------------------- elementary layer

#[test]
fn delay_line_delays_both_channels_exactly() {
    // 1 ms = 48 samples at 48 kHz: whole samples come out untouched, just later.
    let x: Vec<Frame> = (0..2000).map(|i| [((i * 7) % 13) as f32 / 13.0 - 0.5, ((i * 5) % 11) as f32 / 11.0 - 0.5]).collect();
    let y = through("Blocks.DelayLine.new('d', { time = 1 })", x.clone());
    assert!(y[..48].iter().all(|f| f[0] == 0.0 && f[1] == 0.0));
    assert!(y[48..].iter().zip(&x).all(|(a, b)| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6));
    // 0 ms: transparent.
    let y = through("Blocks.DelayLine.new('d')", x.clone());
    assert!(y.iter().zip(&x).all(|(a, b)| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6));
}

#[test]
fn delay_line_interpolates_without_dulling() {
    // 1.5 samples: a cubic tap keeps a 10 kHz sine within a dB (linear would lose 2 dB).
    let x = sine(10_000.0, -6.0, 0.2);
    let y = through("Blocks.DelayLine.new('d', { time = 0.03125 })", x.clone());
    let loss = tone_db(&x[480..], 10_000.0, 0) - tone_db(&y[480..], 10_000.0, 0);
    assert!(loss.abs() < 1.0, "{loss}");
}

#[test]
fn delay_line_with_a_moving_time_bends_the_pitch() {
    // A time that rises steadily = a falling pitch (doppler): 1 ms more every 100 ms → −1 %.
    let p = load("Blocks.DelayLine.new('d', { time = 0 })", "");
    let mut g = Graph::build(&p, SR, &p.default_param_values());
    let x = sine(1000.0, -6.0, 0.5);
    let mut y = Vec::new();
    for (k, chunk) in x.chunks(32).enumerate() {
        g.free_values()[0].store((k as f32 * 32.0 / SR * 10.0).min(50.0), Ordering::Relaxed);
        let mut c = chunk.to_vec();
        g.process(&[0.0; MACRO_SLOTS], &mut c);
        y.extend(c);
    }
    let t = &y[4800..19_200];
    assert!(tone_db(t, 990.0, 0) > tone_db(t, 1000.0, 0) + 10.0, "{} vs {}", tone_db(t, 990.0, 0), tone_db(t, 1000.0, 0));
}

/// Decaying 200 Hz hits every 250 ms (a drum loop's shape).
fn hits(secs: f32) -> Vec<Frame> {
    (0..(secs * SR) as usize)
        .map(|i| {
            let t = (i % 12_000) as f32 / SR;
            let x = 0.5 * (std::f32::consts::TAU * 200.0 * t).sin() * (-t / 0.06).exp();
            [x, 0.8 * x]
        })
        .collect()
}

#[test]
fn transient_split_reconstructs_exactly_with_empty_chains() {
    let x = hits(1.0);
    let y = through("Blocks.TransientSplit.new('ts', { attack = Chain.new() })", x.clone());
    assert!(y.iter().zip(&x).all(|(a, b)| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6));
    // With lookahead: the same signal, later by exactly the lookahead.
    let g = graph("Blocks.TransientSplit.new('ts', { lookahead = 2, sustain = Chain.new() })");
    assert_eq!(g.latency(), 96);
    let y = through("Blocks.TransientSplit.new('ts', { lookahead = 2, sustain = Chain.new() })", x.clone());
    assert!(y[96..].iter().zip(&x).all(|(a, b)| (a[0] - b[0]).abs() < 1e-6));
}

#[test]
fn transient_split_sends_the_hits_one_way_and_the_tails_the_other() {
    let mute = "Chain.new { Blocks.Gain.new('mute', { db = -120 }) }";
    let x = hits(1.0);
    let attack = through(&format!("Blocks.TransientSplit.new('ts', {{ lookahead = 2, sustain = {mute} }})"), x.clone());
    let sustain = through(&format!("Blocks.TransientSplit.new('ts', {{ lookahead = 2, attack = {mute} }})"), x.clone());
    // The third hit (settled detector): its start vs. 100 ms in, compensating the lookahead.
    let at = |y: &[Frame], ms: f32| peak(&y[24_000 + 96 + (ms * 48.0) as usize..][..480], 0);
    let dry = |ms: f32| peak(&x[24_000 + (ms * 48.0) as usize..][..480], 0);
    assert!(at(&attack, 0.0) > 0.6 * dry(0.0), "the hit's start is attack: {} of {}", at(&attack, 0.0), dry(0.0));
    assert!(at(&attack, 100.0) < 0.2 * dry(100.0), "the tail isn't: {} of {}", at(&attack, 100.0), dry(100.0));
    assert!(at(&sustain, 100.0) > 0.8 * dry(100.0), "the tail is sustain");
    assert!(at(&sustain, 0.0) < 0.4 * dry(0.0), "the start mostly isn't: {} of {}", at(&sustain, 0.0), dry(0.0));
}

#[test]
fn feedback_repeats_the_chain_every_delay() {
    let y = through("Blocks.Feedback.new('fb', { amount = 50, delay = 10, chain = Chain.new { Blocks.Gain.new('g') } })", impulse(2000));
    for (at, want) in [(0, 1.0), (480, 0.5), (960, 0.25), (1440, 0.125)] {
        assert!((y[at][0] - want).abs() < 1e-4, "at {at}: {} (want {want})", y[at][0]);
    }
    let between: f32 = y[1..480].iter().chain(&y[481..960]).map(|f| f[0].abs()).sum();
    assert!(between < 1e-4, "{between}");
    // Negative amount: every repeat flips.
    let y = through("Blocks.Feedback.new('fb', { amount = -50, delay = 10, chain = Chain.new { Blocks.Gain.new('g') } })", impulse(1000));
    assert!((y[480][0] + 0.5).abs() < 1e-4 && (y[960][0] - 0.25).abs() < 1e-4);
}

#[test]
fn feedback_loops_shorter_than_a_block_and_counts_the_chain_latency() {
    // 0.5 ms = 24 samples, shorter than a 32-frame sub-block.
    let y = through("Blocks.Feedback.new('fb', { amount = 50, delay = 0.5, chain = Chain.new { Blocks.Gain.new('g') } })", impulse(200));
    assert!((y[24][0] - 0.5).abs() < 1e-4 && (y[48][0] - 0.25).abs() < 1e-4, "{} {}", y[24][0], y[48][0]);
    // An oversampled block in the loop has latency L: the first output comes L late (reported),
    // the repeats still every 10 ms.
    let chain = "Blocks.Feedback.new('fb', { amount = 50, delay = 10, chain = Chain.new { Blocks.Gain.new('g', { oversampling = 2 }) } })";
    let lat = graph(chain).latency();
    assert!(lat > 0);
    let y = through(chain, impulse(2000));
    let first = (0..2000).max_by(|&a, &b| y[a][0].abs().total_cmp(&y[b][0].abs())).unwrap();
    let second = (first + 200..2000).max_by(|&a, &b| y[a][0].abs().total_cmp(&y[b][0].abs())).unwrap();
    assert_eq!(first, lat);
    assert_eq!(second - first, 480);
}

#[test]
fn feedback_stays_bounded_with_gain_in_the_loop() {
    let y = through("Blocks.Feedback.new('fb', { amount = 99, delay = 3, chain = Chain.new { Blocks.Gain.new('g', { db = 12 }) } })", sine(300.0, -6.0, 1.0));
    assert!(all_finite(&y));
    assert!(peak(&y, 0) < 4.0 * 2.5, "{}", peak(&y, 0));
}

// ---- detector chains (internal sidechain) -----------------------------------------------------

#[test]
fn a_detector_chain_decides_what_the_compressor_hears() {
    // A loud 80 Hz sine: compressed as is, left alone when the detector hears it high-passed.
    let x = sine(80.0, -6.0, 1.0);
    let plain = through("Blocks.Compressor.new('c', { threshold = -30, ratio = 8 })", x.clone());
    let keyed = through(
        "Blocks.Compressor.new('c', { threshold = -30, ratio = 8, detector_chain = Chain.new { Blocks.HighPass.new('sc', { freq = 1000, slope = 48 }) } })",
        x.clone(),
    );
    let gr = |y: &[Frame]| rms_db(&x[36_000..], 0) - rms_db(&y[36_000..], 0);
    assert!(gr(&plain) > 15.0, "{}", gr(&plain));
    assert!(gr(&keyed) < 1.0, "{}", gr(&keyed));
}

#[test]
fn every_dynamics_block_with_a_silent_key_leaves_the_audio_alone() {
    let x = sine(3000.0, -3.0, 0.5);
    // (A low-pass far below the sine: a Gain block would start at unity for its first sub-block.)
    let silent = "detector_chain = Chain.new { Blocks.LowPass.new('mute', { freq = 20, slope = 48 }) }";
    let boost = "detector_chain = Chain.new { Blocks.Gain.new('loud', { db = 24 }) }";
    for (block, opts) in [
        ("FETCompressor", "threshold = -40, ratio = 10, saturation = 0"),
        ("DeEsser", "freq = 2000, threshold = -40, range = 24"),
        ("DynamicEq", "freq = 3000, threshold = -40, range = 24"),
    ] {
        let y = through(&format!("Blocks.{block}.new('b', {{ {opts}, {silent} }})"), x.clone());
        let change = rms_db(&y[12_000..], 0) - rms_db(&x[12_000..], 0);
        assert!(change.abs() < 0.1, "{block}: {change} dB with a silent key");
        let y = through(&format!("Blocks.{block}.new('b', {{ {opts} }})"), x.clone());
        let change = rms_db(&y[12_000..], 0) - rms_db(&x[12_000..], 0);
        assert!(change < -3.0, "{block}: {change} dB unkeyed");
    }
    // The transient shaper lifts hits it hears; with a key without hits, it lifts none.
    let h = hits(0.6);
    let lifted = through("Blocks.Transient.new('t', { attack = 12 })", h.clone());
    let unheard = through(&format!("Blocks.Transient.new('t', {{ attack = 12, {silent} }})"), h.clone());
    let start = |y: &[Frame]| peak(&y[12_000..12_480], 0);
    assert!(start(&lifted) > 1.5 * start(&h), "{} vs {}", start(&lifted), start(&h));
    assert!(start(&unheard) <= start(&h) * 1.01, "{} vs {}", start(&unheard), start(&h));
    // A gate opens on a quiet signal when its key is loud.
    let quiet = sine(1000.0, -50.0, 0.5);
    let shut = through("Blocks.Gate.new('g', { threshold = -30 })", quiet.clone());
    let open = through(&format!("Blocks.Gate.new('g', {{ threshold = -30, {boost} }})"), quiet.clone());
    assert!(rms_db(&shut[12_000..], 0) < -90.0);
    assert!((rms_db(&open[12_000..], 0) - rms_db(&quiet[12_000..], 0)).abs() < 0.1);
}

#[test]
fn a_latent_detector_chain_delays_the_audio_to_match() {
    // An oversampled block in the key: the block reports its latency and the audio comes out
    // that much later, unchanged (nothing to compress).
    let chain = "Blocks.Compressor.new('c', { threshold = 0, lookahead = 1, detector_chain = Chain.new { Blocks.Gain.new('sc', { oversampling = 2 }) } })";
    let lat = graph(chain).latency();
    assert!(lat > 48, "{lat}");
    let x = sine(500.0, -20.0, 0.2);
    let y = through(chain, x.clone());
    assert!(y[lat..].iter().zip(&x).all(|(a, b)| (a[0] - b[0]).abs() < 1e-4));
}

#[test]
fn meters_in_a_detector_chain_come_after_the_block() {
    let p = load("Blocks.Compressor.new('c', { detector_chain = Chain.new { Blocks.Gain.new('sc', { db = -12 }), Blocks.Meter.new('key') } }), Blocks.Meter.new('out_m')", "");
    assert_eq!(p.meters, ["c", "key", "out_m"]);
    let mut g = Graph::build(&p, SR, &p.default_param_values());
    g.process_all(&[0.0; MACRO_SLOTS], &mut sine(1000.0, -6.0, 0.3));
    let key = g.meters()[1].load(Ordering::Relaxed);
    assert!((key - (-18.0 + 60.0) / 60.0).abs() < 0.02, "the key's meter hears the key: {key}");
}


// ---- taps (the open block's live data) --------------------------------------------------------

#[test]
fn the_open_blocks_tap_records_its_input_and_output() {
    let p = load("Blocks.Gain.new('g', { db = -6 }), Blocks.TransientSplit.new('ts', { attack = Chain.new() })", "");
    let mut g = Graph::build(&p, SR, &p.default_param_values());
    let taps = dsp::Taps::new();
    g.set_taps(taps.clone());
    let mut out = patch::TapData::default();
    // Nothing open: nothing records.
    g.process_all(&[0.0; MACRO_SLOTS], &mut sine(1000.0, -6.0, 0.1));
    taps.read(100, 100, &mut out);
    assert!(out.buckets.is_empty() && out.pairs.is_empty());
    // The gain's modal: 100 ms = 20 buckets of its input (−6 dB) and output (−12 dB).
    taps.subscribe(Some("g"));
    g.process_all(&[0.0; MACRO_SLOTS], &mut sine(1000.0, -6.0, 0.1));
    taps.read(100, 4000, &mut out);
    assert_eq!(out.buckets.len(), 20);
    let b = out.buckets[10];
    assert!((b.in_peak - 0.501).abs() < 0.01 && (b.out_peak - 0.251).abs() < 0.01, "{b:?}");
    assert!((b.in_hi - 0.501).abs() < 0.01 && (b.in_lo + 0.501).abs() < 0.01 && b.in_mean.abs() < 0.03, "{b:?}");
    assert!((790..=810).contains(&out.pairs.len()), "{}", out.pairs.len());
    // The split's modal: the attack part's peak rides along as `extra`.
    taps.subscribe(Some("ts"));
    g.process_all(&[0.0; MACRO_SLOTS], &mut hits(0.5));
    taps.read(100, 0, &mut out);
    let most = out.buckets.iter().fold(0.0f32, |m, b| m.max(b.extra));
    assert!(most > 0.1, "{most}");
}

#[test]
fn tape_speed_moves_the_head_bump_and_the_top() {
    // Quiet, so the saturation stays linear: the response relative to 1 kHz is the bump and the
    // roll-off alone.
    for (k, speed) in ["7.5 ips", "15 ips", "30 ips"].iter().enumerate() {
        let (bump_hz, bump_db, top) = dsp::TAPE_SPEEDS[k];
        let block = format!("Blocks.Tape.new('t', {{ drive = 0, speed = '{speed}' }})");
        let at = |hz: f32| tone_db(&through(&block, sine(hz, -40.0, 0.5)), hz, 0);
        let mid = at(1000.0);
        let bump = at(bump_hz) - mid;
        assert!((bump - bump_db).abs() < 1.0, "{speed}: bump {bump:.2} dB at {bump_hz} Hz, want {bump_db}");
        // The bump is the peak of the lows: an octave either side is lower.
        assert!(at(bump_hz * 2.0) - mid < bump && at(bump_hz / 2.0) - mid < bump, "{speed}: no peak at {bump_hz} Hz");
        // A one-pole roll-off: −3 dB at its corner.
        let rolled = at(top.min(20_000.0)) - mid;
        assert!((-4.5..=-1.5).contains(&rolled), "{speed}: {rolled:.2} dB at {top} Hz");
    }
    // Slower tape is darker.
    let hi = |speed: &str| tone_db(&through(&format!("Blocks.Tape.new('t', {{ drive = 0, speed = '{speed}' }})"), sine(8000.0, -40.0, 0.5)), 8000.0, 0);
    assert!(hi("7.5 ips") < hi("15 ips") - 1.0 && hi("15 ips") < hi("30 ips"));
}

#[test]
fn noise_is_at_its_level_and_off_is_silent() {
    let quiet = vec![[0.0f32; 2]; (SR * 2.0) as usize];
    for color in ["White", "Pink"] {
        let y = through(&format!("Blocks.Noise.new('n', {{ level = -40, color = '{color}' }})"), quiet.clone());
        for ch in 0..2 {
            let level = rms_db(&y[(SR * 0.5) as usize..], ch);
            assert!((level + 40.0).abs() < 1.0, "{color}, channel {ch}: {level:.2} dB RMS");
        }
        // Each channel its own noise: not the same signal.
        let same = y.iter().filter(|f| (f[0] - f[1]).abs() < 1e-9).count();
        assert!(same < y.len() / 100, "{color}: channels identical");
    }
    let y = through("Blocks.Noise.new('n', { level = -90 })", quiet.clone());
    assert!(y.iter().all(|f| f[0] == 0.0 && f[1] == 0.0), "off must be exactly silent");
}

#[test]
fn pink_noise_falls_three_db_per_octave() {
    let quiet = vec![[0.0f32; 2]; (SR * 4.0) as usize];
    let y = through("Blocks.Noise.new('n', { level = -30, color = 'Pink' })", quiet);
    // Average power in a third-octave around each frequency (Goertzel at a few frequencies).
    let band = |hz: f32| -> f32 {
        let ks = [0.9f32, 0.95, 1.0, 1.05, 1.1];
        let p: f32 = ks.iter().map(|k| 10f32.powf(tone_db(&y[(SR * 0.5) as usize..], hz * k, 0) / 10.0)).sum::<f32>() / ks.len() as f32;
        10.0 * p.log10()
    };
    let slope = (band(4000.0) - band(250.0)) / 4.0; // 4 octaves
    assert!((slope + 3.0).abs() < 1.0, "{slope:.2} dB/octave");
}

#[test]
fn noise_follows_the_signal() {
    let quiet = vec![[0.0f32; 2]; (SR * 1.0) as usize];
    let full = "Blocks.Noise.new('n', { level = -40, follow = 100 })";
    // Following fully: no signal, no noise.
    let y = through(full, quiet.clone());
    assert!(rms_db(&y[(SR * 0.5) as usize..], 0) < -90.0);
    // Under a −6 dBFS tone it is at its level (the tone itself is far above, so measure next to it).
    let x = sine(100.0, -6.0, 1.0);
    let with = through(full, x.clone());
    let added: Vec<Frame> = with.iter().zip(&x).map(|(a, b)| [a[0] - b[0], a[1] - b[1]]).collect();
    let level = rms_db(&added[(SR * 0.5) as usize..], 0);
    assert!((level + 40.0).abs() < 1.5, "{level:.2} dB RMS under the tone");
}

/// RT60 of an impulse response (left channel) by Schroeder's backward integration: the time from
/// −5 to −25 dB on the energy decay curve, times 3.
fn rt60(ir: &[Frame]) -> f32 {
    let mut edc: Vec<f64> = ir.iter().map(|f| (f[0] as f64).powi(2)).collect();
    for i in (0..edc.len() - 1).rev() {
        edc[i] += edc[i + 1];
    }
    let total = edc[0].max(1e-30);
    let db = |i: usize| 10.0 * (edc[i] / total).max(1e-30).log10();
    let at = |level: f64| (0..edc.len()).find(|&i| db(i) <= level).unwrap_or(edc.len()) as f32 / SR;
    3.0 * (at(-25.0) - at(-5.0))
}

fn reverb_ir(algorithm: &str, decay: f32, secs: f32) -> Vec<Frame> {
    through(
        &format!("Blocks.Reverb.new('r', {{ algorithm = '{algorithm}', decay = {decay}, damping = 0, mix = 100, size = 50 }})"),
        impulse((SR * secs) as usize),
    )
}

#[test]
fn every_reverb_algorithm_decays_as_long_as_its_knob_says() {
    for algorithm in ["Room", "Plate", "Spring"] {
        for decay in [1.0f32, 2.5] {
            let ir = reverb_ir(algorithm, decay, decay * 2.0 + 0.5);
            assert!(all_finite(&ir), "{algorithm}: not finite");
            let t = rt60(&ir);
            assert!((t - decay).abs() <= 0.15 * decay, "{algorithm}: RT60 {t:.2} s for a decay of {decay} s");
        }
    }
}

/// When a frequency's energy arrives: the centre of the energy of the tone's band in the first
/// `window` of the response (a short band-pass by Goertzel over sliding windows).
fn arrival(ir: &[Frame], hz: f32, window: usize) -> f32 {
    let w = 256;
    let mut best = (0.0f32, 0.0f32);
    let mut sum = (0.0f32, 0.0f32);
    for start in (0..window.saturating_sub(w)).step_by(32) {
        let seg: Vec<Frame> = ir[start..start + w].to_vec();
        let e = 10f32.powf(tone_db(&seg, hz, 0) / 10.0);
        sum.0 += e * (start + w / 2) as f32;
        sum.1 += e;
        if e > best.1 {
            best = ((start + w / 2) as f32, e);
        }
    }
    sum.0 / sum.1.max(1e-30) / SR
}

#[test]
fn the_spring_chirps_and_the_plate_does_not() {
    // The first pass through the spring (before the loop brings it back): the highs come later.
    let first = (0.025 * SR) as usize;
    let spring = reverb_ir("Spring", 2.0, 0.2);
    let lag = arrival(&spring, 3500.0, first) - arrival(&spring, 500.0, first);
    assert!(lag > 0.004, "spring: 3.5 kHz arrives {:.1} ms after 500 Hz, want a chirp", lag * 1000.0);
    // The plate is dense and not dispersive like that.
    let plate = reverb_ir("Plate", 2.0, 0.2);
    let window = (0.05 * SR) as usize;
    let lag = arrival(&plate, 3500.0, window) - arrival(&plate, 500.0, window);
    assert!(lag.abs() < 0.004, "plate: {:.1} ms between highs and lows", lag * 1000.0);
}

#[test]
fn switching_the_reverb_algorithm_does_not_click() {
    // A held tone into the reverb; the algorithm changes mid-way: no jump bigger than the tone's.
    let p = load("Blocks.Reverb.new('r', { algorithm = 'Room', mix = 50, decay = 2 })", "");
    let alg = p.param_index("r.algorithm").unwrap();
    let mut free = p.default_param_values();
    let mut g = Graph::build(&p, SR, &free);
    let mut x = sine(220.0, -12.0, 1.0);
    let half = x.len() / 2;
    let (a, b) = x.split_at_mut(half);
    g.process_all(&[0.0; MACRO_SLOTS], a);
    free[alg] = 1.0;
    g.free_values()[alg].store(1.0, Ordering::Relaxed);
    g.process_all(&[0.0; MACRO_SLOTS], b);
    let max_step = x.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0f32, f32::max);
    let tone_step = 0.25 * std::f32::consts::TAU * 220.0 / SR * 2.5; // the tone's own slope, with room for the reverb
    assert!(max_step < tone_step, "a jump of {max_step:.4} (tone slope {tone_step:.4})");
}

/// Programme-like test material: a kick every half second, a noisy snare between, a chord, at
/// roughly `db` dBFS RMS. Stereo, a little different left and right.
fn music(db: f32, secs: f32) -> Vec<Frame> {
    let mut s: u32 = 0x2468_ace1;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let raw: Vec<Frame> = (0..(secs * SR) as usize)
        .map(|i| {
            let t = i as f32 / SR;
            let beat = t % 0.5;
            let kick = (std::f32::consts::TAU * (50.0 + 120.0 * (-beat * 40.0).exp()) * beat).sin() * (-beat * 9.0).exp();
            let sn = (t + 0.25) % 0.5;
            let snare = rnd() * (-sn * 22.0).exp() * 0.5;
            let chord = |d: f32| [220.0f32, 277.18, 329.63].iter().map(|f| 0.08 * (2.0 * ((f * d * t) % 1.0) - 1.0)).sum::<f32>();
            [kick + snare * 0.9 + chord(1.0), kick + snare * 1.1 + chord(1.004)]
        })
        .collect();
    let rms = (raw.iter().map(|f| (f[0] * f[0] + f[1] * f[1]) * 0.5).sum::<f32>() / raw.len() as f32).sqrt();
    let g = 10f32.powf(db / 20.0) / rms;
    raw.into_iter().map(|f| [f[0] * g, f[1] * g]).collect()
}

/// libebur128's reading of `x`: (integrated LUFS of the last `secs`, true peak dBTP of all of it).
fn ebu(x: &[Frame], secs: f32) -> (f64, f64) {
    let read = |x: &[Frame]| {
        let mut e = ebur128::EbuR128::new(2, SR as u32, ebur128::Mode::I | ebur128::Mode::TRUE_PEAK).unwrap();
        let flat: Vec<f32> = x.iter().flat_map(|f| *f).collect();
        e.add_frames_f32(&flat).unwrap();
        e
    };
    let tail = read(&x[x.len() - (secs * SR) as usize..]);
    let all = read(x);
    let tp = all.true_peak(0).unwrap().max(all.true_peak(1).unwrap());
    (tail.loudness_global().unwrap(), 20.0 * tp.log10())
}

#[test]
fn true_peak_limiting_keeps_the_peaks_between_samples_under_the_ceiling() {
    // Loud material plus a quarter-rate sine whose samples all miss its crest.
    let mut x = music(-8.0, 3.0);
    for (i, f) in x.iter_mut().enumerate() {
        let s = 0.9 * (std::f32::consts::TAU * 0.25 * i as f32 + std::f32::consts::FRAC_PI_4).sin();
        f[0] += s;
        f[1] += s;
    }
    let plain = through("Blocks.Limiter.new('l', { ceiling = -1 })", x.clone());
    let tp = through("Blocks.Limiter.new('l', { ceiling = -1, true_peak = true })", x.clone());
    let (_, plain_tp) = ebu(&plain, 1.0);
    let (_, tp_tp) = ebu(&tp, 1.0);
    assert!(plain_tp > -0.5, "the sample-peak limiter should let inter-sample peaks through ({plain_tp:.2} dBTP)");
    assert!(tp_tp <= -1.0, "true-peak limiter: {tp_tp:.2} dBTP over a -1 dB ceiling");
}

#[test]
fn auto_gain_lands_on_its_target_even_through_a_limiter() {
    for target in [-14.0f64, -8.0] {
        let x = music(-24.0, 14.0);
        let y = through(
            &format!("Blocks.AutoGain.new('a', {{ target = {target}, chain = Chain.new {{ Blocks.Limiter.new('l', {{ ceiling = -1, true_peak = true }}) }} }})"),
            x,
        );
        let (lufs, tp) = ebu(&y, 5.0);
        assert!((lufs - target).abs() <= 1.0, "target {target}: landed at {lufs:.2} LUFS");
        assert!(tp <= -0.9, "target {target}: true peak {tp:.2} dBTP");
    }
}

#[test]
fn auto_gain_holds_through_silence() {
    let mut x = music(-30.0, 8.0);
    let loud_end = x.len();
    x.extend(vec![[0.0; 2]; (4.0 * SR) as usize]);
    x.extend(music(-30.0, 2.0));
    let y = through("Blocks.AutoGain.new('a', { target = -14, chain = Chain.new() })", x);
    // The same material before and after the pause comes out at the same level: no surge.
    let before = rms_db(&y[loud_end - (1.0 * SR) as usize..loud_end], 0);
    let after_start = y.len() - (2.0 * SR) as usize;
    let after = rms_db(&y[after_start..after_start + (0.5 * SR) as usize], 0);
    assert!((after - before).abs() < 2.0, "before the pause {before:.1} dB, after {after:.1} dB");
}

#[test]
fn loudness_meter_reads_lufs_and_true_peak() {
    let g = |measure: &str, x: Vec<Frame>| {
        let mut g = graph(&format!("Blocks.LoudnessMeter.new('m', {{ measure = '{measure}' }})"));
        let mut y = x;
        g.process_all(&[0.0; MACRO_SLOTS], &mut y);
        g.meters()[0].load(Ordering::Relaxed) * 60.0 - 60.0
    };
    // A 1 kHz sine at -20 dBFS peak on both channels reads about -20 LUFS (K-weighting +0.7 dB,
    // two channels +3 dB, the sine's RMS -3 dB, the standard's -0.691).
    let lufs = g("short_term", sine(1000.0, -20.0, 4.0));
    assert!((lufs + 20.0).abs() < 0.5, "{lufs:.2} LUFS");
    let tp = g("true_peak", sine(1000.0, -6.0, 0.5));
    assert!((tp + 6.0).abs() < 0.5, "{tp:.2} dBTP");
}
