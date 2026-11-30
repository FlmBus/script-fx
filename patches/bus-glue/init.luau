-- Bus Glue: the gentle set-and-forget chain for a mix bus, drum bus or a group of instruments.
--
--   glue compressor → tilt EQ → warmth (parallel drive) → width (mid/side) → soft clip → output
--   the compressor's detector hears the bus high-passed, so the kick doesn't pump it
--
-- Right at its defaults: 2:1, slow attack (transients pass), release that follows the music,
-- a little warmth, the lows kept mono. Turn Glue up for more cohesion, Tilt for darker/brighter
-- without touching the balance in the middle, Clip to shave the last peaks.
-- The lesson: a patch whose defaults are already the sound; every macro is a refinement.

local comp = Blocks.Compressor.new("glue", {
  threshold = -18, ratio = 2, attack = 30, release = 200, program = 60, knee = 6, auto_makeup = true,
  detector_chain = Chain.new { Blocks.HighPass.new("glue_sc", { freq = 90, slope = 12 }) },
})
local low = Blocks.LowShelf.new("tilt_low", { freq = 250, q = 0.6, gain = 0 })
local high = Blocks.HighShelf.new("tilt_high", { freq = 4000, q = 0.6, gain = 0 })
local drive = Blocks.Drive.new("warm_drive", { amount = 6 })
local warmth = Blocks.Parallel.new("warmth", { branches = { Chain.new(), Chain.new { drive } }, mix = 0 })
local side = Blocks.Gain.new("side_level", { db = 0 })
local width = Blocks.MidSide.new("width", {
  mid = Chain.new(),
  side = Chain.new { Blocks.HighPass.new("mono_lows", { freq = 100, slope = 24 }), side },
})
local clip = Blocks.Clipper.new("clip", { ceiling = -0.3, softness = 60, drive = 0 })
local out = Blocks.Gain.new("out", { db = 0 })

local macros = {
  Macro.new("glue", "Glue", { default = 0.4 }):drives(comp.params.threshold, { from = -6, to = -36 }),
  -- left = darker (lows up, highs down), right = brighter; the middle is flat
  Macro.new("tilt", "Tilt", { default = 0.5 })
    :drives(low.params.gain, { from = 3, to = -3 })
    :drives(high.params.gain, { from = -3, to = 3 }),
  Macro.new("warmth", "Warmth", { default = 0.2 })
    :drives(warmth.params.mix, { from = 0, to = 60 })
    :drives(drive.params.amount, { from = 4, to = 14 }),
  -- the side signal from -6 dB (narrower) to +6 dB (wider); the middle is unchanged
  Macro.new("width", "Width", { default = 0.5 }):drives(side.params.db, { from = -6, to = 6 }),
  Macro.new("clip", "Clip", { default = 0 }):drives(clip.params.drive, { from = 0, to = 6 }),
  Macro.new("output", "Output", { default = 0.5 }):drives(out.params.db, { from = -12, to = 12 }),
}

-- Styles: from barely there to pushed.
local snapshots: { Snapshot } = {
  { name = "Gentle", macros = { glue = 0.3, tilt = 0.5,  warmth = 0.15, width = 0.5,  clip = 0 } },
  { name = "Punchy", macros = { glue = 0.5, tilt = 0.55, warmth = 0.25, width = 0.5,  clip = 0.3 } },
  { name = "Loud",   macros = { glue = 0.7, tilt = 0.55, warmth = 0.35, width = 0.55, clip = 0.7 },
    params = { [comp.params.ratio] = 4 } },
}
return Patch.new("Bus Glue", {
  author = "FlmBus",
  description = "Gentle glue for the mix bus",
  chain = Chain.new { comp, low, high, warmth, width, clip, out },
  macros = macros,
  snapshots = snapshots,
  theme = { colors = { accent = "#c9a7ff", bg = "#14111c", ink = "#f1ebff" } },
})
