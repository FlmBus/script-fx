//! What the block modal's knob column shows: a block's controls (its knobs and its choices) in
//! **groups**, one page each (`docs/research/block-displays.md` §3). A group holds at most eight
//! (the modal's 4 × 2); the first is what's reached for most. Blocks whose controls fit one page
//! have one group and show no page pills.
//!
//! Most block types need no declaration: their knobs in the order the type declares them, then
//! their choices, in pages of eight. The big ones say how they group ([`declared`]); anything a
//! declaration doesn't name goes to its last group, so a new knob never disappears.
//!
//! Two kinds of cell aren't one param each: a **timed** knob (a rate, time or length that can
//! follow the host tempo) takes in the block's `synced` and `note` settings and switches between
//! them with pills (`ms | ♪`); a dynamics block gets an **LED** that says when it is working.

use patch::chain::BlockKind;
use patch::{BlockSpec, Choice, Patch};

/// The most controls one page holds.
pub const PAGE: usize = 8;

/// One control in the knob column.
#[derive(Debug, Clone)]
pub enum Item {
    /// A param: a knob, or a toggle / choice (by its `ParamSpec::control`).
    Param(usize),
    /// A time or rate that can follow the tempo: the knob, its `synced` switch and its `note`.
    Timed { value: usize, synced: usize, note: usize },
    /// A setting fixed when the graph is built (`patch::choices`).
    Choice(Choice),
    /// Read-only: lit while the block's meter says it is working.
    Led { label: &'static str, meter: usize, kind: LedKind },
}

/// What an LED reads from its block's meter (0..1 = 0..24 dB of reduction or attenuation).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LedKind {
    /// Lit while the block reduces by at least ½ dB (compressors, limiter, de-esser, dynamic EQ).
    Reducing,
    /// Lit while a gate is open (attenuating less than 1 dB).
    Open,
}

impl LedKind {
    /// Is it lit at this meter value?
    pub fn lit(self, meter: f32) -> bool {
        match self {
            LedKind::Reducing => meter * 24.0 >= 0.5,
            LedKind::Open => meter * 24.0 < 1.0,
        }
    }
}

/// The settings a timed knob takes in, by name.
const TIMED: [&str; 3] = ["rate", "time", "length"];

#[derive(Debug, Clone)]
pub struct Group {
    pub name: String,
    pub items: Vec<Item>,
}

/// The block's controls, grouped (at least one group, possibly empty).
pub fn groups(patch: &Patch, block: &BlockSpec) -> Vec<Group> {
    // Every control by its name: a knob's is its param id after "<block id>.".
    let prefix = format!("{}.", block.id);
    let mut controls: Vec<(String, Item)> = block
        .params
        .iter()
        .map(|r| (patch.params[r.0].id.strip_prefix(&prefix).unwrap_or(&patch.params[r.0].id).to_string(), Item::Param(r.0)))
        .collect();
    // A rate/time/length with `synced` and `note`: one timed cell, under the knob's name.
    let find = |name: &str| controls.iter().position(|(n, _)| n == name);
    if let (Some(s), Some(n)) = (find("synced"), find("note")) {
        let param = |k: usize| match controls[k].1 {
            Item::Param(i) => i,
            _ => unreachable!(),
        };
        if let Some(t) = TIMED.iter().find_map(|t| find(t)) {
            let item = Item::Timed { value: param(t), synced: param(s), note: param(n) };
            controls[t].1 = item;
            let (s, n) = (s.max(n), s.min(n));
            controls.remove(s);
            controls.remove(n);
        }
    }
    controls.extend(block.kind.choices().into_iter().map(|c| (c.name.to_string(), Item::Choice(c))));
    if let Some(meter) = patch.meters.iter().position(|m| *m == block.id) {
        let led = match &block.kind {
            BlockKind::Gate { .. } => Some(Item::Led { label: "Open", meter, kind: LedKind::Open }),
            k if k.is_compressor() => Some(Item::Led { label: "Reducing", meter, kind: LedKind::Reducing }),
            BlockKind::Limiter { .. } => Some(Item::Led { label: "Limiting", meter, kind: LedKind::Reducing }),
            BlockKind::DeEsser { .. } | BlockKind::DynamicEq { .. } => Some(Item::Led { label: "Working", meter, kind: LedKind::Reducing }),
            _ => None,
        };
        controls.extend(led.map(|l| ("led".to_string(), l)));
    }

    let Some(declared) = declared(&block.kind) else {
        let items: Vec<Item> = controls.into_iter().map(|(_, i)| i).collect();
        if items.len() <= PAGE {
            return vec![Group { name: "Main".into(), items }];
        }
        return items.chunks(PAGE).enumerate().map(|(i, c)| Group { name: format!("{}", i + 1), items: c.to_vec() }).collect();
    };
    let mut out: Vec<Group> = declared
        .iter()
        .map(|(name, names)| Group {
            name: name.to_string(),
            items: names.iter().filter_map(|n| controls.iter().position(|(c, _)| c == n).map(|i| controls[i].1.clone())).collect(),
        })
        .collect();
    let named: Vec<&str> = declared.iter().flat_map(|(_, names)| names.iter().copied()).collect();
    let rest = controls.into_iter().filter(|(n, _)| !named.contains(&n.as_str())).map(|(_, i)| i);
    if let Some(last) = out.last_mut() {
        last.items.extend(rest);
    }
    out.retain(|g| !g.items.is_empty());
    if out.is_empty() {
        out.push(Group { name: "Main".into(), items: Vec::new() });
    }
    out
}

/// The block types that group their controls themselves: (group, control names).
fn declared(kind: &BlockKind) -> Option<&'static [(&'static str, &'static [&'static str])]> {
    if kind.is_compressor() {
        return Some(&[
            ("Main", &["threshold", "ratio", "attack", "release", "knee", "makeup", "auto_makeup", "mix"]),
            ("Detector", &["detector", "window", "feedback", "link", "lookahead", "led"]),
            ("Character", &["ratio_curve", "program", "saturation"]),
        ]);
    }
    None
}

/// The most controls any of the groups holds (the column is laid out for it, so the display
/// doesn't change width between pages).
pub fn widest(groups: &[Group]) -> usize {
    groups.iter().map(|g| g.items.len()).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kitchen_sink() -> Patch {
        Patch::load(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-patches/kitchen-sink")).unwrap()
    }

    #[test]
    fn every_control_is_on_exactly_one_page_and_pages_fit() {
        let p = kitchen_sink();
        patch::chain::walk(&p.chain, &mut |b| {
            let groups = groups(&p, b);
            assert!(!groups.is_empty());
            let mut params: Vec<usize> = Vec::new();
            let mut choices: Vec<&str> = Vec::new();
            for g in &groups {
                assert!(g.items.len() <= PAGE, "{}: page {} has {}", b.id, g.name, g.items.len());
                for i in &g.items {
                    match i {
                        Item::Param(k) => params.push(*k),
                        Item::Timed { value, synced, note } => params.extend([*value, *synced, *note]),
                        Item::Choice(c) => choices.push(c.name),
                        Item::Led { .. } => {}
                    }
                }
            }
            params.sort();
            let mut want: Vec<usize> = b.params.iter().map(|r| r.0).collect();
            want.sort();
            assert_eq!(params, want, "{}", b.id);
            assert_eq!(choices, b.kind.choices().iter().map(|c| c.name).collect::<Vec<_>>(), "{}", b.id);
        });
    }

    #[test]
    fn a_delay_has_one_timed_knob_and_a_gate_an_led() {
        let p = kitchen_sink();
        let mut found = (false, false);
        patch::chain::walk(&p.chain, &mut |b| {
            let items: Vec<Item> = groups(&p, b).into_iter().flat_map(|g| g.items).collect();
            if b.id == "echo" {
                let timed: Vec<_> = items.iter().filter(|i| matches!(i, Item::Timed { .. })).collect();
                assert_eq!(timed.len(), 1);
                let Item::Timed { value, .. } = timed[0] else { unreachable!() };
                assert_eq!(p.params[*value].id, "echo.time");
                found.0 = true;
            }
            if b.id == "gate" {
                assert!(items.iter().any(|i| matches!(i, Item::Led { kind: LedKind::Open, .. })));
                found.1 = true;
            }
        });
        assert_eq!(found, (true, true));
        assert!(LedKind::Open.lit(0.0) && !LedKind::Open.lit(0.5));
        assert!(LedKind::Reducing.lit(1.0 / 24.0) && !LedKind::Reducing.lit(0.0));
    }

    #[test]
    fn the_compressor_has_three_pages() {
        let p = kitchen_sink();
        let mut glue = None;
        patch::chain::walk(&p.chain, &mut |b| if b.id == "glue" { glue = Some(groups(&p, b)) });
        let names: Vec<String> = glue.unwrap().iter().map(|g| g.name.clone()).collect();
        assert_eq!(names, ["Main", "Detector", "Character"]);
    }
}
