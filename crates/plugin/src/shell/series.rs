//! Live data for patch surfaces (`Series` in Luau): the output's spectrum, waveform and stereo
//! samples, computed from the audio thread's ring (`Shared::scope`, `dsp::scope`) on the UI thread.
//! Only what a component on screen asks for is computed, and each at most once per frame.

use std::time::Instant;

use dsp::scope::Analyser;

use crate::Shared;

pub struct SeriesFeed {
    analyser: Analyser,
    /// When the spectrum was last computed (how far its bands may fall since).
    spectrum_at: Option<Instant>,
    /// This frame's results: spectrum, waveform, stereo.
    cache: [Option<Vec<f32>>; 3],
}

impl SeriesFeed {
    pub fn new() -> Self {
        SeriesFeed { analyser: Analyser::new(), spectrum_at: None, cache: Default::default() }
    }

    /// A new frame: what the last one computed is stale.
    pub fn begin_frame(&mut self) {
        self.cache = Default::default();
    }

    /// The series a component's `series` names (`"series.spectrum"` …), `None` for an unknown one.
    pub fn get(&mut self, name: &str, shared: &Shared) -> Option<Vec<f32>> {
        let slot = match name.strip_prefix("series.")? {
            "spectrum" => 0,
            "waveform" => 1,
            "stereo" => 2,
            _ => return None,
        };
        if let Some(v) = &self.cache[slot] {
            return Some(v.clone());
        }
        let v = match slot {
            0 => {
                let now = Instant::now();
                let dt = self.spectrum_at.map_or(0.0, |t| now.duration_since(t).as_secs_f32());
                self.spectrum_at = Some(now);
                self.analyser.spectrum(&shared.scope, shared.sample_rate(), dt)
            }
            1 => self.analyser.waveform(&shared.scope),
            _ => self.analyser.stereo(&shared.scope),
        };
        self.cache[slot] = Some(v.clone());
        Some(v)
    }
}
