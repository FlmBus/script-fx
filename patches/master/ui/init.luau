-- Master's surface: short-term loudness over time against the target, the four readouts (loudness
-- now, true peak, the limiter's gain reduction, AutoGain's gain), and the six macros.

local style = require("@self/style")
local History = require("@self/history")
local Readout = require("@self/readout")
local Knob = require("@self/knob")

-- (`stereo` and `auto_gain`, not `width` and `level`: a component's own props mustn't reuse the
-- names the engine gives it, see Inputs.)
export type SurfaceProps = {
  loudness: Macro, ceiling: Macro, tone: Macro, punch: Macro, glue: Macro, stereo: Macro,
  lufs: LoudnessMeterBlock, peak: LoudnessMeterBlock, limit: LimiterBlock, auto_gain: AutoGainBlock,
}

local Background = Component.define {
  name = "Background",
  render = function(p: Props<{}>)
    return {
      SVG.rect { x = 0, y = 0, w = p.width, h = p.height, fill = style.BG },
      SVG.text { x = 30, y = 46, text = "MASTER", size = 22, weight = "bold", spacing = 6, fill = style.TEXT },
      SVG.text { x = 186, y = 46, text = "LOUDNESS · TRUE PEAK · GLUE", size = 9, spacing = 2.5, fill = style.DIM },
    }
  end,
}

local Surface = Component.define {
  name = "Surface",
  render = function(p: Props<SurfaceProps>)
    local items: { Part } = {
      Background.new {},
      History.new { key = "history", source = p.lufs, bind = p.loudness, x = 30, y = 64, w = 590, h = 270 },
    }
    -- the readouts, a column beside the graph
    local rows: { { key: string, label: string, kind: string, unit: string, source: MeteredBlock } } = {
      { key = "now", label = "SHORT-TERM", kind = "lufs", unit = "LUFS", source = p.lufs },
      { key = "tp", label = "TRUE PEAK", kind = "dbtp", unit = "dBTP", source = p.peak },
      { key = "gr", label = "LIMITER", kind = "gr", unit = "dB GR", source = p.limit },
      { key = "gain", label = "AUTO GAIN", kind = "gain", unit = "dB", source = p.auto_gain },
    }
    for i, r in rows do
      items[#items + 1] = Readout.new { key = r.key, label = r.label, kind = r.kind, unit = r.unit, source = r.source,
                                        bind = p.ceiling, x = 634, y = 64 + (i - 1) * 69, w = 176, h = 62 }
    end
    -- the controls
    local knobs: { { key: string, label: string, bind: Macro } } = {
      { key = "loudness", label = "LOUDNESS", bind = p.loudness }, { key = "ceiling", label = "CEILING", bind = p.ceiling },
      { key = "tone", label = "TONE", bind = p.tone }, { key = "punch", label = "PUNCH", bind = p.punch },
      { key = "glue", label = "GLUE", bind = p.glue }, { key = "width", label = "WIDTH", bind = p.stereo },
    }
    for i, k in knobs do
      items[#items + 1] = Knob.new { key = k.key, label = k.label, bind = k.bind, x = 45 + (i - 1) * 128, y = 360 }
    end
    return items
  end,
}

return { Surface = Surface }
