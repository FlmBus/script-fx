-- Visualizer: no effect at all. The chain is empty (the audio passes through untouched, no
-- latency) and the surface draws what plays, in one of four styles picked by the Style macro:
-- Bloom (soft colour clouds that breathe with four bands, a thump on each hit in the lows, a flash
-- on each hit in the high mids), Spectrum, Scope (the waveform) and Stereo (a vectorscope).
-- Style drives nothing: it is a macro of its own options, read by the surface — so the host can
-- automate it and the notch's ‹ › step through the styles (they are snapshots too). UI in ui/.

local ui = require("@self/ui")

local style = Macro.new("style", "Style", { options = { "Bloom", "Spectrum", "Scope", "Stereo" } })

return Patch.new("Visualizer", {
  author = "FlmBus",
  description = "A view of the audio, no effect",
  chain = Chain.new(),
  macros = { style },
  snapshots = {
    { name = "Spectrum", macros = { style = 1 / 3 } },
    { name = "Scope", macros = { style = 2 / 3 } },
    { name = "Stereo", macros = { style = 1 } },
  },
  theme = { colors = { accent = "#5ee0ff", bg = "#07060d", ink = "#e8e6f2" } },
  surface = ui.Surface.new { bind = style, style = style },
})
