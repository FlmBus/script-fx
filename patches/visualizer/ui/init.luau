-- The Visualizer's surface: four styles, picked by the Style macro (p.choice: 1 Bloom, 2 Spectrum,
-- 3 Scope, 4 Stereo) and by the switch at its foot.
--   Bloom     soft colour clouds that breathe with four bands, a thump on each hit in the lows,
--             a flash on each hit in the high mids (Meters: levels and hit pulses)
--   Spectrum  the output's spectrum as a glowing curve (Series.SPECTRUM)
--   Scope     the waveform, standing still on a steady tone (Series.WAVEFORM)
--   Stereo    a vectorscope: how wide and how mono-safe the sound is (Series.STEREO)
-- Every glow is a `soft` copy of the crisp line: drawn small, blurred, stretched back up — cheap
-- at any size. A component reads one `source` or `series`, so each layer is its own component.

local Clouds = require("@self/clouds")
local Thump = require("@self/thump")
local Flash = require("@self/flash")
local Spectrum = require("@self/spectrum")
local Scope = require("@self/scope")
local Stereo = require("@self/stereo")
local StyleSwitch = require("@self/style_switch")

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

local function bloom(items: { Part })
  for i, b in BANDS do
    items[#items + 1] = Clouds.new { key = "cloud" .. i, source = b.meter, color = b.color,
                                     cx = b.x, cy = b.y, radius = b.r, speed = b.speed, seed = i,
                                     animated = true, soft = 70 }
  end
  items[#items + 1] = Thump.new { source = Meters.LOW_HIT, color = "#ff5c93", soft = 28 }
  items[#items + 1] = Flash.new { source = Meters.HIGH_MID_HIT, color = "#8fe6ff", soft = 60 }
end

-- The plots leave room at the foot for the style switch.
local PLOT = { x = 30, y = 40, w = 780, h = 460 }

local function spectrum(items: { Part })
  items[#items + 1] = Spectrum.new { key = "spectrum_glow", series = Series.SPECTRUM, fill = false, width_px = 10,
                                     x = PLOT.x, y = PLOT.y, w = PLOT.w, h = PLOT.h, soft = 18 }
  items[#items + 1] = Spectrum.new { key = "spectrum", series = Series.SPECTRUM, fill = true, width_px = 2,
                                     x = PLOT.x, y = PLOT.y, w = PLOT.w, h = PLOT.h }
end

local function scope(items: { Part })
  items[#items + 1] = Scope.new { key = "scope_glow", series = Series.WAVEFORM, width_px = 12,
                                  x = PLOT.x, y = PLOT.y, w = PLOT.w, h = PLOT.h, soft = 16 }
  items[#items + 1] = Scope.new { key = "scope", series = Series.WAVEFORM, width_px = 2,
                                  x = PLOT.x, y = PLOT.y, w = PLOT.w, h = PLOT.h }
end

local function stereo(items: { Part })
  items[#items + 1] = Stereo.Guides.new { key = "guides", x = PLOT.x, y = PLOT.y, w = PLOT.w, h = PLOT.h }
  items[#items + 1] = Stereo.Stereo.new { key = "stereo_glow", series = Series.STEREO, color = "#5ee0ff", width_px = 6,
                                          x = PLOT.x, y = PLOT.y, w = PLOT.w, h = PLOT.h, soft = 14 }
  items[#items + 1] = Stereo.Stereo.new { key = "stereo", series = Series.STEREO, color = "#d8f7ff", width_px = 1,
                                          x = PLOT.x, y = PLOT.y, w = PLOT.w, h = PLOT.h }
end

local STYLES = { bloom, spectrum, scope, stereo }

export type SurfaceProps = { style: Macro }

local Surface = Component.define {
  name = "Surface",
  render = function(p: Props<SurfaceProps>)
    local items: { Part } = { Base.new { soft = 40 } }
    STYLES[p.choice or 1](items)
    items[#items + 1] = StyleSwitch.new { key = "switch", bind = p.style, x = 270, y = 522, w = 300, h = 22 }
    return items
  end,
}

return { Surface = Surface }
