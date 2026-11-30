-- Tape Machine: a tape deck. The reels turn at the tape's speed; the VU needle and the glow at the
-- head follow the output. Below: the seven macros. The patch's init.luau passes them in.

local style = require("@self/style")
local Background = require("@self/background")
local Reel = require("@self/reel")
local Vu = require("@self/vu")
local HeadGlow = require("@self/head_glow")
local Knob = require("@self/knob")
local Speed = require("@self/speed")
local REELS, REEL_R, VU, ROW_Y = style.REELS, style.REEL_R, style.VU, style.ROW_Y

export type SurfaceProps = {
  drive: Macro, speed: Macro, wow_flutter: Macro, hiss: Macro, age: Macro, mix: Macro, output: Macro,
}

local Surface = Component.define {
  name = "Surface",
  render = function(p: Props<SurfaceProps>)
    local items: { Part } = {
      Background.new {},
      HeadGlow.new { source = Meters.OUT, x = 360, y = 240, w = 120, h = 110 },
    }
    for i, c in REELS do
      items[#items + 1] = Reel.new { key = "reel" .. i, bind = p.speed, phase = i * 37,
                                     x = c[1] - REEL_R - 4, y = c[2] - REEL_R - 4 }
    end
    items[#items + 1] = Vu.new { source = Meters.OUT, x = VU.x, y = VU.y, w = VU.w, h = VU.h }
    -- the row: Drive, Speed, Wow & Flutter, Hiss, Age | Mix, Output
    local x = 58
    local function knob(key: string, label: string, bind: Macro)
      items[#items + 1] = Knob.new { key = key, label = label, bind = bind, x = x, y = ROW_Y }
      x += 104
    end
    knob("drive", "DRIVE", p.drive)
    items[#items + 1] = Speed.new { key = "speed", bind = p.speed, x = x + 4, y = ROW_Y }
    x += 96
    knob("wow_flutter", "WOW & FLUTTER", p.wow_flutter)
    knob("hiss", "HISS", p.hiss)
    knob("age", "AGE", p.age)
    x += 8
    knob("mix", "MIX", p.mix)
    knob("output", "OUTPUT", p.output)
    return items
  end,
}

return { Surface = Surface }
