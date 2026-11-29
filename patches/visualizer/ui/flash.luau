-- The flash: the whole surface lights up on a high-mid hit and fades with the pulse, brightest
-- at the top (a light above the stage), never fully white.
local fmt = string.format

local Flash = Component.define {
  name = "Flash",
  render = function(p: Props<{ color: string }>)
    local hit = p.level or 0
    if hit < 0.02 then
      return {}
    end
    local g, dg = SVG.linear { stops = { { 0, p.color, 0.32 * hit }, { 0.6, p.color, 0.08 * hit }, { 1, p.color, 0 } } }
    return { dg, SVG.rect { x = 0, y = 0, w = p.width, h = p.height, fill = fmt("url(#%s)", g) } }
  end,
}

return Flash
