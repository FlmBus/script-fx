-- A readout: a label, a value and a unit. `kind` says how to read the source's level:
-- "lufs" / "dbtp" (a LoudnessMeter: −60..0), "gr" (a limiter's gain reduction: 0..24 dB),
-- "gain" (AutoGain's gain: 0.5 = 0 dB, ±24 dB). A true peak above the ceiling (bind = the
-- Ceiling macro) turns red.
local style = require("./style")
local fmt = string.format

export type ReadoutProps = { label: string, kind: string, unit: string }

local Readout = Component.define {
  name = "Readout",
  size = { 180, 64 },
  render = function(p: Props<ReadoutProps>)
    local level = p.level or 0
    local text, colour = "–", style.TEXT
    if p.kind == "lufs" or p.kind == "dbtp" then
      local db = style.db(level)
      if level > 0 then
        text = fmt("%.1f", db)
      end
      if p.kind == "dbtp" and level > 0 and db > style.ceiling(p.value) + 0.05 then
        colour = style.WARN
      end
    elseif p.kind == "gr" then
      text = fmt("%.1f", math.abs(level * 24)) -- (abs: no "-0.0")
    else
      text = fmt("%+.1f", (level - 0.5) * 48)
    end
    return {
      SVG.rect { x = 0.5, y = 0.5, w = p.width - 1, h = p.height - 1, rx = 10, fill = style.PANEL, stroke = style.EDGE, width = 1 },
      SVG.text { x = 14, y = 22, text = p.label, size = 9, weight = "bold", spacing = 1.5, fill = style.DIM },
      SVG.text { x = 14, y = 50, text = text, size = 22, weight = "bold", fill = colour },
      SVG.text { x = p.width - 14, y = 50, text = p.unit, size = 10, anchor = "end", fill = style.DIM },
    }
  end,
}

return Readout
