# The standard library: the factory patches

_Decided 2026-11-29 (Flemming). The factory patches are the **standard library**: real tools you
would leave on a track, which also show what ScriptFX can do. Ten patches at most, plus the
Visualizer. Ideas were picked by the job they do, not by what the engine could already build: what
is missing is listed per patch and becomes the roadmap (see "What it needs" at the end)._

## The set

| Patch | The job | What it shows |
|---|---|---|
| **Air** | sparkle for dull vocals, overheads, acoustic guitar: new harmonics in the highs only, plus an air shelf | parallel processing on one band |
| **Bleed Gate** | a drum-mic gate that opens for its own drum, not for the hi-hat or the kick next to it | the detector chain: the gate listens to a filtered copy |
| **Vocal Chain** | clean-up, de-ess, level, compress, tone, warmth on a lead or backing vocal | macros named for the result, each moving many knobs; styles as snapshots |
| **Bus Glue** | the gentle set-and-forget mix-bus chain | a patch that is right at its defaults |
| **Master** | finish a track to a loudness target | the analysis loop: Listen → the AI tunes it; a surface with loudness over time |
| **Throw Delay** | synced echoes that get darker and dirtier, ducked while the singer sings; a Throw macro to automate | processing inside the echo loop; ducking by the Follow modulator |
| **Room / Plate / Spring** | one reverb patch, three characters; for sends and inserts | the same patch, very different spaces (snapshots); synced pre-delay |
| **Tape Machine** | tape colour for drums, buses, anything: head bump, wow/flutter, hiss, compression | Tape Glow grown up; reels and VU meters on its surface |
| **Tamer** | calms harsh resonances in vocals, cymbals, guitars | a loop in the code makes eight dynamic EQ bands, each listening to its own range |
| **In Key** | resonators tuned to the song's key: drums and noise become tonal | music theory in code ("D minor" → notes); the AI sets the key from a Listen |
| **Visualizer** | no blocks, no params: a good-looking display of the audio, several styles picked by a macro | a patch that is only a surface; later the face of passive mode |

**Leaving the factory set:** Clean Gain, Bass Helper, Neon Saturator, Junkyard Amp and Kitchen Sink
move to `test-patches/` (they stay useful as tests and UI fixtures; the installer already removes
unedited copies from users' folders once a factory patch leaves the bundle). Tape Glow becomes Tape
Machine.

## Rules every patch follows

- **Named for the job**, macros named for the result (Presence, Punch, Glue — never "threshold").
- **Right at its defaults**; blend macros (Mix, Space, Crunch) do nothing at zero.
- **Level-matched**: turning a macro up must not just make it louder.
- **Variations are snapshots** (shipped with the patch), not near-identical patches.
- **Space patches work on a send** (100 % wet) and on the track; patches you would record through
  (Vocal Chain, Bleed Gate) have a low-latency setting.
- **Code reads like a recipe**: a header with the signal flow and *why*, one main idea per patch.
  The standard library is also the AI's cookbook: asked for "a ducking delay", it starts from
  Throw Delay.
- **Every promise is a test** (below, per patch): measured on test signals in `cargo test`.
- **Own surface only where it shows something** (Master, Tape Machine, Visualizer, maybe Tamer);
  the others use the default surface.

## Per patch

Chains are sketches; values are starting points to tune by ear.

### Air
**Built 2026-11-29** (`patches/air`): as planned; the exciter is a crossfade (Sparkle) from dry to dry + harmonics, so at zero it is exactly the input (tested to −60 dB). Snapshots wait for factory snapshots.
- Chain: `Parallel { dry, HighPass(6–10 kHz, 24) → Drive → LowPass(18 kHz) }` (the "exciter"
  branch) → `HighShelf` (air) → `DeEsser` on the added top → `Gain`.
- Macros: **Air** (shelf gain), **Sparkle** (exciter amount + mix), **Focus** (exciter corner
  frequency), **Smooth** (de-esser on what was added), Output.
- Snapshots: Vocal, Overheads, Acoustic, Mix bus.
- Test: at 0 sparkle and 0 air, the output equals the input; below 2 kHz nothing changes.
- Needs: nothing new.

### Bleed Gate
**Built 2026-11-29** (`patches/bleed-gate`): Tune moves both key filters together (a band two octaves wide); a separate Width was dropped (two macros can't drive the same knob). Tested: a −20 dB 200 Hz hit passes, a −10 dB 9 kHz hat is held 20+ dB down.
- Chain: `Gate` with `detector_chain = { HighPass, LowPass }` around the drum's band, lookahead,
  hold, range → `Gain`.
- Macros: **Tune** (the key band's centre), **Width** of the key band, **Threshold**,
  **Tightness** (hold + release), **Range** (how far it closes; less = more natural).
- Snapshots: Snare, Toms, Kick in, Room mic (gentle expander).
- Test: a hi-hat burst at −10 dB doesn't open a snare-tuned gate; a 200 Hz hit at −20 dB does.
- Needs: nothing new. Nice to have: a surface showing open/closed over time with the key.

### Vocal Chain
**Built 2026-11-29** (`patches/vocal-chain`): Clean-up, De-ess, Even, Body, Presence, Air, Warmth, Output; Mud is a fixed dynamic EQ. No lookahead anywhere (record-through latency: the warmth drive's 0.7 ms oversampling). Tested: a 20 dB level swing comes out under 14 dB; De-ess takes ~4 dB off a loud sustained "s" at its gentle default and leaves 1 kHz alone.
- Chain: `HighPass` → `DynamicEq` (mud, ~300 Hz) → `DeEsser` → `OptoCompressor` (leveling) →
  `FETCompressor` (peaks) → `PeakEq` (presence) → `HighShelf` (air) → `Tape`/`Drive` (warmth,
  parallel) → `Gain`. No reverb or delay: those live on sends (Throw Delay, Room / Plate / Spring).
- Macros: **Presence**, **Air**, **Even** (both compressors harder), **De-ess**, **Body** (low-mid
  shelf/mud), **Warmth**, **Clean-up** (high-pass), Output.
- Snapshots: Pop lead, Rap, Ballad, Backing stack, Podcast / voice-over, Tracking (no lookahead).
- Test: a vocal-like signal with a 20 dB level swing comes out within ~6 dB; sibilant bursts at
  7 kHz are reduced.
- Needs: factory snapshots.

### Bus Glue
**Built 2026-11-29** (`patches/bus-glue`): as planned. Tested: ±3 dB on noise at its defaults; a 40 Hz tone is squeezed 3+ dB less than 1 kHz (detector high-pass); a one-sided 50 Hz tone ends up mono.
- Chain: `Compressor` (2:1, slow attack, auto release, `detector_chain = HighPass 90 Hz`) →
  tilt EQ (`LowShelf` + `HighShelf` in opposite directions) → `Drive` (gentle) → `MidSide` (side
  high-passed: mono lows; side gain = width) → `Clipper` (soft) → `Gain`.
- Macros: **Glue**, **Tilt**, **Warmth**, **Width**, **Clip**, Output.
- Snapshots: Gentle, Punchy, Loud.
- Test: at defaults, ≤ 2 dB gain reduction on pink noise at −14 LUFS; the kick band doesn't
  pump it (detector).
- Needs: factory snapshots; auto-gain would serve the level-matching rule.

### Master
**Built 2026-11-30** (`patches/master`).
- Chain: linear-phase tilt EQ (`LowShelf` + `HighShelf`) → 3-band `BandSplit` (200 Hz, 2.5 kHz)
  with a compressor per band → `MidSide` (side high-passed at 120 Hz: mono bass; a gain for
  width) → **`AutoGain` [ `Clipper` → true-peak `Limiter` ]** → `LoudnessMeter`s (short-term,
  true peak).
- Loudness is a *target*, not a gain: AutoGain sets the gain going in from the loudness coming out
  of the clipper and limiter (a closed loop), so whatever the limiter takes away is made up for. It
  settles in a few seconds and holds through pauses.
- Macros: **Loudness** (−20 to −6 LUFS), **Ceiling** (−3 to −0.1 dBTP), **Tone** (tilt around
  1 kHz), **Punch** (the bands' attacks), **Glue** (their thresholds), **Width** (the side's level).
- Snapshots: Streaming (−14 LUFS, −1 dBTP), Loud (−9), Club (−7, −0.3 dBTP), Podcast (−16),
  Gentle (−14, little glue).
- Surface: short-term loudness over the last 15 s against the target (±1 LU band), readouts for
  short-term LUFS, true peak, the limiter's gain reduction, AutoGain's gain; the six controls.
- Test: on drum + chord material at −24 dBFS RMS, every snapshot lands within ±1 LU of its target
  (libebur128, last 5 s) and its true peak stays under its ceiling. (Slow in a debug build: ~70 s;
  ~3 s optimised.)
- Not yet: the AI closing the loop (`get_analysis` / `request_listen`, #13).

### Throw Delay
**Built 2026-11-29** (`patches/throw-delay`): Throw, Repeats, Dark, Dirt. Time (a macro on the echo's time knob, its range in notes from 1/16 to 1/2: synced, it steps through them; added once block times could sync, the first thing the standard library pulled in). Differences: Duck is not a macro but the Follow → Throw route (amount −100 %, edited in the Matrix). Tested: the first echo at 500 ms at 120 BPM, the third repeat darker than the first.
- Chain: `Parallel { dry, Delay(sync, pingpong, feedback_chain = HighPass → LowPass → Tape) }`;
  the **Follow** modulator pulls the wet level down while the input is loud (ducking).
- Macros: **Throw** (wet level, meant to be automated on the last word), **Time** (note value),
  **Repeats** (feedback), **Dirt** (tape drive in the loop), **Dark** (loop low-pass), **Duck**
  (Follow amount), **Width**.
- Snapshots: Quarter throw, Dotted eighth, Slapback, Dub (long, dark, dirty).
- Works on a send: a "wet only" setting (dry branch at −∞).
- Test: echoes at the synced time; each repeat darker than the last; wet drops ≥ 6 dB while the
  dry is loud.
- Needs: `ms | sync` choice on block times (the knob), possibly a note-value choice for Time.

### Room / Plate / Spring
**Built 2026-11-30** (`patches/room-plate-spring`).
- Chain: a Parallel (dry | wet) with everything on the wet side: `HighPass` + `LowPass` (Tone: EQ
  on what goes in) → `Reverb` (100 % wet) → Duck (a Parallel crossfading from the untouched tail
  to a copy whose gain the Follow modulator pulls down while the input is loud).
- Macros: **Type** (Room / Plate / Spring: the reverb's `algorithm`, so a three-way choice),
  **Size**, **Decay** (0.3–8 s), **Pre-delay** (0–150 ms), **Tone** (darker and fuller ↔ brighter
  and thinner), **Duck**, **Mix** (all the way up on a send: only the reverb).
- Snapshots: Small room, Drum room, Vocal plate, Bright plate, Spring (guitar amp), Spring (dub).
- Tests: Mix 0 is the input; on a send no dry signal; decay within 20 % of the macro for every
  type (the block itself: within 15 % at no damping); Duck pulls the tail down by more than 6 dB
  under a held tone. The block: the spring's highs arrive ≥ 4 ms after its lows on the first pass
  (the chirp), the plate's don't; switching algorithms mid-tone doesn't click (50 ms crossfade).
- New along the way: the Reverb block's **`algorithm`**: Room (the FDN, unchanged), **Plate**
  (Dattorro 1997) and **Spring** (two springs, each a loop of 80 stretched all-passes and a
  delay; filters outside the loop, so the decay is what the knob says). `dsp/src/fx/reverbs.rs`.
- Not yet: **pre-delay in note values** (the Reverb's `predelay` isn't a synced knob; its 0–500 ms
  range doesn't fit the note list well), and convolution for measured rooms.

### Tape Machine
**Built 2026-11-30** (`patches/tape-machine`, replaces Tape Glow, which stays in `test-patches/`).
- Chain: a Parallel (dry | wet) blends the machine in: `Tape` (drive, wow, flutter, **speed**) →
  worn heads (`LowPass`, moved by Age) → gentle compression → a trim (Drive turns it down, so more
  drive is more colour, not more level) → hiss (`Noise`, pink, following the music by half) → `Gain`.
- Speed is the Tape block's own setting (a choice: 7.5 / 15 / 30 ips), which moves its head bump
  and its roll-off together (40 / 60 / 90 Hz at +3 / +2.5 / +2 dB; from 10 / 15 / 20 kHz). The
  Speed macro drives it, so it is a choice too (a three-way switch on the surface, option names in
  the host and the dock). Built instead of a separate head-bump EQ and low-pass.
- Macros: **Drive**, **Speed**, **Wow & Flutter**, **Hiss** (0 = off: the patch is silent on
  silence), **Age** (more wobble, more hiss, duller heads, a little more drive), Mix, Output.
- Snapshots: 15 ips clean, 7.5 ips warm, 30 ips mastering, Old cassette.
- Surface: Tape Glow's deck; the reels turn at the tape's speed; seven controls in a row.
- Tests: the head bump within 1 dB of each speed's target; Hiss at 0 exactly silent, up audible;
  Drive 0 → 1 changes the level by less than 2.5 dB.
- New along the way: the **Noise** block, Tape's `speed`, and `min_label` on knobs (Noise's level
  reads "Off" at −90 dB).

### Tamer
**Built 2026-11-29** (`patches/tamer`): eight dynamic EQ cuts from a loop; Depth, Sensitivity, Focus (slides all eight, two octaves down to one up), Sharpness, Speed, Output. Spread was dropped (Focus and Spread would both drive the frequencies). Each band's own detector already hears only its band, so no detector chains. It reacts to *loud* resonances (an absolute threshold), not to resonances relative to their neighbours as soothe does: that needs a new block. Tested: a −6 dB resonance cut 4+ dB, a −45 dB one and a 200 Hz tone untouched.
- Chain: a loop in the code builds eight `DynamicEq` cuts spread over a range (default 2–8 kHz),
  each with `detector_chain = PeakEq` on its own band, so each reacts only to its own resonance.
- Macros: **Depth** (all ranges), **Focus** (where the bands sit), **Spread** (how wide the range
  is), **Speed** (attack/release), **Sharpness** (Q).
- Snapshots: Harsh vocal, Cymbals, Guitar fizz, Boxy (300–900 Hz), Mud (150–400 Hz).
- Surface (maybe): the bands as bars showing their current cut.
- Test: a resonant peak at 3.5 kHz is cut ≥ 6 dB while a flat signal is barely touched.
- Needs: nothing new for a first version; the macros moving all bands at once (Focus, Spread)
  need many targets per macro, which exists.

### In Key
- Chain: `Parallel { dry, Resonator(notes from key + scale) → LowPass }`, optional `Drive` for
  more ring.
- The code turns a key and scale ("D", "minor pentatonic") into the resonator's notes; snapshots
  hold keys and chords.
- Macros: **Key** (12 steps), **Scale** (major, minor, pentatonic, fifths, octaves), **Decay**,
  **Brightness**, **Mix**.
- Test: a noise burst through "A minor" has spectral peaks at A, C, E (±10 cents).
- Needs: **resonator notes that change while playing** (today `notes` are fixed when the patch
  loads; Key and Scale must become params the resonator reads); **key detection** in the
  analysis, so the AI can set it after a Listen.

### Visualizer
**First version built 2026-11-29** (`patches/visualizer`): no blocks, no params, no macros; the
chain is empty (the audio passes untouched, no latency). The surface, back to front:
- **Clouds**: one soft colour cloud per band (lows warm → highs cool), drifting slowly; size and
  brightness follow the band's level.
- **Thump** (the pump): a soft ring bursts out of the middle on every hit in the lows.
- **Flash**: the surface lights up from the top on every hit in the high mids, fading in 180 ms.

What it took (all usable by any patch surface):
- **Band levels and hit pulses** (`dsp/src/bands.rs`): the plugin watches its output in four
  bands (< 150 Hz, 150–1000, 1000–5000, > 5000) on the audio thread, allocation-free: a level per
  band and a **hit** pulse when a band suddenly gets louder (a fast follower rising 6 dB over a
  slow one, above −50 dBFS, confirmed 10 ms later only if the band is within 24 dB of the loudest
  band then — at a kick's first millisecond its attack is all mids). The pulse jumps to 0.5..1
  and fades over 180 ms, so a hit between two frames is still seen. In Luau: `Meters.LOW`,
  `LOW_MID`, `HIGH_MID`, `HIGH` and `Meters.LOW_HIT` … as a component `source`. Tested with
  synthetic kicks, snares, a held note and four on the floor.
- **Soft components** (`soft = radius`, `ui-components/src/soft.rs`): the component is
  rasterised small (so its blur radius is 4 px there), blurred with four Kawase passes on the CPU
  and stretched back up by the GPU (linear filtering smooths it further). Measured
  (`cargo run --release -p ui-components --example blur_bench`, three moving blobs over the whole
  surface, 120 frames):

  | blur | ms/frame at 1× / 2× | uploaded per frame |
  |---|---|---|
  | `SVG.blur` (Gaussian, full res), r 20 | 3.0 / 11.1 | 917 / 3664 kB |
  | `soft`, r 20 | 1.3 / 1.3 | 46 kB |
  | `SVG.blur`, r 60 | 2.9 / 10.8 | 917 / 3664 kB |
  | `soft`, r 60 | 0.27 / 0.27 | 6 kB |

  The soft cost doesn't grow with the window's scale and shrinks as the radius grows; the upload
  (what hurt on the Windows and macOS machines) shrinks 20–600×. On the GPU instead (a Kawase
  pass in `iced_wgpu`) would be cheaper still, but needs a per-layer render target the renderer
  doesn't have; not needed at these numbers.
- In the standalone (release, Xvfb + software Vulkan, a drum loop as input): the surface costs
  ~3.5 ms per frame, the images ~1 MiB/s.

**Styles built 2026-11-30**, picked by a **Style** macro (Bloom, Spectrum, Scope, Stereo; also
factory snapshots, and a quiet switch at the surface's foot):
- **Spectrum**: the output's spectrum as a glowing curve, lows warm on the left, highs cool.
- **Scope**: the waveform, standing still on a steady tone.
- **Stereo**: a vectorscope (mono is vertical, wide spreads sideways), distance drawn as its
  square root so a mix at normal level fills it.

What it took (usable by any patch):
- **A macro of its own options** (`Macro.new(id, name, { options = { … } })`): it drives
  nothing; the surface binds it and reads `p.options` / `p.choice`; its travel is split evenly;
  the host shows the option's name; the default surface shows it as a choice.
- **Live data, `Series`** (`dsp/src/scope.rs`, `shell/series.rs`): the audio thread keeps the
  output's last 8192 frames in a ring (atomics, no allocation); the editor computes only what a
  component on screen asks for, once per frame, on the UI thread. `Series.SPECTRUM`: 96 log-spaced
  bands 20 Hz–20 kHz, 0..1 over 78 dB, tilted +4.5 dB/octave, narrow valleys filled (peaks keep
  their height), rising at once, falling 1.2 per second. `Series.WAVEFORM`: 256 points over
  ~43 ms from a rising zero crossing found between samples. `Series.STEREO`: the last 512 frames
  as left/right pairs. Tested with tones (`dsp::scope` tests).

Next for it:
- **Passive mode** shows it instead of the plain card.

## What it needs (the roadmap the set pulls in)

| Need | For |
|---|---|
| **Factory snapshots** (shipped in the patch folder, listed with the user's) | all of them |
| ~~Library with groups and a one-line description~~ built 2026-11-29: `description` in `Patch.new`; two sections, Standard library and Your patches | all of them |
| ~~Live surface data: spectrum, waveform, stereo~~ built 2026-11-30 (`Series`; band levels and hits 2026-11-29) | Visualizer, Master, Tamer, passive mode |
| ~~Macros that drive nothing (read by the surface)~~ built 2026-11-30 (a macro of its own options) | Visualizer, Tape Machine, In Key |
| ~~Live LUFS + true-peak meters, true-peak limiting, auto-gain~~ built 2026-11-30 (`LoudnessMeter`, `Limiter` `true_peak`, `AutoGain`) | Master, level matching |
| ~~Reverb algorithms: plate, spring~~ built 2026-11-30 (`algorithm` on Reverb) | Room / Plate / Spring |
| ~~Noise block~~ built 2026-11-30 | Tape Machine |
| Resonator notes as params | In Key |
| Key detection in the analysis; the AI's layer-2 tools | In Key, Master |
| ~~`ms | sync` on block times~~ built 2026-11-29 (choice/toggle params, timed knob cells) | Throw Delay, Room / Plate / Spring |

## Build order

1. ~~**Factory snapshots**~~ built 2026-11-29; every standard patch has its styles (3–5 each).
   ~~**Library descriptions/groups**~~ built 2026-11-29: a one-line `description` under each card's
   name; the library lists the shipped patches ("Standard library") before the user's ("Your patches").
2. ~~Patches that need nothing new~~ **built 2026-11-29**: Air, Bleed Gate, Tamer, Bus Glue,
   Vocal Chain, Throw Delay, each with its promises tested (`crates/dsp/tests/stdlib.rs`); the old
   factory patches moved to `test-patches/`. Their snapshots wait for step 1.
3. ~~**Visualizer**~~ built: band levels + hits, soft components (2026-11-29); its four styles,
   the options macro and `Series` (2026-11-30).
4. ~~**Tape Machine**~~ built 2026-11-30 (Noise, Tape speed); ~~**Room / Plate / Spring**~~ built
   2026-11-30 (plate + spring algorithms).
5. ~~**Master**~~ built 2026-11-30 (meters, true peak, auto-gain); **In Key** (resonator params, key
   detection).
6. Passive mode shows the Visualizer.
