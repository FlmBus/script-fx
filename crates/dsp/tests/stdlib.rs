//! The standard library's promises (docs/research/stdlib.md): each factory patch, at its default
//! macro settings unless a test says otherwise, does what it says, measured on test signals.

use std::path::Path;

use dsp::{Frame, Graph};
use patch::{MACRO_SLOTS, Patch};

const SR: f32 = 48_000.0;

fn load(name: &str) -> Patch {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../patches").join(name);
    Patch::load(&dir).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The patch's macros at their defaults, with some set by id.
fn macros(p: &Patch, set: &[(&str, f32)]) -> [f32; MACRO_SLOTS] {
    let mut m = [0.0; MACRO_SLOTS];
    for (i, v) in m.iter_mut().enumerate().take(p.macros.len()) {
        *v = p.macro_default(i);
    }
    for (id, v) in set {
        m[p.macro_index(id).unwrap_or_else(|| panic!("no macro {id}"))] = *v;
    }
    m
}

/// Runs `x` through the patch (fresh graph) and returns the output, latency removed.
fn run(p: &Patch, set: &[(&str, f32)], x: &[Frame]) -> Vec<Frame> {
    let mut g = Graph::build(p, SR, &p.default_param_values());
    g.set_transport(Some(120.0), None);
    let lat = g.latency();
    let mut y = x.to_vec();
    y.extend(std::iter::repeat_n([0.0; 2], lat));
    g.process_all(&macros(p, set), &mut y);
    y.drain(..lat);
    y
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

/// White noise (fixed seed), mono on both channels.
fn noise(db: f32, secs: f32) -> Vec<Frame> {
    let a = 10f32.powf(db / 20.0) * 3f32.sqrt(); // uniform: RMS = amplitude / √3
    let mut s: u32 = 0x1234_5678;
    (0..(secs * SR) as usize)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            let x = a * (s as f32 / u32::MAX as f32 * 2.0 - 1.0);
            [x, x]
        })
        .collect()
}

fn rms_db(x: &[Frame]) -> f32 {
    let p = x.iter().map(|f| (f[0] * f[0] + f[1] * f[1]) * 0.5).sum::<f32>() / x.len().max(1) as f32;
    10.0 * p.max(1e-20).log10()
}

/// Level (dB, as RMS) of one frequency in the left channel: a single-bin DFT.
fn tone_db(x: &[Frame], freq: f32) -> f32 {
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (i, f) in x.iter().enumerate() {
        let w = std::f64::consts::TAU * freq as f64 * i as f64 / SR as f64;
        re += f[0] as f64 * w.cos();
        im += f[0] as f64 * w.sin();
    }
    let amp = 2.0 * (re * re + im * im).sqrt() / x.len() as f64;
    20.0 * (amp / std::f64::consts::SQRT_2).max(1e-12).log10() as f32
}

/// The second half of a signal (envelopes and filters settled).
fn tail(x: &[Frame]) -> &[Frame] {
    &x[x.len() / 2..]
}

// ---------------------------------------------------------------- Air

#[test]
fn air_at_zero_is_the_input() {
    let p = load("air");
    let x = noise(-18.0, 0.5);
    let y = run(&p, &[("air", 0.0), ("sparkle", 0.0), ("smooth", 0.0)], &x);
    let diff: Vec<Frame> = x.iter().zip(&y).map(|(a, b)| [a[0] - b[0], a[1] - b[1]]).collect();
    assert!(rms_db(&diff) < rms_db(&x) - 60.0, "residual {} dB", rms_db(&diff) - rms_db(&x));
}

#[test]
fn air_adds_highs_and_leaves_the_lows() {
    let p = load("air");
    for (freq, min, max) in [(200.0, -0.5, 0.5), (12_000.0, 2.0, 12.0)] {
        let x = sine(freq, -18.0, 0.5);
        let gain = rms_db(tail(&run(&p, &[], &x))) - rms_db(tail(&x));
        assert!((min..=max).contains(&gain), "{freq} Hz: {gain:.2} dB");
    }
}

#[test]
fn air_sparkle_makes_harmonics_of_the_highs_only() {
    let p = load("air");
    // a 3 kHz tone at full sparkle and the lowest focus: harmonics at 9 kHz appear
    let y = run(&p, &[("sparkle", 1.0), ("focus", 0.0), ("air", 0.0), ("smooth", 0.0)], &sine(3000.0, -12.0, 0.5));
    let h3 = tone_db(tail(&y), 9000.0) - tone_db(tail(&y), 3000.0);
    assert!(h3 > -50.0, "3rd harmonic {h3:.1} dB below the tone");
    // a 200 Hz tone: no harmonics (the exciter hears only the highs)
    let y = run(&p, &[("sparkle", 1.0), ("focus", 0.0), ("air", 0.0), ("smooth", 0.0)], &sine(200.0, -12.0, 0.5));
    let h3 = tone_db(tail(&y), 600.0) - tone_db(tail(&y), 200.0);
    assert!(h3 < -70.0, "a low tone got dirty: {h3:.1} dB");
}

// ---------------------------------------------------------------- Bleed Gate

/// Silence, then a decaying burst at `freq`, `db` loud, every 250 ms.
fn hits(freq: f32, db: f32, secs: f32) -> Vec<Frame> {
    let a = 10f32.powf(db / 20.0);
    (0..(secs * SR) as usize)
        .map(|i| {
            let t = (i as f32 / SR) % 0.25;
            let x = a * (-t * 25.0).exp() * (std::f32::consts::TAU * freq * t).sin();
            [x, x]
        })
        .collect()
}

#[test]
fn bleed_gate_opens_for_the_snare_not_the_hat() {
    let p = load("bleed-gate");
    let snare = hits(200.0, -20.0, 1.0);
    let hat = hits(9000.0, -10.0, 1.0);
    // half a second of silence first: the gate starts open and settles closed, as on a real track
    let through = |x: &[Frame]| {
        let mut padded = vec![[0.0; 2]; (SR * 0.5) as usize];
        padded.extend_from_slice(x);
        let y = run(&p, &[], &padded);
        rms_db(&y[(SR * 0.5) as usize..]) - rms_db(x)
    };
    let (s, h) = (through(&snare), through(&hat));
    assert!(s > -3.0, "snare should pass: {s:.1} dB");
    assert!(h < -20.0, "hi-hat should stay out: {h:.1} dB");
}

// ---------------------------------------------------------------- Tamer

#[test]
fn tamer_cuts_a_loud_resonance_and_leaves_a_quiet_one() {
    let p = load("tamer");
    let f = 2000.0 * 4f32.powf(3.0 / 7.0); // on band 4
    let loud = sine(f, -6.0, 1.0);
    let cut = rms_db(tail(&run(&p, &[], &loud))) - rms_db(tail(&loud));
    assert!(cut < -4.0, "a loud resonance: {cut:.1} dB");
    let quiet = sine(f, -45.0, 1.0);
    let kept = rms_db(tail(&run(&p, &[], &quiet))) - rms_db(tail(&quiet));
    assert!(kept > -1.0, "a quiet one: {kept:.1} dB");
    let low = sine(200.0, -6.0, 1.0);
    let low_kept = rms_db(tail(&run(&p, &[], &low))) - rms_db(tail(&low));
    assert!(low_kept.abs() < 0.5, "below the range: {low_kept:.1} dB");
}

// ---------------------------------------------------------------- Bus Glue

#[test]
fn bus_glue_is_gentle_at_its_defaults() {
    let p = load("bus-glue");
    let x = noise(-16.0, 2.0);
    let change = rms_db(tail(&run(&p, &[], &x))) - rms_db(tail(&x));
    assert!(change.abs() < 3.0, "level change {change:.1} dB");
}

#[test]
fn bus_glue_compresses_less_on_the_kick() {
    // equal levels: the detector hears 40 Hz high-passed, so it squeezes the low tone less
    let p = load("bus-glue");
    let gain = |freq: f32| {
        let x = sine(freq, -6.0, 1.5);
        rms_db(tail(&run(&p, &[("glue", 1.0), ("warmth", 0.0), ("width", 0.5), ("tilt", 0.5)], &x))) - rms_db(tail(&x))
    };
    let (kick, mids) = (gain(40.0), gain(1000.0));
    assert!(kick > mids + 3.0, "40 Hz {kick:.1} dB, 1 kHz {mids:.1} dB");
}

#[test]
fn bus_glue_keeps_the_lows_mono() {
    let p = load("bus-glue");
    // a 50 Hz tone in the left channel only: its side part is removed, both sides end up equal
    let x: Vec<Frame> = sine(50.0, -12.0, 1.0).into_iter().map(|f| [f[0], 0.0]).collect();
    let y = run(&p, &[("glue", 0.0)], &x);
    let (l, r) = (tail(&y).iter().map(|f| f[0] * f[0]).sum::<f32>(), tail(&y).iter().map(|f| f[1] * f[1]).sum::<f32>());
    let diff_db = 10.0 * (l / r).log10();
    assert!(diff_db.abs() < 1.0, "L/R differ by {diff_db:.1} dB");
}

// ---------------------------------------------------------------- Vocal Chain

#[test]
fn vocal_chain_evens_out_the_level() {
    let p = load("vocal-chain");
    let level = |db: f32| {
        let x = sine(1000.0, db, 2.0);
        rms_db(tail(&run(&p, &[], &x)))
    };
    let swing = level(-10.0) - level(-30.0);
    assert!(swing < 14.0, "a 20 dB swing comes out as {swing:.1} dB");
}

#[test]
fn vocal_chain_tames_sibilance() {
    // what De-ess (at its default, against off) does to a loud "s" and to the voice
    let p = load("vocal-chain");
    let effect = |freq: f32| {
        let x = sine(freq, -14.0, 1.0);
        rms_db(tail(&run(&p, &[], &x))) - rms_db(tail(&run(&p, &[("deess", 0.0)], &x)))
    };
    let (ess, voice) = (effect(7500.0), effect(1000.0));
    assert!(ess < -3.0, "7.5 kHz: {ess:.1} dB"); // gentle by default; the compressors after it give some back
    assert!(voice.abs() < 0.5, "1 kHz: {voice:.1} dB");
}

// ---------------------------------------------------------------- Throw Delay

#[test]
fn throw_delay_echoes_on_the_beat_and_darker_each_time() {
    let p = load("throw-delay");
    // a click: at 120 BPM a quarter note is 500 ms
    let mut x = vec![[0.0; 2]; (SR * 2.2) as usize];
    for (i, f) in x.iter_mut().take(48).enumerate() {
        let v = if i % 2 == 0 { 0.9 } else { -0.9 }; // broadband
        *f = [v, v];
    }
    let y = run(&p, &[("throw", 1.0), ("repeats", 0.6)], &x);
    let window = |at: f32| {
        let s = (at * SR) as usize;
        &y[s.saturating_sub(480)..s + 2400]
    };
    let energy = |w: &[Frame]| w.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>();
    let first = window(0.5);
    let gap = window(0.25);
    assert!(energy(first) > 100.0 * energy(gap), "an echo at 500 ms");
    // brightness: the share of the energy in the first difference (high frequencies)
    let bright = |w: &[Frame]| {
        let d: f32 = w.windows(2).map(|p| (p[1][0] - p[0][0]).powi(2) + (p[1][1] - p[0][1]).powi(2)).sum();
        d / energy(w).max(1e-20)
    };
    let (b1, b2) = (bright(window(0.5)), bright(window(1.5)));
    assert!(b2 < b1 * 0.8, "repeat 3 ({b2:.4}) not darker than repeat 1 ({b1:.4})");
}

#[test]
fn throw_delay_time_steps_through_note_lengths() {
    let p = load("throw-delay");
    let time = p.macro_index("time").unwrap();
    assert!((p.macro_default(time) - 6.0 / 9.0).abs() < 1e-3, "starts on the quarter note: {}", p.macro_default(time));
    // Time at its left end: a sixteenth, 125 ms at 120 BPM
    let mut x = vec![[0.0; 2]; (SR * 0.5) as usize];
    x[0] = [0.9, 0.9];
    let y = run(&p, &[("throw", 1.0), ("time", 0.0), ("repeats", 0.0)], &x);
    let peak = y.iter().enumerate().skip(100).max_by(|a, b| a.1[0].abs().max(a.1[1].abs()).total_cmp(&b.1[0].abs().max(b.1[1].abs()))).unwrap().0;
    let ms = peak as f32 / SR * 1000.0;
    assert!((ms - 125.0).abs() < 3.0, "first echo at {ms:.1} ms");
}

// ---------------------------------------------------------------- all of them

// ---------------------------------------------------------------- Tape Machine

/// Tape Machine with everything but `set` clean: no drive, wobble, hiss or age.
fn tape_clean<'a>(set: &[(&'a str, f32)]) -> Vec<(&'a str, f32)> {
    let mut all = vec![("drive", 0.0), ("wow_flutter", 0.0), ("hiss", 0.0), ("age", 0.0)];
    all.extend_from_slice(set);
    all
}

#[test]
fn tape_machine_head_bump_follows_the_speed() {
    let p = load("tape-machine");
    for (k, speed) in [0.0, 0.5, 1.0].into_iter().enumerate() {
        let (bump_hz, bump_db, _) = dsp::TAPE_SPEEDS[k];
        let at = |hz: f32| tone_db(tail(&run(&p, &tape_clean(&[("speed", speed)]), &sine(hz, -40.0, 1.0))), hz);
        let bump = at(bump_hz) - at(1000.0);
        assert!((bump - bump_db).abs() < 1.0, "speed {speed}: {bump:.2} dB at {bump_hz} Hz, want {bump_db}");
    }
}

#[test]
fn tape_machine_hiss_at_zero_is_silent_and_up_is_heard() {
    let p = load("tape-machine");
    let silence = vec![[0.0f32; 2]; (SR * 0.5) as usize];
    let y = run(&p, &[("hiss", 0.0)], &silence);
    assert!(y.iter().all(|f| f[0] == 0.0 && f[1] == 0.0), "hiss at 0 must be silent");
    let y = run(&p, &[("hiss", 1.0)], &silence);
    let level = rms_db(tail(&y));
    assert!(level > -70.0 && level < -45.0, "hiss up on silence: {level:.1} dB");
}

#[test]
fn tape_machine_drive_adds_colour_not_level() {
    let p = load("tape-machine");
    let x = noise(-18.0, 1.0);
    let level = |drive: f32| rms_db(tail(&run(&p, &tape_clean(&[("drive", drive)]), &x)));
    let change = level(1.0) - level(0.0);
    assert!(change.abs() < 2.5, "Drive 0 → 1 changes the level by {change:.1} dB");
}

// ---------------------------------------------------------------- Room / Plate / Spring

/// RT60 (left channel) by Schroeder's backward integration: −5 to −25 dB, times 3.
fn rt60(ir: &[Frame]) -> f32 {
    let mut edc: Vec<f64> = ir.iter().map(|f| (f[0] as f64).powi(2)).collect();
    for i in (0..edc.len() - 1).rev() {
        edc[i] += edc[i + 1];
    }
    let total = edc[0].max(1e-30);
    let at = |level: f64| (0..edc.len()).find(|&i| 10.0 * (edc[i] / total).max(1e-30).log10() <= level).unwrap_or(edc.len()) as f32 / SR;
    3.0 * (at(-25.0) - at(-5.0))
}

fn impulse(secs: f32) -> Vec<Frame> {
    let mut x = vec![[0.0f32; 2]; (secs * SR) as usize];
    x[0] = [1.0, 1.0];
    x
}

#[test]
fn reverb_mix_at_zero_is_the_input_and_full_is_only_the_reverb() {
    let p = load("room-plate-spring");
    let x = noise(-12.0, 0.5);
    let y = run(&p, &[("mix", 0.0)], &x);
    assert!(y.iter().zip(&x).all(|(a, b)| (a[0] - b[0]).abs() < 1e-5), "Mix 0 must be the input");
    // On a send: the impulse itself doesn't come through, only the reverb after its pre-delay.
    let y = run(&p, &[("mix", 1.0), ("predelay", 0.2)], &impulse(0.1));
    let before = y[..(0.02 * SR) as usize].iter().fold(0.0f32, |m, f| m.max(f[0].abs()));
    assert!(before < 0.01, "dry signal on a send: {before}");
}

#[test]
fn reverb_decay_follows_the_macro_for_every_type() {
    let p = load("room-plate-spring");
    for (ty, name) in [(0.0, "Room"), (0.5, "Plate"), (1.0, "Spring")] {
        for decay in [0.3f32, 0.6] {
            let want = 0.3 * (8.0f32 / 0.3).powf(decay);
            let ir = run(&p, &[("type", ty), ("decay", decay), ("mix", 1.0), ("tone", 1.0), ("predelay", 0.0)], &impulse(want * 2.0 + 0.5));
            let t = rt60(&ir);
            assert!((t - want).abs() <= 0.2 * want, "{name}: RT60 {t:.2} s for {want:.2} s");
        }
    }
}

#[test]
fn reverb_ducks_while_the_input_plays() {
    let p = load("room-plate-spring");
    let x = sine(440.0, -12.0, 1.5);
    // The reverb alone (Mix 1) while the tone holds: quieter with Duck up.
    let level = |duck: f32| rms_db(tail(&run(&p, &[("duck", duck), ("mix", 1.0)], &x)));
    let drop = level(0.0) - level(1.0);
    assert!(drop > 6.0, "Duck pulls the reverb down by only {drop:.1} dB");
}

// ---------------------------------------------------------------- Master

/// Programme-like material: a kick every half second, a noisy snare between, a chord, at about
/// `db` dBFS RMS; a little different left and right.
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

/// libebur128: integrated LUFS of the last `secs`, and the true peak (dBTP) of all of `x`.
fn ebu(x: &[Frame], secs: f32) -> (f64, f64) {
    let read = |x: &[Frame]| {
        let mut e = ebur128::EbuR128::new(2, SR as u32, ebur128::Mode::I | ebur128::Mode::TRUE_PEAK).unwrap();
        let flat: Vec<f32> = x.iter().flat_map(|f| *f).collect();
        e.add_frames_f32(&flat).unwrap();
        e
    };
    let tail = read(&x[x.len() - (secs * SR) as usize..]);
    let all = read(x);
    (tail.loudness_global().unwrap(), 20.0 * all.true_peak(0).unwrap().max(all.true_peak(1).unwrap()).log10())
}

#[test]
fn master_lands_every_style_on_its_target_under_its_ceiling() {
    let p = load("master");
    let x = music(-24.0, 12.0);
    for snap in &p.snapshots {
        let set: Vec<(&str, f32)> = snap.macros.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        let m = macros(&p, &set);
        let target = -20.0 + 14.0 * m[p.macro_index("loudness").unwrap()] as f64;
        let ceiling = -3.0 + 2.9 * m[p.macro_index("ceiling").unwrap()] as f64;
        let y = run(&p, &set, &x);
        let (lufs, tp) = ebu(&y, 5.0);
        assert!((lufs - target).abs() <= 1.0, "{}: {lufs:.2} LUFS for a target of {target:.1}", snap.name);
        assert!(tp <= ceiling + 0.05, "{}: true peak {tp:.2} dBTP over the {ceiling:.2} ceiling", snap.name);
    }
}

#[test]
fn every_factory_snapshot_loads_and_differs_from_init() {
    for name in ["air", "bleed-gate", "tamer", "bus-glue", "vocal-chain", "throw-delay", "tape-machine", "room-plate-spring", "master"] {
        let p = load(name);
        assert!(p.snapshots.len() >= 3, "{name}: {} snapshots", p.snapshots.len());
        let x = noise(-14.0, 0.5);
        for snap in &p.snapshots {
            // the snapshot's macros, and its knob values as the free values
            let set: Vec<(&str, f32)> = snap.macros.iter().map(|(k, v)| (k.as_str(), *v)).collect();
            let mut free = p.default_param_values();
            for (id, v) in &snap.params {
                free[p.param_index(id).unwrap_or_else(|| panic!("{name}/{}: no param {id}", snap.name))] = *v;
            }
            let mut g = Graph::build(&p, SR, &free);
            g.set_transport(Some(120.0), None);
            let mut y = x.clone();
            y.extend(std::iter::repeat_n([0.0; 2], g.latency()));
            g.process_all(&macros(&p, &set), &mut y);
            y.drain(..g.latency());
            assert!(y.iter().all(|f| f[0].is_finite() && f[0].abs() < 4.0), "{name}/{}: blew up", snap.name);
            // it changes something: a macro off its default, or a knob off its start
            let moved = snap.macros.iter().any(|(id, v)| (p.macro_default(p.macro_index(id).unwrap()) - v).abs() > 0.01)
                || snap.params.iter().any(|(id, v)| (p.params[p.param_index(id).unwrap()].default_plain() - v).abs() > 1e-3);
            assert!(moved, "{name}/{}: the same as Init", snap.name);
        }
    }
}

#[test]
fn every_factory_patch_is_quiet_on_silence_and_finite_on_noise() {
    for name in ["air", "bleed-gate", "tamer", "bus-glue", "vocal-chain", "throw-delay", "tape-machine", "room-plate-spring", "master", "visualizer"] {
        let p = load(name);
        let y = run(&p, &[], &vec![[0.0; 2]; 4800]);
        assert!(y.iter().all(|f| f[0].abs() < 1e-6 && f[1].abs() < 1e-6), "{name}: noise out of silence");
        let y = run(&p, &[], &noise(-6.0, 0.5));
        assert!(y.iter().all(|f| f[0].is_finite() && f[1].is_finite() && f[0].abs() < 4.0), "{name}: blew up");
    }
}
