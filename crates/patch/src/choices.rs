//! **Choices**: a block's settings that aren't knobs, fixed when the graph is built (`phase =
//! "linear"`, `pingpong`, a lookahead, an LFO's shape). The block modal shows each as a cell of a
//! knob's size; picking a value rebuilds the graph. What the user picked is kept as an edit
//! against the patch file ([`crate::ModEdits::choices`], key `"<block id>.<choice>"`), like route
//! edits.
//!
//! One table per block type ([`BlockKind::choices`]); reading and writing a choice goes through
//! the same names ([`BlockKind::choice`], [`BlockKind::set_choice`]), so a choice the table lists
//! can always be set.

use serde::{Deserialize, Serialize};

use crate::chain::{BlockKind, BlockSpec, Channels, DynamicMode, LfoShape, Phase, RectifyMode, Side};

/// A choice's value: a switch, a number (ms, a count) or a word.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ChoiceValue {
    Flag(bool),
    Number(f32),
    Text(String),
}

/// One of a block's choices: its name (the patch option), how the modal labels it, and the
/// values it offers in order, each with its label.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub name: &'static str,
    pub label: &'static str,
    pub options: Vec<(ChoiceValue, String)>,
}

impl Choice {
    fn words(name: &'static str, label: &'static str, words: &[(&str, &str)]) -> Self {
        Choice { name, label, options: words.iter().map(|(v, l)| (ChoiceValue::Text(v.to_string()), l.to_string())).collect() }
    }

    fn switch(name: &'static str, label: &'static str) -> Self {
        Choice { name, label, options: vec![(ChoiceValue::Flag(false), "Off".into()), (ChoiceValue::Flag(true), "On".into())] }
    }

    fn numbers(name: &'static str, label: &'static str, values: &[f32], show: impl Fn(f32) -> String) -> Self {
        Choice { name, label, options: values.iter().map(|v| (ChoiceValue::Number(*v), show(*v))).collect() }
    }

    /// Where `value` is among the options (the nearest for a number off the list).
    pub fn index_of(&self, value: &ChoiceValue) -> Option<usize> {
        if let Some(i) = self.options.iter().position(|(v, _)| v == value) {
            return Some(i);
        }
        let ChoiceValue::Number(x) = value else { return None };
        self.options
            .iter()
            .enumerate()
            .filter_map(|(i, (v, _))| match v {
                ChoiceValue::Number(y) => Some((i, (x - y).abs())),
                _ => None,
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
}

/// Lookahead values the modal offers, ms (0..20 is what the blocks take; it is latency).
const LOOKAHEADS: [f32; 8] = [0.0, 0.5, 1.0, 1.5, 2.0, 5.0, 10.0, 20.0];

fn ms(v: f32) -> String {
    if v == 0.0 { "Off".into() } else { format!("{v} ms") }
}

fn phase() -> Choice {
    Choice::words("phase", "Phase", &[("minimum", "Minimum"), ("linear", "Linear")])
}

fn lookahead() -> Choice {
    Choice::numbers("lookahead", "Lookahead", &LOOKAHEADS, ms)
}

fn word(s: &str) -> ChoiceValue {
    ChoiceValue::Text(s.to_string())
}

impl BlockKind {
    /// The choices this block type offers, in the order the modal shows them.
    pub fn choices(&self) -> Vec<Choice> {
        use BlockKind as K;
        match self {
            K::PeakEq(_) | K::LowShelf(_) | K::HighShelf(_) | K::LowPass(_) | K::HighPass(_) | K::BandSplit { .. } => vec![phase()],
            k if k.is_compressor() => vec![Choice::switch("auto_makeup", "Auto"), lookahead()],
            K::Limiter { .. } | K::Gate { .. } | K::DeEsser { .. } | K::Transient { .. } | K::TransientSplit { .. } => vec![lookahead()],
            K::Delay { .. } => vec![Choice::switch("pingpong", "Ping-pong")],
            K::Rectifier { .. } => vec![Choice::words("mode", "Mode", &[("full", "Full"), ("half", "Half")])],
            K::DynamicEq { .. } => vec![Choice::words("mode", "Mode", &[("cut", "Cut"), ("boost", "Boost")])],
            K::Tremolo { .. } | K::AutoPan { .. } => {
                vec![Choice::words("shape", "Shape", &[("sine", "Sine"), ("triangle", "Triangle"), ("square", "Square")])]
            }
            K::Haas { .. } => vec![Choice::words("channel", "Delayed", &[("left", "Left"), ("right", "Right")])],
            K::Invert { .. } => vec![Choice::words("channels", "Invert", &[("both", "Both"), ("left", "Left"), ("right", "Right")])],
            K::Phaser { .. } => vec![Choice::numbers("stages", "Stages", &[2.0, 4.0, 6.0, 8.0, 10.0, 12.0], |v| format!("{v}"))],
            _ => Vec::new(),
        }
    }

    /// A choice's current value (`None`: the block has no such choice). Unset options read as
    /// what the DSP does without them.
    pub fn choice(&self, name: &str) -> Option<ChoiceValue> {
        use BlockKind as K;
        let phase = |p: &Phase| word(if *p == Phase::Linear { "linear" } else { "minimum" });
        Some(match (self, name) {
            (K::PeakEq(e) | K::LowShelf(e) | K::HighShelf(e), "phase") => phase(&e.phase),
            (K::LowPass(f) | K::HighPass(f), "phase") => phase(&f.phase),
            (K::BandSplit { phase: p, .. }, "phase") => phase(p),
            (K::Compressor(c) | K::FetCompressor(c) | K::OptoCompressor(c) | K::VariMuCompressor(c), "auto_makeup") => ChoiceValue::Flag(c.auto_makeup),
            (K::Compressor(c) | K::FetCompressor(c) | K::OptoCompressor(c) | K::VariMuCompressor(c), "lookahead") => {
                ChoiceValue::Number(c.lookahead.unwrap_or(0.0))
            }
            (K::Limiter { lookahead, .. }, "lookahead") => ChoiceValue::Number(lookahead.unwrap_or(1.5)),
            (
                K::Gate { lookahead, .. } | K::DeEsser { lookahead, .. } | K::Transient { lookahead, .. } | K::TransientSplit { lookahead, .. },
                "lookahead",
            ) => ChoiceValue::Number(lookahead.unwrap_or(0.0)),
            (K::Delay { pingpong, .. }, "pingpong") => ChoiceValue::Flag(*pingpong),
            (K::Rectifier { mode, .. }, "mode") => word(if *mode == RectifyMode::Half { "half" } else { "full" }),
            (K::DynamicEq { mode, .. }, "mode") => word(if *mode == DynamicMode::Boost { "boost" } else { "cut" }),
            (K::Tremolo { shape, .. } | K::AutoPan { shape, .. }, "shape") => word(match shape {
                LfoShape::Sine => "sine",
                LfoShape::Triangle => "triangle",
                LfoShape::Square => "square",
            }),
            (K::Haas { channel, .. }, "channel") => word(if *channel == Side::Left { "left" } else { "right" }),
            (K::Invert { channels }, "channels") => word(match channels {
                Channels::Both => "both",
                Channels::Left => "left",
                Channels::Right => "right",
            }),
            (K::Phaser { stages, .. }, "stages") => ChoiceValue::Number(stages.unwrap_or(6) as f32),
            _ => return None,
        })
    }

    /// Sets a choice; `false` (and nothing changes) when the block has no such choice or the
    /// value isn't one it takes.
    pub fn set_choice(&mut self, name: &str, value: &ChoiceValue) -> bool {
        use BlockKind as K;
        use ChoiceValue::{Flag, Number, Text};
        let phase = |v: &ChoiceValue| match v {
            Text(s) if s == "minimum" => Some(Phase::Minimum),
            Text(s) if s == "linear" => Some(Phase::Linear),
            _ => None,
        };
        let lookahead = |v: &ChoiceValue| match v {
            Number(x) if x.is_finite() && (0.0..=20.0).contains(x) => Some(*x),
            _ => None,
        };
        macro_rules! set {
            ($slot:expr, $v:expr) => {
                match $v {
                    Some(v) => {
                        *$slot = v;
                        true
                    }
                    None => false,
                }
            };
        }
        match (self, name) {
            (K::PeakEq(e) | K::LowShelf(e) | K::HighShelf(e), "phase") => set!(&mut e.phase, phase(value)),
            (K::LowPass(f) | K::HighPass(f), "phase") => set!(&mut f.phase, phase(value)),
            (K::BandSplit { phase: p, .. }, "phase") => set!(p, phase(value)),
            (K::Compressor(c) | K::FetCompressor(c) | K::OptoCompressor(c) | K::VariMuCompressor(c), "auto_makeup") => {
                set!(&mut c.auto_makeup, if let Flag(b) = value { Some(*b) } else { None })
            }
            (K::Compressor(c) | K::FetCompressor(c) | K::OptoCompressor(c) | K::VariMuCompressor(c), "lookahead") => {
                set!(&mut c.lookahead, lookahead(value).map(Some))
            }
            (
                K::Limiter { lookahead: l, .. }
                | K::Gate { lookahead: l, .. }
                | K::DeEsser { lookahead: l, .. }
                | K::Transient { lookahead: l, .. }
                | K::TransientSplit { lookahead: l, .. },
                "lookahead",
            ) => set!(l, lookahead(value).map(Some)),
            (K::Delay { pingpong, .. }, "pingpong") => set!(pingpong, if let Flag(b) = value { Some(*b) } else { None }),
            (K::Rectifier { mode, .. }, "mode") => set!(mode, match value {
                Text(s) if s == "full" => Some(RectifyMode::Full),
                Text(s) if s == "half" => Some(RectifyMode::Half),
                _ => None,
            }),
            (K::DynamicEq { mode, .. }, "mode") => set!(mode, match value {
                Text(s) if s == "cut" => Some(DynamicMode::Cut),
                Text(s) if s == "boost" => Some(DynamicMode::Boost),
                _ => None,
            }),
            (K::Tremolo { shape, .. } | K::AutoPan { shape, .. }, "shape") => set!(shape, match value {
                Text(s) if s == "sine" => Some(LfoShape::Sine),
                Text(s) if s == "triangle" => Some(LfoShape::Triangle),
                Text(s) if s == "square" => Some(LfoShape::Square),
                _ => None,
            }),
            (K::Haas { channel, .. }, "channel") => set!(channel, match value {
                Text(s) if s == "left" => Some(Side::Left),
                Text(s) if s == "right" => Some(Side::Right),
                _ => None,
            }),
            (K::Invert { channels }, "channels") => set!(channels, match value {
                Text(s) if s == "both" => Some(Channels::Both),
                Text(s) if s == "left" => Some(Channels::Left),
                Text(s) if s == "right" => Some(Channels::Right),
                _ => None,
            }),
            (K::Phaser { stages, .. }, "stages") => set!(stages, match value {
                Number(x) if (2.0..=12.0).contains(x) && x.fract() == 0.0 && (*x as u32) % 2 == 0 => Some(Some(*x as u32)),
                _ => None,
            }),
            _ => false,
        }
    }
}

/// The block with this id, anywhere in the chain, to change it.
pub fn find_block_mut<'a>(chain: &'a mut [BlockSpec], id: &str) -> Option<&'a mut BlockSpec> {
    for b in chain.iter_mut() {
        if b.id == id {
            return Some(b);
        }
        for c in b.kind.sub_chains_mut() {
            if let Some(found) = find_block_mut(&mut c.0, id) {
                return Some(found);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Patch;

    fn load(chain: &str) -> Patch {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!("patch-choices-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("init.luau"), format!("return Patch.new('T', {{ chain = Chain.new {{ {chain} }} }})")).unwrap();
        let p = Patch::load(&d).unwrap();
        let _ = std::fs::remove_dir_all(&d);
        p
    }

    /// Every block in the kitchen sink: every choice it lists reads back, and every option of it
    /// can be set and reads back as set.
    #[test]
    fn every_listed_choice_reads_and_sets_every_option() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-patches/kitchen-sink");
        let mut p = Patch::load(&dir).unwrap();
        let mut ids = Vec::new();
        crate::chain::walk(&p.chain, &mut |b| ids.push(b.id.clone()));
        let mut seen = 0;
        for id in ids {
            let block = find_block_mut(&mut p.chain, &id).unwrap();
            for c in block.kind.choices() {
                let now = block.kind.choice(c.name).unwrap_or_else(|| panic!("{id}.{} doesn't read", c.name));
                assert!(c.index_of(&now).is_some(), "{id}.{}: {now:?} not among the options", c.name);
                for (v, _) in &c.options {
                    assert!(block.kind.set_choice(c.name, v), "{id}.{} = {v:?}", c.name);
                    assert_eq!(block.kind.choice(c.name).as_ref(), Some(v));
                    seen += 1;
                }
            }
            assert!(!block.kind.set_choice("nope", &ChoiceValue::Flag(true)));
        }
        assert!(seen > 40, "{seen}");
    }

    #[test]
    fn values_a_block_doesnt_take_are_refused() {
        let mut p = load("Blocks.Phaser.new('ph', {}), Blocks.Compressor.new('c', {})");
        let ph = find_block_mut(&mut p.chain, "ph").unwrap();
        assert!(!ph.kind.set_choice("stages", &ChoiceValue::Number(5.0)));
        assert!(!ph.kind.set_choice("stages", &ChoiceValue::Text("4".into())));
        assert_eq!(ph.kind.choice("stages"), Some(ChoiceValue::Number(6.0)));
        let c = find_block_mut(&mut p.chain, "c").unwrap();
        assert!(!c.kind.set_choice("lookahead", &ChoiceValue::Number(25.0)));
        assert!(c.kind.set_choice("lookahead", &ChoiceValue::Number(3.0)), "any 0..20 ms, not just the listed ones");
        assert_eq!(c.kind.choices()[1].index_of(&ChoiceValue::Number(3.0)), Some(4), "nearest listed: 2 ms");
    }
}
