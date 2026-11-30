-- A knob: track, value arc, pointer, label and value text.
local style = require("./style")
local fmt = string.format

local function geometry(p: { width: number }): (number, number, number, number)
  return p.width / 2, 40, 32, 23 -- centre x, centre y, arc radius, cap radius
end

local KnobBody = Component.define {
  name = "KnobBody",
  render = function(p: Props<{ label: string }>)
    local cx, cy, ra, rc = geometry(p)
    local cap, dcap = SVG.radial { cx = 0.4, cy = 0.35, r = 0.75, stops = { { 0, "#2c3850" }, { 1, "#151c2a" } } }
    return {
      dcap,
      SVG.arc { cx = cx, cy = cy, r = ra, from = -135, to = 135, stroke = "#ffffff", width = 3, opacity = 0.08 },
      SVG.circle { cx = cx, cy = cy, r = rc, fill = fmt("url(#%s)", cap), stroke = "#0a0e16", width = 1 },
      SVG.text { x = cx, y = 92, text = p.label, size = 10, weight = "bold", spacing = 1.5, anchor = "middle", fill = style.TEXT },
    }
  end,
}

local KnobValue = Component.define {
  name = "KnobValue",
  render = function(p: Props<{ v: number?, text: string?, active: boolean }>)
    local cx, cy, ra, rc = geometry(p)
    local deg = -135 + 270 * (p.v or 0)
    return {
      SVG.arc { cx = cx, cy = cy, r = ra, from = -135, to = deg, stroke = style.ACCENT, width = 3, glow = p.active and 4 or nil },
      SVG.rect { x = cx - 1.5, y = cy - rc + 2, w = 3, h = 10, rx = 1.5, fill = style.TEXT, rotate = { deg, cx, cy } },
      SVG.text { x = cx, y = 108, text = p.text or "", size = 10, anchor = "middle", fill = p.active and style.ACCENT or style.DIM },
    }
  end,
}

local Knob = Component.define {
  name = "Knob",
  kind = "knob",
  size = { 110, 116 },
  render = function(p: Props<{ label: string }>)
    return {
      KnobBody.new { label = p.label },
      KnobValue.new { v = p.value, text = p.display, active = p.dragging or p.hover },
    }
  end,
}

return Knob
