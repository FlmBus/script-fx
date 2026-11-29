-- Vocal Chain: a lead or backing vocal from raw to finished, in the order an engineer would.
--
--   clean-up (high-pass) → mud (dynamic EQ) → de-ess → level (opto) → peaks (FET)
--   → body → presence → air → warmth → output
--
-- Two compressors in series, each doing less: the opto evens out the phrases slowly, the FET
-- catches what's left fast. "Even" moves both. Mud is a dynamic EQ: it cuts the boxy 300 Hz only
-- when a note booms. No reverb or delay here: put Room / Plate / Spring and Throw Delay on sends.
-- Low latency (no lookahead, no linear phase): fine to record through.
-- The lesson: macros named for the result, each moving the knobs it takes (Even = four).

local cleanup = Blocks.HighPass.new("cleanup", { freq = 80, slope = 24 })
local mud = Blocks.DynamicEq.new("mud", { freq = 300, q = 1.2, threshold = -30, ratio = 3, range = 5, attack = 10, release = 150 })
local deess = Blocks.DeEsser.new("deess", { freq = 5000, threshold = -24, range = 10 })
local opto = Blocks.OptoCompressor.new("level", { threshold = -20, ratio = 3, auto_makeup = true })
local fet = Blocks.FETCompressor.new("peaks", { threshold = -12, ratio = 4, attack = 3, release = 60, auto_makeup = true })
local body = Blocks.PeakEq.new("body", { freq = 220, q = 0.8, gain = 0 })
local presence = Blocks.PeakEq.new("presence", { freq = 3500, q = 0.9, gain = 0 })
local air = Blocks.HighShelf.new("air", { freq = 11000, q = 0.6, gain = 0 })
local warmth = Blocks.Drive.new("warmth", { amount = 6, mix = 0 })
local out = Blocks.Gain.new("out", { db = 0 })

local macros = {
  Macro.new("cleanup", "Clean-up", { default = 0.35 }):drives(cleanup.params.freq, { from = 40, to = 200, curve = "exp" }),
  Macro.new("deess", "De-ess", { default = 0.5 }):drives(deess.params.threshold, { from = -10, to = -50 }),
  Macro.new("even", "Even", { default = 0.5 })
    :drives(opto.params.threshold, { from = -10, to = -36 })
    :drives(opto.params.ratio, { from = 2, to = 4 })
    :drives(fet.params.threshold, { from = -6, to = -20 })
    :drives(fet.params.ratio, { from = 3, to = 8 }),
  -- left = thinner, right = fuller; the middle is flat
  Macro.new("body", "Body", { default = 0.5 }):drives(body.params.gain, { from = -5, to = 5 }),
  Macro.new("presence", "Presence", { default = 0.4 }):drives(presence.params.gain, { from = -4, to = 6 }),
  Macro.new("air", "Air", { default = 0.3 }):drives(air.params.gain, { from = 0, to = 8 }),
  Macro.new("warmth", "Warmth", { default = 0.2 })
    :drives(warmth.params.mix, { from = 0, to = 40 })
    :drives(warmth.params.amount, { from = 4, to = 14 }),
  Macro.new("output", "Output", { default = 0.5 }):drives(out.params.db, { from = -12, to = 12 }),
}

return Patch.new("Vocal Chain", {
  author = "FlmBus",
  chain = Chain.new { cleanup, mud, deess, opto, fet, body, presence, air, warmth, out },
  macros = macros,
  theme = { colors = { accent = "#ff8fa3", bg = "#1a1014", ink = "#ffeef1" } },
})
