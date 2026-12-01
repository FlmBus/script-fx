//! Listen: capture → background analysis → result (shown in the chat, attached to the next
//! message). The capture itself runs on the audio thread (`Shared::capture_block`).

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use analysis::{Analysis, Frame};

use crate::captures;
use crate::{LISTEN_ARMED, LISTEN_FOLLOWING, LISTEN_RECORDING, Shared, Window};

/// One track of a capture: what one ScriptFX instance heard.
#[derive(Clone)]
pub struct TrackCapture {
    /// The host's (or the user's) name for the track. `None` = nobody named it.
    pub name: Option<String>,
    /// The host's colour for the track.
    pub color: Option<[u8; 3]>,
    /// The instance that started the Listen: the patch being worked on.
    pub focus: bool,
    /// The patch whose chain the instance runs. Without one (passive, no patch) the output is
    /// the input.
    pub chain: Option<String>,
    /// Nothing above the silence threshold in the whole window: the track didn't play.
    pub silent: bool,
    pub input: Analysis,
    pub output: Analysis,
}

impl TrackCapture {
    /// The name to show: the track's, else "this track" / "track 2".
    pub fn display_name(&self, index: usize) -> String {
        match &self.name {
            Some(n) => n.clone(),
            None if self.focus => "this track".to_owned(),
            None => format!("track {}", index + 1),
        }
    }
}

#[derive(Clone)]
pub struct CaptureResult {
    pub seconds: f32,
    /// The focus track first, then the other instances.
    pub tracks: Vec<TrackCapture>,
    /// The capture's id on disk. This is what the LLM will name in `get_analysis` to fetch a
    /// section (`captures::read`); the analysis itself never goes into the conversation.
    #[allow(dead_code)]
    pub id: Option<String>,
    /// Where the analyses and WAVs were saved.
    pub dir: Option<PathBuf>,
}

pub struct Listen {
    /// Capture length (10, 20 or 30 s).
    pub seconds: f32,
    pending: Option<Arc<Mutex<Option<CaptureResult>>>>,
}

/// Shorter recordings aren't worth analysing: Stop is disabled until then.
pub const MIN_SECONDS: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Status {
    Idle,
    /// Waiting for signal.
    Armed,
    Recording { seconds: f32, of: f32 },
    Analyzing,
    /// Recording for another instance's Listen.
    Following,
}

/// One track's audio on its way to the analysis thread.
struct Take {
    name: Option<String>,
    color: Option<[u8; 3]>,
    focus: bool,
    chain: Option<String>,
    input: Vec<Frame>,
    output: Vec<Frame>,
}

impl Listen {
    pub fn new() -> Self {
        Self { seconds: 10.0, pending: None }
    }

    /// Picks up finished captures and analyses. Call once per frame; returns a result once,
    /// when its analysis is done. `patch` only labels the capture on disk.
    pub fn poll(&mut self, shared: &Shared, patch: Option<&str>) -> Option<Arc<CaptureResult>> {
        if let Some((input, output, start)) = shared.take_capture() {
            let sr = shared.sample_rate();
            let n = input.len();
            let mut takes = vec![Take {
                name: shared.track_name(),
                color: shared.track_color(),
                focus: true,
                chain: shared.chain(),
                input,
                output,
            }];
            // The other tracks, lined up with this one's window by the transport position.
            for f in std::mem::take(&mut *shared.followers.lock().unwrap()) {
                let t = f.take_follow();
                takes.push(Take {
                    name: t.track,
                    color: t.color,
                    focus: false,
                    chain: t.chain,
                    input: align(&t.input, t.start_pos, start, n),
                    output: align(&t.output, t.start_pos, start, n),
                });
            }
            let slot = Arc::new(Mutex::new(None));
            self.pending = Some(slot.clone());
            let patch = patch.map(str::to_owned);
            std::thread::spawn(move || {
                let seconds = n as f32 / sr;
                let mut tracks = Vec::with_capacity(takes.len());
                let mut recordings = Vec::with_capacity(takes.len());
                for t in takes {
                    let input = analysis::analyze(&t.input, sr);
                    let output = analysis::analyze(&t.output, sr);
                    let silent = !t.input.iter().chain(&t.output).any(|f| f[0].abs().max(f[1].abs()) >= crate::SIGNAL_THRESHOLD);
                    tracks.push(TrackCapture {
                        name: t.name.clone(),
                        color: t.color,
                        focus: t.focus,
                        chain: t.chain.clone(),
                        silent,
                        input: input.clone(),
                        output: output.clone(),
                    });
                    // The analyses go to disk; the chat and the LLM get the digest and fetch
                    // sections from there (`captures::read`), so no JSON travels in the context.
                    recordings.push(captures::Recording {
                        name: t.name,
                        focus: t.focus,
                        input: t.input,
                        output: t.output,
                        input_analysis: input,
                        output_analysis: output,
                    });
                }
                let dir = captures::save(&recordings, sr, patch)
                    .map_err(|e| nice_plug::nice_log!("saving capture failed: {e}"))
                    .ok();
                let id = dir.as_ref().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned());
                *slot.lock().unwrap() = Some(CaptureResult { seconds, tracks, id, dir });
            });
        }
        let finished = self.pending.as_ref().and_then(|slot| slot.lock().unwrap().take())?;
        self.pending = None;
        Some(Arc::new(finished))
    }

    /// Starts a Listen on this instance and every other running ScriptFX (multi-track Listen;
    /// which of them go to the LLM is picked afterwards).
    pub fn start(&mut self, shared: &Shared) {
        if self.status(shared) != Status::Idle {
            return;
        }
        let window = Arc::new(Window::default());
        // Same rate only: the analyses compare tracks frame by frame.
        let followers: Vec<_> = shared
            .others()
            .into_iter()
            .filter(|o| o.sample_rate() == shared.sample_rate() && o.follow(window.clone()))
            .collect();
        let multi = !followers.is_empty();
        if shared.start_listen(self.seconds, multi.then_some(window)) {
            nice_plug::nice_log!("listen: {:.0} s, {} other instance(s)", self.seconds, followers.len());
            *shared.followers.lock().unwrap() = followers;
        } else {
            for f in followers {
                f.cancel_listen();
            }
        }
    }

    /// Ends the recording early and analyses what there is.
    pub fn stop(&mut self, shared: &Shared) {
        shared.finish_listen();
    }

    pub fn cancel(&mut self, shared: &Shared) {
        shared.cancel_listen();
    }

    pub fn status(&self, shared: &Shared) -> Status {
        if self.pending.is_some() {
            return Status::Analyzing;
        }
        match shared.listen_state.load(Ordering::Relaxed) {
            LISTEN_ARMED => Status::Armed,
            LISTEN_RECORDING => {
                let sr = shared.sample_rate();
                let target = shared.capture.try_lock().map(|c| c.target).unwrap_or(1).max(1);
                let got = shared.listen_progress.load(Ordering::Relaxed);
                Status::Recording { seconds: got as f32 / sr, of: target as f32 / sr }
            }
            LISTEN_FOLLOWING => Status::Following,
            _ => Status::Idle,
        }
    }
}

/// A follower's recording on the leader's timeline: `n` frames from the leader's first one, by
/// the transport positions both stamped (silence where the follower has nothing). Without both
/// positions (the host wasn't playing) the starts are taken as the same.
fn align(frames: &[Frame], start: Option<i64>, lead_start: Option<i64>, n: usize) -> Vec<Frame> {
    let offset = match (start, lead_start) {
        (Some(f), Some(l)) => l - f,
        _ => 0,
    };
    (0..n)
        .map(|i| {
            let j = i as i64 + offset;
            if j >= 0 { frames.get(j as usize).copied().unwrap_or([0.0; 2]) } else { [0.0; 2] }
        })
        .collect()
}

impl CaptureResult {
    /// The capture with only the tracks ticked in `include` (missing entries count as ticked).
    pub fn only(&self, include: &[bool]) -> CaptureResult {
        let tracks = self.tracks.iter().enumerate().filter(|(i, _)| include.get(*i).copied().unwrap_or(true)).map(|(_, t)| t.clone()).collect();
        CaptureResult { tracks, ..self.clone() }
    }

    /// The whole analysis for the LLM (layer 1 pastes it into the message). Once the
    /// `get_analysis` tool exists, the model gets `analysis::digest()` + `id` and fetches sections.
    pub fn llm_json(&self) -> String {
        let seconds = (self.seconds * 10.0).round() / 10.0;
        let json = match self.tracks.as_slice() {
            // One track: the shape the prompt describes first.
            [t] => serde_json::json!({
                "capture": {
                    "seconds_of_signal": seconds,
                    "note": "input = the track before the ScriptFX chain, output = after it (current patch)",
                },
                "input": t.input,
                "output": t.output,
            }),
            tracks => serde_json::json!({
                "capture": {
                    "seconds": seconds,
                    "note": "several tracks of the mix, recorded over the same stretch of the song. focus = the track this ScriptFX (the patch you work on) sits on; the others are context. input = before the track's ScriptFX chain, output = after it; a track without a chain has only `signal`. silent = it didn't play in this stretch.",
                },
                "tracks": tracks.iter().enumerate().map(|(i, t)| {
                    let mut v = serde_json::json!({ "track": t.display_name(i), "focus": t.focus });
                    if t.silent {
                        v["silent"] = true.into();
                    } else if t.chain.is_some() || t.focus {
                        v["chain"] = t.chain.clone().into();
                        v["input"] = serde_json::to_value(&t.input).unwrap_or_default();
                        v["output"] = serde_json::to_value(&t.output).unwrap_or_default();
                    } else {
                        v["signal"] = serde_json::to_value(&t.input).unwrap_or_default();
                    }
                    v
                }).collect::<Vec<_>>(),
            }),
        };
        serde_json::to_string_pretty(&json).unwrap_or_default()
    }

    /// "10.0 s · −14.2 LUFS" (output loudness), or "10.0 s · 3 tracks".
    pub fn label(&self) -> String {
        match self.tracks.as_slice() {
            [t] => {
                let lufs = t.output.loudness.integrated_lufs.map_or("—".into(), |v| format!("{v:.1}").replace('-', "−"));
                format!("{:.1} s · {lufs} LUFS", self.seconds)
            }
            tracks => format!("{:.1} s · {} tracks", self.seconds, tracks.len()),
        }
    }

    /// The analysis as a markdown table (before vs after), for the chat. Several tracks: a row per
    /// stream.
    pub fn summary_markdown(&self) -> String {
        let mut md = match self.tracks.as_slice() {
            [t] => {
                let (a, b) = (&t.input, &t.output);
                let mut md = format!("**Capture** · {:.1} s of signal\n\n| | before | after |\n|---|---|---|\n", self.seconds);
                let mut row = |name: &str, f: &dyn Fn(&Analysis) -> String| md.push_str(&format!("| {name} | {} | {} |\n", f(a), f(b)));
                row("integrated", &|x| format!("{} LUFS", fmt(x.loudness.integrated_lufs)));
                row("true peak", &|x| format!("{} dBTP", fmt(x.loudness.true_peak_dbtp)));
                // Derived, so they aren't in the JSON (see `analysis::Loudness`); the table still shows them.
                row("crest / PLR", &|x| format!("{} / {} dB", fmt(x.loudness.crest_factor_db()), fmt(x.loudness.plr_db())));
                row("loudness range", &|x| format!("{} LU", fmt(x.loudness.loudness_range_lu)));
                row("tilt", &|x| format!("{} dB/oct", fmt(x.spectrum.tilt_db_per_octave)));
                row("centroid", &|x| format!("{} Hz", fmt(x.spectrum.centroid_hz)));
                row("attack", &|x| format!("{} ms", fmt(x.dynamics.attack_time_ms)));
                row("stereo", &|x| stereo(x));
                row("notes", &|x| match (&x.pitch.lowest_note, &x.pitch.highest_note) {
                    (Some(l), Some(h)) => format!("{l}–{h}"),
                    _ => "—".into(),
                });
                md
            }
            tracks => {
                let mut md = format!(
                    "**Capture** · {:.1} s · {} tracks\n\n| | LUFS | true peak | crest | tilt | stereo |\n|---|---|---|---|---|---|\n",
                    self.seconds,
                    tracks.len()
                );
                for (i, t) in tracks.iter().enumerate() {
                    let name = if t.focus { format!("**{}**", t.display_name(i)) } else { t.display_name(i) };
                    let mut row = |label: String, x: &Analysis| {
                        md.push_str(&format!(
                            "| {label} | {} | {} | {} | {} | {} |\n",
                            fmt(x.loudness.integrated_lufs),
                            fmt(x.loudness.true_peak_dbtp),
                            fmt(x.loudness.crest_factor_db()),
                            fmt(x.spectrum.tilt_db_per_octave),
                            stereo(x),
                        ))
                    };
                    if t.silent {
                        md.push_str(&format!("| {name} | silent | | | | |\n"));
                    } else if t.chain.is_some() || t.focus {
                        row(format!("{name} · before"), &t.input);
                        row(format!("{name} · after"), &t.output);
                    } else {
                        row(name, &t.input);
                    }
                }
                md
            }
        };
        if let Some(dir) = &self.dir {
            md.push_str(&format!("\nsaved to `{}`", dir.display()));
        }
        md
    }
}

fn stereo(x: &Analysis) -> String {
    if x.stereo.mono { "mono".into() } else { format!("corr {}", fmt(x.stereo.correlation)) }
}

fn fmt(v: Option<f32>) -> String {
    v.map_or("—".into(), |v| format!("{v}"))
}

// Where captures live and how they are read back: `crate::captures`.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn followers_line_up_by_transport_position() {
        let f: Vec<Frame> = (0..10).map(|i| [i as f32; 2]).collect();
        // The follower started 3 frames before the leader: its frame 3 is the leader's frame 0.
        assert_eq!(align(&f, Some(97), Some(100), 4), vec![[3.0; 2], [4.0; 2], [5.0; 2], [6.0; 2]]);
        // It started 2 frames later: silence first.
        assert_eq!(align(&f, Some(102), Some(100), 4), vec![[0.0; 2], [0.0; 2], [0.0; 2], [1.0; 2]]);
        // Too short, or no positions: padded with silence, same start.
        assert_eq!(align(&f[..2], None, Some(100), 3), vec![[0.0; 2], [1.0; 2], [0.0; 2]]);
    }

    fn track(name: Option<&str>, focus: bool, chain: Option<&str>, silent: bool) -> TrackCapture {
        let frames: Vec<Frame> = (0..4800).map(|i| { let v = (i as f32 * 0.01).sin() * 0.5; [v, v] }).collect();
        let a = analysis::analyze(&frames, 48_000.0);
        TrackCapture { name: name.map(str::to_owned), color: None, focus, chain: chain.map(str::to_owned), silent, input: a.clone(), output: a }
    }

    #[test]
    fn several_tracks_go_to_the_llm_by_name() {
        let c = CaptureResult {
            seconds: 10.0,
            tracks: vec![track(Some("Lead Vox"), true, Some("Vocal Air"), false), track(Some("Master"), false, None, false), track(None, false, None, true)],
            id: None,
            dir: None,
        };
        let json: serde_json::Value = serde_json::from_str(&c.llm_json()).unwrap();
        let tracks = json["tracks"].as_array().unwrap();
        assert_eq!(tracks.len(), 3);
        assert_eq!((tracks[0]["track"].as_str(), tracks[0]["focus"].as_bool()), (Some("Lead Vox"), Some(true)));
        assert!(tracks[0].get("input").is_some() && tracks[0].get("output").is_some());
        assert!(tracks[1].get("signal").is_some() && tracks[1].get("output").is_none(), "no chain: one stream");
        assert_eq!(tracks[2]["silent"].as_bool(), Some(true));
        assert!(tracks[2].get("signal").is_none(), "nothing to analyse");
        assert_eq!(c.label(), "10.0 s · 3 tracks");
        assert!(c.summary_markdown().contains("**Lead Vox** · after") && c.summary_markdown().contains("silent"));

        // Picking afterwards: the unticked ones don't go; one left is the single-track shape.
        let one = c.only(&[true, false, false]);
        assert_eq!(one.tracks.len(), 1);
        let json: serde_json::Value = serde_json::from_str(&one.llm_json()).unwrap();
        assert!(json.get("input").is_some() && json.get("tracks").is_none());
    }
}
