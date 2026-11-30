-- A knob: static body + moving value arc, pointer and value text. Drawn for its box (default
-- 100 × 140), so seven controls fit in the row.
local style = require("./style")
local fmt = string.format
local ACCENT, TEXT, DIM = style.ACCENT, style.TEXT, style.DIM

local function geometry(p: { width: number }): (number, number, number, number)
  local cx = p.width / 2
  return cx, 48, 38, 28 -- centre x, centre y, arc radius, cap radius
end

local KnobBody = Component.define {
  name = "KnobBody",
  render = function(p: Props<{ label: string }>)
    local cx, cy, ra, rc = geometry(p)
    local cap, dcap = SVG.radial { cx = 0.38, cy = 0.32, r = 0.75, stops = { { 0, "#4e4456" }, { 1, "#1d1821" } } }
    return {
      dcap,
      SVG.arc { cx = cx, cy = cy, r = ra, from = -135, to = 135, stroke = "#ffffff", width = 4, opacity = 0.08 },
      SVG.circle { cx = cx + 1, cy = cy + 3, r = rc, fill = "#000000", opacity = 0.35 },
      SVG.circle { cx = cx, cy = cy, r = rc, fill = fmt("url(#%s)", cap), stroke = "#0b090d", width = 1 },
      SVG.text { x = cx, y = 108, text = p.label, size = 10, weight = "bold", spacing = 1.5, anchor = "middle", fill = TEXT },
    }
  end,
}

local KnobValue = Component.define {
  name = "KnobValue",
  render = function(p: Props<{ v: number?, text: string?, active: boolean }>)
    local cx, cy, ra, rc = geometry(p)
    local deg = -135 + 270 * (p.v or 0)
    return {
      SVG.arc { cx = cx, cy = cy, r = ra, from = -135, to = deg, stroke = ACCENT, width = 4, glow = p.active and 4 or nil },
      SVG.rect { x = cx - 2, y = cy - rc + 2, w = 4, h = 13, rx = 2, fill = TEXT, rotate = { deg, cx, cy } },
      SVG.text { x = cx, y = 126, text = p.text or "", size = 10, anchor = "middle", fill = p.active and ACCENT or DIM },
    }
  end,
}

local Knob = Component.define {
  name = "Knob",
  kind = "knob",
  size = { 100, 140 },
  render = function(p: Props<{ label: string }>)
    return {
      KnobBody.new { label = p.label },
      KnobValue.new { v = p.value, text = p.display, active = p.dragging or p.hover },
    }
  end,
}

return Knob
