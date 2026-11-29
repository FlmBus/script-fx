//! The note lengths a synced time or rate offers, slowest first (a knob's left end), in beats
//! (quarter notes). A block's `note` choice indexes this list; the modulators' `Hz | sync` rate
//! steps through it. The prelude has the same list (`NOTES` in `prelude.luau`; a test checks).

pub const NOTES: [(&str, f32); 17] = [
    ("4 bars", 16.0),
    ("2 bars", 8.0),
    ("1 bar", 4.0),
    ("1/2.", 3.0),
    ("1/2", 2.0),
    ("1/4.", 1.5),
    ("1/2T", 4.0 / 3.0),
    ("1/4", 1.0),
    ("1/8.", 0.75),
    ("1/4T", 2.0 / 3.0),
    ("1/8", 0.5),
    ("1/16.", 0.375),
    ("1/8T", 1.0 / 3.0),
    ("1/16", 0.25),
    ("1/16T", 1.0 / 6.0),
    ("1/32", 0.125),
    ("1/64", 0.0625),
];

/// The note nearest `beats` (a patch file may say "3/16").
pub fn index(beats: f32) -> usize {
    (0..NOTES.len()).min_by(|&a, &b| (NOTES[a].1 / beats).ln().abs().total_cmp(&(NOTES[b].1 / beats).ln().abs())).unwrap_or(0)
}

/// The note's length in beats for a `note` choice's value (an index, rounded and clamped).
pub fn beats(note: f32) -> f32 {
    NOTES[(note.round().max(0.0) as usize).min(NOTES.len() - 1)].1
}

/// A synced time or rate: `Some(beats)` when `synced` is on (> 0.5).
pub fn synced(synced: f32, note: f32) -> Option<f32> {
    (synced > 0.5).then(|| beats(note))
}
