-- Stereo: a vectorscope. Mono is a vertical line, wide stereo spreads sideways, out-of-phase
-- leans towards the horizontal. p.series: 512 left/right pairs −1..1 (Series.STEREO), drawn
-- as one trace (x = (R − L) / √2, y = (L + R) / √2). The distance from the centre is drawn as its
-- square root, so a mix at normal levels fills the picture and full scale still reaches the edge.
-- `Guides` is the still part behind it.
local fmt = string.format

export type StereoProps = { color: string, width_px: number }

local K = 1 / math.sqrt(2)

local function frame(p)
  local size = math.min(p.width, p.height) * 0.84
  return p.width / 2, p.height / 2, size / 2
end

local Stereo = Component.define {
  name = "Stereo",
  render = function(p: Props<StereoProps>)
    local s: { number } = p.series or {}
    if #s < 4 then
      return {}
    end
    local cx, cy, r = frame(p)
    local pts = table.create(#s // 2)
    for i = 1, #s - 1, 2 do
      local l, rt = s[i], s[i + 1]
      local x, y = (rt - l) * K, (l + rt) * K
      local d = math.sqrt(x * x + y * y)
      local k = d > 1e-6 and math.min(math.sqrt(d), 1) / d or 0
      x, y = cx + x * k * r, cy - y * k * r
      pts[#pts + 1] = fmt("%s%.1f %.1f", i == 1 and "M" or "L", x, y)
    end
    return { SVG.path { d = table.concat(pts, " "), fill = "none", stroke = p.color, width = p.width_px, opacity = 0.85 } }
  end,
}

-- The diamond a full-scale signal stays inside, and the mono (vertical) and side (horizontal) axes.
local Guides = Component.define {
  name = "Guides",
  render = function(p: Props<{}>)
    local cx, cy, r = frame(p)
    local d = fmt("M%.1f %.1f L%.1f %.1f L%.1f %.1f L%.1f %.1f Z", cx, cy - r, cx + r, cy, cx, cy + r, cx - r, cy)
    return {
      SVG.path { d = d, fill = "none", stroke = "#ffffff", width = 1, opacity = 0.10 },
      SVG.line { x1 = cx, y1 = cy - r, x2 = cx, y2 = cy + r, stroke = "#ffffff", width = 1, opacity = 0.08 },
      SVG.line { x1 = cx - r, y1 = cy, x2 = cx + r, y2 = cy, stroke = "#ffffff", width = 1, opacity = 0.05 },
      SVG.text { x = cx, y = cy - r - 10, text = "M", size = 10, anchor = "middle", fill = "#e8e6f2", opacity = 0.35 },
      SVG.text { x = cx - r - 12, y = cy + 4, text = "L", size = 10, anchor = "middle", fill = "#e8e6f2", opacity = 0.35 },
      SVG.text { x = cx + r + 12, y = cy + 4, text = "R", size = 10, anchor = "middle", fill = "#e8e6f2", opacity = 0.35 },
    }
  end,
}

return { Stereo = Stereo, Guides = Guides }
