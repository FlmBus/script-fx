-- Scope: the output's waveform, a glowing line across the middle that stands still on a steady
-- tone. p.series: 256 points −1..1 over ~43 ms (Series.WAVEFORM).
local fmt = string.format

export type ScopeProps = { width_px: number }

local STOPS: { Stop } = { { 0, "#ff3d7f", 1 }, { 0.5, "#5ee0ff", 1 }, { 1, "#9b7bff", 1 } }

local Scope = Component.define {
  name = "Scope",
  render = function(p: Props<ScopeProps>)
    local s: { number } = p.series or {}
    if #s < 2 then
      return {}
    end
    local w, h = p.width, p.height
    local mid, amp = h / 2, h * 0.38
    local pts = table.create(#s)
    for i, v in s do
      pts[i] = fmt("%s%.1f %.1f", i == 1 and "M" or "L", (i - 1) / (#s - 1) * w, mid - v * amp)
    end
    local g, dg = SVG.linear { stops = STOPS, from = { 0, 0 }, to = { 1, 0 } }
    return { dg, SVG.path { d = table.concat(pts, " "), fill = "none", stroke = fmt("url(#%s)", g), width = p.width_px, cap = "round" } }
  end,
}

return Scope
