-- Visualizer: no effect at all. The chain is empty (the audio passes through untouched, no
-- latency) and the surface draws what plays: soft colour clouds that breathe with the four
-- bands, a thump from the middle on every hit in the lows (a kick), a flash on every hit in the
-- high mids (a snare, a clap). Everything it reads is in `Meters` (levels and hit pulses), so it
-- needs no blocks and no params. UI in ui/.

local ui = require("@self/ui")

return Patch.new("Visualizer", {
  author = "FlmBus",
  description = "A view of the audio, no effect",
  chain = Chain.new(),
  theme = { colors = { accent = "#5ee0ff", bg = "#07060d", ink = "#e8e6f2" } },
  surface = ui.Surface.new({}),
})
