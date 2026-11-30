-- The style switch: the Style macro's options as small pills at the foot of the surface, quiet
-- until the pointer comes near (the visual stays the point). A click picks a style; the macro (and
-- so host automation, snapshots, the dock) follows.
local Switch = Component.define {
  name = "StyleSwitch", kind = "pills", size = { 300, 22 },
  render = function(p: Props<{}>)
    local opts: { string } = p.options or {}
    local n = math.max(1, #opts)
    local near = p.hover and 1 or 0 -- brighter while the pointer is over it
    local out: { Part } = {}
    for i, o in opts do
      local on = i == p.choice
      local x, w = (i - 1) * p.width / n + 2, p.width / n - 4
      out[#out + 1] = SVG.rect { x = x, y = 0, w = w, h = p.height, rx = p.height / 2, fill = on and "#5ee0ff" or "#ffffff",
                                 opacity = on and 0.16 + 0.14 * near or 0.04 + 0.06 * near }
      out[#out + 1] = SVG.text { x = x + w / 2, y = p.height / 2 + 4, text = o, size = 11, anchor = "middle",
                                 fill = on and "#e8f9ff" or "#e8e6f2", opacity = on and 0.6 + 0.35 * near or 0.25 + 0.4 * near }
    end
    return out
  end,
}

return Switch
