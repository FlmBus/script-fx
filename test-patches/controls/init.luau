-- Test patch: every kind of control on a patch surface (ui/) — a switch, pills, a select, a
-- timed knob with its ms | ♪ switch (Serum-style: one knob, read as notes when synced), LEDs —
-- bound to params and to macros.
local ui = require("@self/ui")

local echo = Blocks.Delay.new("echo", { sync = "1/8.", feedback = 40, mix = 30 })
local trem = Blocks.Tremolo.new("trem", { sync = "1/8", depth = 40, shape = "sine" })
local verb = Blocks.Reverb.new("verb", { mix = 20 })
local gate = Blocks.Gate.new("gate", { threshold = -50 })

local time = Macro.new("time", "Time"):drives(echo.params.time, { from = "1/16", to = "1/2" })
local freeze = Macro.new("freeze", "Freeze"):drives(verb.params.freeze)
local depth = Macro.new("depth", "Depth"):drives(trem.params.depth)
-- the tremolo's rate over a few note lengths
local div = Macro.new("div", "Pulse"):drives(trem.params.rate, { from = "1/16", to = "1/8" })

return Patch.new("Controls", {
  author = "test",
  chain = Chain.new { gate, echo, trem, verb },
  macros = { time, freeze, depth, div },
  theme = { colors = { accent = "#7ad1ff", bg = "#10161c", ink = "#e6f2fa" } },
  surface = ui.Surface.new({ time = time, div = div, freeze = freeze, echo_time = echo.params.time, echo_synced = echo.params.synced,
                             verb_freeze = verb.params.freeze, gate = gate }),
})
