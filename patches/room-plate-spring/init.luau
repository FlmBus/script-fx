-- Room / Plate / Spring: one reverb, three characters, for sends and inserts.
--
--   input ─┬───────────────────────────────────────────────────────────────┬─ output
--          └ (Mix) tone: high-pass → low-pass → reverb → duck ──────────────┘
--   Follow (the input's level) pulls the reverb down while the input is loud: ducking
--
-- Why Type is one control: the reverb block has three algorithms — Room (a feedback delay
-- network), Plate (Dattorro's: dense at once, bright, smooth) and Spring (every echo a chirp,
-- the "boing", no lows) — and a patch picking between them is a choice, not three patches.
-- Why the tone filters sit before the reverb: EQ on what goes in keeps the tail clean (no mud
-- from the lows, no fizz from the top) and never touches the dry signal.
-- Why ducking: the tail fills the gaps between phrases and steps back while the singer sings.
-- On a send: Mix all the way up = only the reverb.
-- The lesson: a Parallel for dry/wet with processing only on the wet side, a choice macro on a
-- block's algorithm, and a crossfade (Duck) between a ducked and an unducked copy.

local low_cut = Blocks.HighPass.new("low_cut", { freq = 120, slope = 12 })
local high_cut = Blocks.LowPass.new("high_cut", { freq = 8000, slope = 12 })
local verb = Blocks.Reverb.new("verb", {
  algorithm = "Room", size = 50, decay = 1.5, damping = 20, predelay = 15, width = 100, mix = 100,
})
-- Follow pulls this gain down; Duck crossfades from the untouched tail to the ducked one.
local duck_gain = Blocks.Gain.new("duck_gain", { db = 0 })
local duck = Blocks.Parallel.new("duck", { branches = { Chain.new(), Chain.new { duck_gain } }, mix = 0 })
local space = Blocks.Parallel.new("space", { branches = {
  Chain.new(),
  Chain.new { low_cut, high_cut, verb, duck },
}, mix = 30 })

local macros = {
  Macro.new("type", "Type", { default = 0 }):drives(verb.params.algorithm, { from = "Room", to = "Spring" }),
  Macro.new("size", "Size", { default = 0.5 }):drives(verb.params.size, { from = 0, to = 100 }),
  Macro.new("decay", "Decay", { default = 0.5 }):drives(verb.params.decay, { from = 0.3, to = 8, curve = "exp" }),
  Macro.new("predelay", "Pre-delay", { default = 0.1 }):drives(verb.params.predelay, { from = 0, to = 150 }),
  -- darker ← → brighter (and thinner: the low cut rises with the top)
  Macro.new("tone", "Tone", { default = 0.5 })
    :drives(high_cut.params.freq, { from = 2500, to = 18000, curve = "exp" })
    :drives(low_cut.params.freq, { from = 60, to = 250, curve = "exp" }),
  Macro.new("duck", "Duck", { default = 0 }):drives(duck.params.mix, { from = 0, to = 100 }),
  Macro.new("mix", "Mix", { default = 0.3 }):drives(space.params.mix, { from = 0, to = 100 }),
}

-- the reverb steps back while the input is loud (how deep at full Duck: the route's amount)
local modulators: { ModulatorConfig } = { { id = "follow", attack_ms = 10, release_ms = 300 } }
local assignments: { ModAssignment } = { { source = "follow", destination = duck_gain.params.db, amount = -0.25 } }

-- Styles. Type: 0 Room, 0.5 Plate, 1 Spring; Decay: 0.3 s · 26.7^x (0.25 ≈ 0.7 s, 0.5 ≈ 1.5 s,
-- 0.75 ≈ 3.5 s); Pre-delay: 150 ms · x.
local snapshots: { Snapshot } = {
  { name = "Small room",           macros = { type = 0,   size = 0.2,  decay = 0.25, predelay = 0.03, tone = 0.55, mix = 0.25 } },
  { name = "Drum room",            macros = { type = 0,   size = 0.45, decay = 0.35, predelay = 0.07, tone = 0.65, mix = 0.3 } },
  { name = "Vocal plate",          macros = { type = 0.5, size = 0.5,  decay = 0.55, predelay = 0.4,  tone = 0.45, duck = 0.6, mix = 0.25 } },
  { name = "Bright plate",         macros = { type = 0.5, size = 0.6,  decay = 0.65, predelay = 0.15, tone = 0.85, mix = 0.3 } },
  { name = "Spring (guitar amp)",  macros = { type = 1,   size = 0.4,  decay = 0.45, predelay = 0,    tone = 0.4,  mix = 0.25 },
    params = { [verb.params.width] = 60 } },
  { name = "Spring (dub)",         macros = { type = 1,   size = 0.8,  decay = 0.8,  predelay = 0,    tone = 0.3,  mix = 0.45 },
    params = { [verb.params.width] = 80 } },
}

return Patch.new("Room / Plate / Spring", {
  author = "FlmBus",
  description = "Room, plate or spring reverb",
  chain = Chain.new { space },
  macros = macros,
  snapshots = snapshots,
  modulators = modulators,
  assignments = assignments,
  theme = { colors = { accent = "#7fd8c8", bg = "#0e1517", ink = "#e4f6f2" } },
})
