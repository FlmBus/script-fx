-- Spectrum: the output's spectrum as a glowing curve, lows warm on the left, highs cool on the right
-- (the same colours as Bloom's clouds). p.series: 96 bands, 0..1 (Series.SPECTRUM).
-- `fill`: the area under the curve too (the glow copy draws only the line).
local fmt = string.format

export type SpectrumProps = { fill: boolean, width_px: number }

-- low → high, Bloom's band colours
local STOPS: { Stop } = { { 0, "#ff3d7f", 1 }, { 0.35, "#ff9f43", 1 }, { 0.7, "#3dd6ff", 1 }, { 1, "#9b7bff", 1 } }

local Spectrum = Component.define {
  name = "Spectrum",
  render = function(p: Props<SpectrumProps>)
    local s: { number } = p.series or {}
    if #s < 2 then
      return {}
    end
    local w, h = p.width, p.height
    local floor = h * 0.86 -- the curve's baseline; 1 reaches the top margin
    local pts = table.create(#s)
    for i, v in s do
      pts[i] = fmt("%s%.1f %.1f", i == 1 and "M" or "L", (i - 1) / (#s - 1) * w, floor - v * floor * 0.82)
    end
    local line = table.concat(pts, " ")
    local stroke, dstroke = SVG.linear { stops = STOPS, from = { 0, 0 }, to = { 1, 0 } }
    local out: { Part } = { dstroke, SVG.path { d = line, fill = "none", stroke = fmt("url(#%s)", stroke), width = p.width_px, cap = "round" } }
    if p.fill then
      local area, darea = SVG.linear { stops = { { 0, "#ffffff", 0.18 }, { 1, "#ffffff", 0 } }, from = { 0, 0 }, to = { 0, 1 } }
      table.insert(out, 1, darea)
      table.insert(out, 2, SVG.path { d = line .. fmt(" L%.1f %.1f L0 %.1f Z", w, floor, floor), fill = fmt("url(#%s)", area) })
    end
    return out
  end,
}

return Spectrum
