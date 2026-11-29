-- Air: sparkle for dull vocals, overheads, acoustic guitar, a mix bus.
--
--   input ─┬─────────────────────────────────────────────────┬─ air shelf → smooth → output
--          └ (crossfade by Sparkle) dry + exciter ───────────┘
--             exciter = high-pass (Focus) → drive → low-pass: new harmonics made from the
--             highs only, so the lows and mids never get dirty
--
-- Why two parts: a shelf only turns up what's already there; a dull recording has little up
-- there to turn up. The exciter *makes* high harmonics out of the upper mids. Smooth (a de-esser
-- after both) keeps the added top from getting spitty.
-- The lesson: parallel processing on one band (a Parallel whose second branch is itself a
-- dry + effect sum), and a crossfade that is exactly the dry signal at zero.

local focus_hp = Blocks.HighPass.new("focus", { freq = 5000, slope = 24 })
local exciter  = Blocks.Drive.new("exciter", { amount = 18 })
local excited = Chain.new {
  Blocks.Parallel.new("dry_plus_harmonics", { branches = {
    Chain.new(),
    Chain.new { focus_hp, exciter, Blocks.LowPass.new("tame", { freq = 16000 }), Blocks.Gain.new("exciter_level", { db = -12 }) },
  } }),
}
local sparkle_mix = Blocks.Parallel.new("sparkle_mix", { branches = { Chain.new(), excited }, mix = 0 })
local shelf = Blocks.HighShelf.new("air", { freq = 10000, q = 0.6, gain = 0 })
local smooth = Blocks.DeEsser.new("smooth", { freq = 6500, threshold = 0, range = 8 })
local out = Blocks.Gain.new("out", { db = 0 })

local macros = {
  Macro.new("air", "Air", { default = 0.35 }):drives(shelf.params.gain, { from = 0, to = 9 }),
  Macro.new("sparkle", "Sparkle", { default = 0.3 })
    :drives(sparkle_mix.params.mix, { from = 0, to = 100 })
    :drives(exciter.params.amount, { from = 12, to = 24 }),
  -- lower = the harmonics start lower (fuller, edgier); higher = only the very top
  Macro.new("focus", "Focus", { default = 0.5 }):drives(focus_hp.params.freq, { from = 2500, to = 10000, curve = "exp" }),
  Macro.new("smooth", "Smooth", { default = 0.2 }):drives(smooth.params.threshold, { from = 0, to = -40 }),
  Macro.new("output", "Output", { default = 0.5 }):drives(out.params.db, { from = -12, to = 12 }),
}

-- Styles: macro positions (0..1); what a style doesn't name stays at the patch's default.
local snapshots: { Snapshot } = {
  { name = "Vocal",     macros = { air = 0.45, sparkle = 0.35, focus = 0.55, smooth = 0.35 } },
  { name = "Overheads", macros = { air = 0.4,  sparkle = 0.2,  focus = 0.75, smooth = 0.15 } },
  { name = "Acoustic",  macros = { air = 0.35, sparkle = 0.4,  focus = 0.4,  smooth = 0.2 } },
  { name = "Mix bus",   macros = { air = 0.25, sparkle = 0.12, focus = 0.7,  smooth = 0.1 } },
}
return Patch.new("Air", {
  author = "FlmBus",
  description = "Sparkle for dull vocals",
  chain = Chain.new { sparkle_mix, shelf, smooth, out },
  macros = macros,
  snapshots = snapshots,
  theme = { colors = { accent = "#9be7ff", bg = "#0e1722", ink = "#e9f6ff" } },
})
