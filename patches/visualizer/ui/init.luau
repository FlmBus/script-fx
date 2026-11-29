-- The Visualizer's surface. Layers, back to front:
--   Clouds  one soft colour cloud per band, drifting; size and brightness follow the band's level
--   Thump   a soft ring bursting out of the middle on each low hit (the "pump")
--   Flash   the whole surface lights up on each high-mid hit, then fades (180 ms)
-- Every moving layer is `soft`: drawn small, blurred, stretched back up — cheap at any size.
-- A component reads one `source`, so each band gets its own components.

local Clouds = require("@self/clouds")
local Thump = require("@self/thump")
local Flash = require("@self/flash")

-- low, low mid, high mid, high: warm at the bottom of the spectrum, cool at the top
local BANDS = {
  { meter = Meters.LOW,      color = "#ff3d7f", x = 0.30, y = 0.62, r = 230, speed = 0.05 },
  { meter = Meters.LOW_MID,  color = "#ff9f43", x = 0.70, y = 0.66, r = 190, speed = 0.07 },
  { meter = Meters.HIGH_MID, color = "#3dd6ff", x = 0.62, y = 0.34, r = 170, speed = 0.09 },
  { meter = Meters.HIGH,     color = "#9b7bff", x = 0.36, y = 0.30, r = 150, speed = 0.11 },
}

local Base = Component.define {
  name = "Base",
  render = function(p: Props<{}>)
    local g, dg = SVG.radial { stops = { { 0, "#141026", 1 }, { 1, "#07060d", 1 } }, r = 0.75 }
    return { dg, SVG.rect { x = 0, y = 0, w = p.width, h = p.height, fill = string.format("url(#%s)", g) } }
  end,
}

local Surface = Component.define {
  name = "Surface",
  render = function(p: Props<{}>)
    local items: { Part } = { Base.new { soft = 40 } }
    for i, b in BANDS do
      items[#items + 1] = Clouds.new { key = "cloud" .. i, source = b.meter, color = b.color,
                                       cx = b.x, cy = b.y, radius = b.r, speed = b.speed, seed = i,
                                       animated = true, soft = 70 }
    end
    items[#items + 1] = Thump.new { source = Meters.LOW_HIT, color = "#ff5c93", soft = 28 }
    items[#items + 1] = Flash.new { source = Meters.HIGH_MID_HIT, color = "#8fe6ff", soft = 60 }
    return items
  end,
}

return { Surface = Surface }
