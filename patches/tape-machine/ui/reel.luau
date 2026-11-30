-- A reel, turning at the tape's speed (bound to the Speed macro: 7.5, 15 or 30 ips → slow, twice
-- as fast, four times).
local style = require("./style")
local REEL_R = style.REEL_R

local Reel = Component.define {
  name = "Reel",
  animated = true,
  size = { 2 * REEL_R + 8, 2 * REEL_R + 8 },
  render = function(p: Props<{ phase: number }>)
    -- Integrate the angle so a speed change never makes the reel jump.
    local s, t = p.state, p.time or 0
    local speed = 45 * 2 ^ (2 * (p.value or 0.5))    -- degrees per second: 45, 90, 180
    s.angle = ((s.angle or 0) + (t - (s.t or t)) * speed) % 360
    s.t = t
    local c = REEL_R + 4
    local parts = {
      SVG.circle { cx = c, cy = c, r = REEL_R, stroke = "#cfc8d6", width = 2, opacity = 0.55 },
      SVG.circle { cx = c, cy = c, r = REEL_R - 6, stroke = "#cfc8d6", width = 1, opacity = 0.2 },
    }
    for i = 0, 2 do
      local a = s.angle + i * 120 + p.phase
      parts[#parts + 1] = SVG.rect { x = c - 5, y = c - REEL_R + 4, w = 10, h = REEL_R - 26, rx = 3,
                                     fill = "#cfc8d6", opacity = 0.75, rotate = { a, c, c } }
    end
    parts[#parts + 1] = SVG.circle { cx = c, cy = c, r = 22, fill = "#cfc8d6" }
    parts[#parts + 1] = SVG.circle { cx = c, cy = c, r = 8, fill = "#1a161d" }
    return parts
  end,
}

return Reel
