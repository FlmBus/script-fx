//! The note lengths a synced time or rate offers, slowest first, in beats (quarter notes). A
//! synced block knob reads its travel as this list (`ParamSpec::note_at`); the modulators'
//! `Hz | sync` rate steps through it. The prelude has the same list (`NOTES` in
//! `prelude.luau`; a test checks).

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

