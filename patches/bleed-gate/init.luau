-- Bleed Gate: a gate for a drum mic that opens for its own drum, not for the hi-hat or the kick
-- next to it.
--
--   audio ───────────────────────────── gate ── output
--   detector: high-pass → low-pass ───┘  (what the gate *listens* to)
--
-- Why: a snare mic hears the hi-hat almost as loud as the snare, so a plain gate opens on every
-- hat. Here the gate's detector hears only a band around the drum (Tune): the hat is far above
-- it, the kick far below. The audio itself is never filtered.
-- The lesson: the detector chain — a dynamics block listening to something other than what it
-- processes. Lookahead (2 ms) opens the gate just before the hit, so the attack is never cut.

local key_hp = Blocks.HighPass.new("key_low", { freq = 200, slope = 24 })
local key_lp = Blocks.LowPass.new("key_high", { freq = 800, slope = 24 })
local gate = Blocks.Gate.new("gate", {
  threshold = -30, ratio = 20, range = 40, attack = 0.5, hold = 40, release = 120, lookahead = 2,
  detector_chain = Chain.new { key_hp, key_lp },
})
local out = Blocks.Gain.new("out", { db = 0 })

local macros = {
  -- the band the gate listens to, two octaves wide: left = kick (40–160 Hz), middle = snare body
  -- (200–800 Hz), right = toms' and snare's crack (1–4 kHz)
  Macro.new("tune", "Tune", { default = 0.5 })
    :drives(key_hp.params.freq, { from = 40, to = 1000, curve = "exp" })
    :drives(key_lp.params.freq, { from = 160, to = 4000, curve = "exp" }),
  Macro.new("threshold", "Threshold", { default = 0.5 }):drives(gate.params.threshold, { from = -60, to = 0 }),
  -- more = the gate closes sooner after the hit (tighter, drier)
  Macro.new("tightness", "Tightness", { default = 0.4 })
    :drives(gate.params.hold, { from = 120, to = 5 })
    :drives(gate.params.release, { from = 400, to = 30, curve = "exp" }),
  -- how far it closes: a little (natural, some room stays) to fully (clean, isolated)
  Macro.new("range", "Range", { default = 0.45 }):drives(gate.params.range, { from = 0, to = 80 }),
  Macro.new("output", "Output", { default = 0.5 }):drives(out.params.db, { from = -12, to = 12 }),
}

-- Styles. Tune: 0 = kick (40–160 Hz), 0.25 = toms, 0.5 = snare body (200–800 Hz).
local snapshots: { Snapshot } = {
  { name = "Snare",    macros = { tune = 0.5,  threshold = 0.5,  tightness = 0.45, range = 0.45 } },
  { name = "Toms",     macros = { tune = 0.25, threshold = 0.45, tightness = 0.25, range = 0.5 } },
  { name = "Kick in",  macros = { tune = 0.05, threshold = 0.55, tightness = 0.55, range = 0.55 } },
  -- a gentle expander: the room breathes instead of switching
  { name = "Room mic", macros = { tune = 0.3,  threshold = 0.35, tightness = 0.15, range = 0.15 },
    params = { [gate.params.ratio] = 2 } },
}
return Patch.new("Bleed Gate", {
  author = "FlmBus",
  description = "Opens for its own drum only",
  chain = Chain.new { gate, out },
  macros = macros,
  snapshots = snapshots,
  theme = { colors = { accent = "#7cf29a", bg = "#0f1612", ink = "#e6f7ea" } },
})
