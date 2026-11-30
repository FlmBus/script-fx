-- Master: finish a track to a loudness target — for streaming, a club, a podcast.
--
--   tilt EQ (Tone) → 3 bands, a compressor each (Punch: attacks, Glue: thresholds)
--     → mid/side (the side high-passed: mono bass; Width: the side's level)
--     → AutoGain [ soft clipper → true-peak limiter ] → loudness meters
--
-- Why AutoGain around the clipper and the limiter: Loudness is a *target* in LUFS, not a gain.
-- AutoGain sets the gain going in from the loudness coming out, so whatever the limiter takes
-- away is made up for and the master lands on the target (a closed loop; it settles in a few
-- seconds and holds through pauses). The limiter watches true peaks (the peaks between samples),
-- so the master never goes over the ceiling on a streaming service's or a club's converters.
-- Why the tilt EQ is linear-phase: on a whole mix, phase shifts smear the transients; mastering
-- EQ is the place to spend the latency (~0.2 s, compensated by the host).
-- The lesson: a closed loop (AutoGain) around a chain, per-band dynamics, mid/side, and meters
-- (LUFS, true peak) as patch-surface sources.

local ui = require("@self/ui")

local tilt_low = Blocks.LowShelf.new("tilt_low", { freq = 250, q = 0.6, gain = 0, phase = "linear" })
local tilt_high = Blocks.HighShelf.new("tilt_high", { freq = 4000, q = 0.6, gain = 0, phase = "linear" })

local function band(id: string, threshold: number)
  return Blocks.Compressor.new(id, { threshold = threshold, ratio = 2, attack = 20, release = 150, knee = 6 })
end
local low, mid, high = band("low_comp", -16), band("mid_comp", -18), band("high_comp", -20)
local bands = Blocks.BandSplit.new("bands", {
  crossovers = { 200, 2500 },
  bands = { Chain.new { low }, Chain.new { mid }, Chain.new { high } },
})

local side_gain = Blocks.Gain.new("side_gain", { db = 0 })
local stereo = Blocks.MidSide.new("stereo", {
  mid = Chain.new(),
  side = Chain.new { Blocks.HighPass.new("mono_bass", { freq = 120, slope = 24 }), side_gain },
})

-- the clipper shaves the biggest transients just under full scale, so the limiter works less
local clip = Blocks.Clipper.new("clip", { ceiling = -0.2, softness = 60 })
local limit = Blocks.Limiter.new("limit", { ceiling = -1, release = 60, lookahead = 5, true_peak = true })
local level = Blocks.AutoGain.new("level", { target = -14, range = 30, chain = Chain.new { clip, limit } })

local lufs = Blocks.LoudnessMeter.new("lufs", { measure = "short_term" })
local peak = Blocks.LoudnessMeter.new("true_peak", { measure = "true_peak" })

local macros = {
  -- the target, −20 to −6 LUFS (−14: 3/7)
  Macro.new("loudness", "Loudness", { default = 3 / 7 }):drives(level.params.target, { from = -20, to = -6 }),
  -- the limiter's ceiling, −3 to −0.1 dBTP (−1: 0.69)
  Macro.new("ceiling", "Ceiling", { default = 2 / 2.9 }):drives(limit.params.ceiling, { from = -3, to = -0.1 }),
  -- darker ← → brighter, around 1 kHz
  Macro.new("tone", "Tone", { default = 0.5 })
    :drives(tilt_low.params.gain, { from = 3, to = -3 })
    :drives(tilt_high.params.gain, { from = -3, to = 3 }),
  -- slower attacks let the hits through
  Macro.new("punch", "Punch", { default = 0.5 })
    :drives(low.params.attack, { from = 5, to = 60, curve = "exp" })
    :drives(mid.params.attack, { from = 3, to = 40, curve = "exp" })
    :drives(high.params.attack, { from = 1, to = 25, curve = "exp" }),
  -- lower thresholds: more compression, the mix holds together
  Macro.new("glue", "Glue", { default = 0.35 })
    :drives(low.params.threshold, { from = -6, to = -30 })
    :drives(mid.params.threshold, { from = -6, to = -30 })
    :drives(high.params.threshold, { from = -6, to = -30 }),
  -- the side's level: narrower ← 0 dB at 0.8 → wider
  Macro.new("width", "Width", { default = 0.8 }):drives(side_gain.params.db, { from = -24, to = 6 }),
}

-- Loudness = (LUFS + 20) / 14; Ceiling = (dBTP + 3) / 2.9.
local snapshots: { Snapshot } = {
  { name = "Streaming", macros = { loudness = 3 / 7,  ceiling = 2 / 2.9,   glue = 0.45, punch = 0.5 } },
  { name = "Loud",      macros = { loudness = 11 / 14, ceiling = 2 / 2.9,  glue = 0.55, punch = 0.4 } },
  { name = "Club",      macros = { loudness = 13 / 14, ceiling = 2.7 / 2.9, glue = 0.6, punch = 0.35, width = 0.75 } },
  { name = "Podcast",   macros = { loudness = 2 / 7,  ceiling = 2 / 2.9,   glue = 0.5,  punch = 0.4, tone = 0.45, width = 0.55 } },
  { name = "Gentle",    macros = { loudness = 3 / 7,  ceiling = 2 / 2.9,   glue = 0.15, punch = 0.7 } },
}

return Patch.new("Master", {
  author = "FlmBus",
  description = "Finish a mix to a loudness target",
  chain = Chain.new { tilt_low, tilt_high, bands, stereo, level, lufs, peak },
  macros = macros,
  snapshots = snapshots,
  theme = { colors = { accent = "#8ab4ff", bg = "#0c1018", ink = "#e6ecf8" } },
  surface = ui.Surface.new {
    loudness = macros[1], ceiling = macros[2], tone = macros[3], punch = macros[4], glue = macros[5], stereo = macros[6],
    lufs = lufs, peak = peak, limit = limit, auto_gain = level,
  },
})
