-- The pump: on a hit in the lows (p.level = the hit pulse, jumping to 0.5..1 and fading over
-- 180 ms) a ring bursts out of the middle and fades as it grows, with a glow behind it.
local Thump = Component.define {
  name = "Thump",
  render = function(p: Props<{ color: string }>)
    local hit = p.level or 0
    if hit < 0.02 then
      return {}
    end
    local cx, cy = p.width / 2, p.height / 2
    local grow = 1 - hit -- 0 at the hit, towards 1 as it fades
    return {
      SVG.circle { cx = cx, cy = cy, r = 120 + 160 * grow, fill = p.color, opacity = 0.35 * hit },
      SVG.circle { cx = cx, cy = cy, r = 150 + 300 * grow, fill = "none", stroke = p.color,
                   width = 40 * hit + 8, opacity = 0.9 * hit },
    }
  end,
}

return Thump
