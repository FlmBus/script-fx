-- One band's cloud: a few overlapping blobs drifting on slow loops around (cx, cy) (fractions of
-- the surface). The band's level (p.level, 0..1 = -60..0 dBFS) swells and brightens them.
local fmt = string.format

export type CloudProps = { color: string, cx: number, cy: number, radius: number, speed: number, seed: number }

local Clouds = Component.define {
  name = "Clouds",
  render = function(p: Props<CloudProps>)
    -- below about -42 dBFS the cloud rests; 0 dBFS = full size
    local lvl = Util.clamp(((p.level or 0) - 0.3) / 0.7, 0, 1)
    local t = (p.time or 0) * p.speed * math.pi * 2
    local w, h = p.width, p.height
    local out: { Part } = {}
    for k = 1, 3 do
      local a = t * (0.7 + 0.25 * k) + p.seed * 1.7 + k * 2.1
      local x = w * p.cx + math.cos(a) * w * 0.10 * k
      local y = h * p.cy + math.sin(a * 1.3) * h * 0.08 * k
      local r = p.radius * (0.55 + 0.25 * k / 3) * (0.55 + 0.75 * lvl)
      out[#out + 1] = SVG.circle { cx = x, cy = y, r = r, fill = p.color, opacity = (0.12 + 0.5 * lvl) / k }
    end
    return out
  end,
}

return Clouds
