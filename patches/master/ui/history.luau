-- The graph: short-term loudness over the last 15 seconds against the target (a line from the
-- Loudness macro). source = the short-term LoudnessMeter, bind = the Loudness macro.
local style = require("./style")
local fmt = string.format
local TOP, BOTTOM = style.TOP, style.BOTTOM

local SECONDS = 15
local STEP = 0.1 -- a point every 100 ms

local History = Component.define {
  name = "History",
  animated = true,
  render = function(p: Props<{}>)
    local s, t = p.state, p.time or 0
    s.points = s.points or {}
    -- one point per STEP of time, however often the frame clock ticks
    if s.t == nil or t - s.t >= STEP or t < s.t then
      local pts: { number } = s.points
      pts[#pts + 1] = style.db(p.level)
      if #pts > SECONDS / STEP then
        table.remove(pts, 1)
      end
      s.t = t
    end
    local w, h = p.width, p.height
    local function y(lufs: number): number
      return h * (TOP - Util.clamp(lufs, BOTTOM, TOP)) / (TOP - BOTTOM)
    end
    local out: { Part } = {
      SVG.rect { x = 0, y = 0, w = w, h = h, rx = 10, fill = style.PANEL, stroke = style.EDGE, width = 1 },
    }
    for _, g in { -6, -12, -18, -24, -30 } do
      out[#out + 1] = SVG.line { x1 = 0, y1 = y(g), x2 = w, y2 = y(g), stroke = "#ffffff", width = 1, opacity = 0.05 }
      out[#out + 1] = SVG.text { x = 8, y = y(g) - 4, text = tostring(g), size = 9, fill = style.DIM, opacity = 0.7 }
    end
    -- the target, and a band of ±1 LU around it
    local target = style.target(p.value)
    out[#out + 1] = SVG.rect { x = 0, y = y(target + 1), w = w, h = y(target - 1) - y(target + 1), fill = style.ACCENT, opacity = 0.08 }
    out[#out + 1] = SVG.line { x1 = 0, y1 = y(target), x2 = w, y2 = y(target), stroke = style.ACCENT, width = 1.5, opacity = 0.8 }
    out[#out + 1] = SVG.text { x = w - 8, y = y(target) - 6, text = fmt("TARGET %.0f LUFS", target), size = 9, spacing = 1,
                               anchor = "end", fill = style.ACCENT }
    -- the loudness line, newest on the right
    local pts: { number } = s.points
    local n = SECONDS / STEP
    local d = {}
    for i, v in pts do
      local x = w * (1 - (#pts - i) / n)
      d[#d + 1] = fmt("%s%.1f %.1f", #d == 0 and "M" or "L", x, y(v))
    end
    if #d > 1 then
      out[#out + 1] = SVG.path { d = table.concat(d, " "), fill = "none", stroke = style.TEXT, width = 2 }
    end
    return out
  end,
}

return History
