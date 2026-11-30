-- Tamer: calms harsh resonances in vocals, cymbals, guitars — only while they ring out.
--
--   input → 8 dynamic EQ cuts, spread over the harsh range → output
--
-- Each band is a dynamic EQ: it does nothing until *its own* narrow band gets loud, then cuts just
-- that band, just then. A static EQ cut would dull the sound all the time; this one only ducks the
-- resonance when it pokes out. The bands are made by a loop, spaced evenly in pitch (log
-- frequency) — change BANDS or the range and the whole patch follows.
-- The lesson: code builds the chain, and one macro moves many knobs (Focus moves all eight
-- frequencies, keeping their spacing).

local BANDS = 8
local LOW, HIGH = 2000, 8000     -- the default range: where vocals and cymbals get harsh

local chain = Chain.new()
local eqs: { DynamicEqBlock } = {}
for i = 1, BANDS do
  local t = (i - 1) / (BANDS - 1)
  local freq = LOW * (HIGH / LOW) ^ t
  local eq = Blocks.DynamicEq.new("band" .. i, {
    freq = freq, q = 4, threshold = -30, ratio = 4, range = 6, attack = 3, release = 80, mode = "cut",
  })
  eqs[i] = eq
  chain:add(eq)
end
local out = Blocks.Gain.new("out", { db = 0 })
chain:add(out)

-- one macro, one setting on every band
local function all(m: Macro, param: string, o: { from: number, to: number, curve: ("lin" | "exp")? }): Macro
  for _, eq in eqs do
    m:drives((eq.params :: any)[param], o)
  end
  return m
end

local depth = all(Macro.new("depth", "Depth", { default = 0.5 }), "range", { from = 0, to = 12 })
local sensitivity = all(Macro.new("sensitivity", "Sensitivity", { default = 0.5 }), "threshold", { from = -10, to = -50 })
local sharpness = all(Macro.new("sharpness", "Sharpness", { default = 0.5 }), "q", { from = 1.5, to = 10, curve = "exp" })
local speed = Macro.new("speed", "Speed", { default = 0.5 })
for _, eq in eqs do
  speed:drives(eq.params.attack, { from = 20, to = 0.5, curve = "exp" })
  speed:drives(eq.params.release, { from = 300, to = 30, curve = "exp" })
end
-- Focus slides the whole range: two octaves lower (boxy, 500 Hz–2 kHz) to an octave higher
-- (fizz and air, 4–16 kHz), the middle is the default 2–8 kHz
local focus = Macro.new("focus", "Focus", { default = 2 / 3 })
for i, eq in eqs do
  local f = LOW * (HIGH / LOW) ^ ((i - 1) / (BANDS - 1))
  focus:drives(eq.params.freq, { from = f / 4, to = f * 2, curve = "exp" })
end
local output = Macro.new("output", "Output", { default = 0.5 }):drives(out.params.db, { from = -12, to = 12 })

-- Styles. Focus: 0 = 0.5–2 kHz (boxy), 2/3 = 2–8 kHz (harsh), 1 = 4–16 kHz (cymbals, fizz).
local snapshots: { Snapshot } = {
  { name = "Harsh vocal", macros = { depth = 0.5,  sensitivity = 0.5,  focus = 2 / 3, sharpness = 0.5,  speed = 0.55 } },
  { name = "Cymbals",     macros = { depth = 0.45, sensitivity = 0.45, focus = 1,     sharpness = 0.55, speed = 0.65 } },
  { name = "Guitar fizz", macros = { depth = 0.45, sensitivity = 0.5,  focus = 0.86,  sharpness = 0.45, speed = 0.5 } },
  { name = "Boxy",        macros = { depth = 0.45, sensitivity = 0.45, focus = 0,     sharpness = 0.35, speed = 0.4 } },
}
return Patch.new("Tamer", {
  author = "FlmBus",
  description = "Calms harsh resonances",
  chain = chain,
  macros = { depth, sensitivity, focus, sharpness, speed, output },
  snapshots = snapshots,
  theme = { colors = { accent = "#ffb86b", bg = "#1a1410", ink = "#fff1e3" } },
})
