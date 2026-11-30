-- The Speed switch: the three tape speeds stacked, the picked one lit (bound to the Speed macro,
-- which is a choice because the Tape block's speed is one). A click picks a speed.
local style = require("./style")
local ACCENT, EDGE, TEXT, DIM = style.ACCENT, style.EDGE, style.TEXT, style.DIM

local Speed = Component.define {
  name = "Speed",
  kind = "pills",
  size = { 84, 140 },
  render = function(p: Props<{}>)
    local opts: { string } = p.options or {}
    local n = math.max(1, #opts)
    local h = 94 / n -- the pills' part; the label sits below, like the knobs'
    local out: { Part } = {
      SVG.rect { x = 0.5, y = 0.5, w = p.width - 1, h = 94, rx = 10, fill = "#120f15", stroke = EDGE, width = 1 },
      SVG.text { x = p.width / 2, y = 108, text = "SPEED", size = 10, weight = "bold", spacing = 1.5, anchor = "middle", fill = TEXT },
    }
    -- fastest on top, like a deck's switch
    for i, o in opts do
      local on = i == p.choice
      local y = (n - i) * h
      if on then
        out[#out + 1] = SVG.rect { x = 5, y = y + 4, w = p.width - 10, h = h - 8, rx = (h - 8) / 2, fill = ACCENT, opacity = 0.9 }
      end
      out[#out + 1] = SVG.text { x = p.width / 2, y = y + h / 2 + 4, text = o, size = 11, weight = if on then "bold" else "normal",
                                 anchor = "middle", fill = on and "#17141c" or (p.hover and TEXT or DIM) }
    end
    return out
  end,
}

return Speed
