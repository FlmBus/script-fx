local fmt = string.format
local ACCENT, INK, DIM = "#7ad1ff", "#e6f2fa", "#3a4a58"

local function label(x, y, s) return SVG.text { x = x, y = y, text = s, size = 11, anchor = "middle", fill = INK, opacity = 0.7 } end

-- a switch: track and dot, from p.value (0/1)
local Switch = Component.define {
  name = "Switch", kind = "toggle", size = { 80, 34 },
  render = function(p: Props<{ title: string }>)
    local on = (p.value or 0) > 0.5
    return {
      SVG.rect { x = 20, y = 6, w = 40, h = 22, rx = 11, fill = on and ACCENT or DIM },
      SVG.circle { cx = on and 49 or 31, cy = 17, r = 8, fill = on and "#10161c" or INK },
      label(40, p.height + 16, p.title),
    }
  end,
}

-- pills: one part of the box per option, along its longer side (as the engine splits clicks)
local Pills = Component.define {
  name = "Pills", kind = "pills",
  render = function(p: Props<{ title: string }>)
    local opts = p.options or {}
    local n = math.max(1, #opts)
    local across = p.width >= p.height
    local out: { Part } = {}
    for i, o in opts do
      local on = i == p.choice
      local x, y, w, h
      if across then x, y, w, h = (i - 1) * p.width / n + 2, 0, p.width / n - 4, p.height
      else x, y, w, h = 0, (i - 1) * p.height / n + 2, p.width, p.height / n - 4 end
      out[#out + 1] = SVG.rect { x = x, y = y, w = w, h = h, rx = math.min(w, h) / 2, fill = on and ACCENT or DIM }
      out[#out + 1] = SVG.text { x = x + w / 2, y = y + h / 2 + 4, text = o, size = 11, anchor = "middle", fill = on and "#10161c" or INK }
    end
    out[#out + 1] = label(p.width / 2, p.height + 16, p.title)
    return out
  end,
}

-- a select's closed state: the value and a caret; the shell opens the palette
local Select = Component.define {
  name = "Select", kind = "select", size = { 120, 34 },
  render = function(p: Props<{ title: string }>)
    return {
      SVG.rect { x = 0, y = 0, w = p.width, h = p.height, rx = 8, fill = Util.iff(p.hover, "#24313c", "#1a242d"), stroke = DIM, width = 1 },
      SVG.text { x = 14, y = 22, text = p.display or "", size = 14, fill = INK },
      SVG.path { d = fmt("M%d 14 L%d 20 L%d 14", p.width - 22, p.width - 16, p.width - 10), stroke = ACCENT, width = 2 },
      label(p.width / 2, p.height + 16, p.title),
    }
  end,
}

-- a knob; with synced/note it is a timed knob (p.synced says which it turns)
local Knob = Component.define {
  name = "Knob", kind = "knob", size = { 90, 76 },
  render = function(p: Props<{ title: string }>)
    local a = -135 + 270 * (p.value or 0)
    return {
      SVG.arc { cx = 45, cy = 42, r = 30, from = -135, to = 135, stroke = DIM, width = 5, cap = "round" },
      SVG.arc { cx = 45, cy = 42, r = 30, from = -135, to = a, stroke = ACCENT, width = 5, cap = "round" },
      SVG.text { x = 45, y = 47, text = p.display or "", size = 12, anchor = "middle", fill = INK },
      label(45, p.height + 16, p.title .. Util.iff(p.synced, " (synced)", "")),
    }
  end,
}

-- an LED: no kind, reads a switch's value or a meter
local Led = Component.define {
  name = "Led", size = { 60, 28 },
  render = function(p: Props<{ title: string, on_at: number?, invert: boolean? }>)
    local v = p.level or p.heard or 0
    local on = if p.invert then v < (p.on_at or 0.5) else v >= (p.on_at or 0.5)
    return {
      on and SVG.circle { cx = 30, cy = 14, r = 12, fill = ACCENT, opacity = 0.25 } or "",
      SVG.circle { cx = 30, cy = 14, r = 6, fill = on and ACCENT or DIM },
      label(30, p.height + 16, p.title),
    }
  end,
}

-- the cell every control sits in, like the default surface's: a rounded box with a faint fill
local Cell = Component.define {
  name = "Cell",
  render = function(p: Props<{}>)
    return SVG.rect { x = 0, y = 0, w = p.width, h = p.height, rx = 12, fill = "#ffffff", opacity = 0.04 }
  end,
}

export type SurfaceProps = { time: Macro, div: Macro, freeze: Macro, echo_time: Param, echo_synced: Param, echo_note: Param, verb_freeze: Param, gate: MeteredBlock }

local Surface = Component.define {
  name = "Surface",
  render = function(p: Props<SurfaceProps>)
    -- every control in the same cell, four to a row, each centred; the label sits at the same
    -- height in every cell (the controls draw theirs below themselves)
    local items: { Part } = {
      SVG.rect { x = 0, y = 0, w = UI.WIDTH, h = UI.HEIGHT, fill = "#10161c" },
      SVG.text { x = 96, y = 70, text = "Controls", size = 26, fill = INK },
    }
    local CW, CH, GAP = 150, 176, 16
    local X0, Y0 = (UI.WIDTH - (4 * CW + 3 * GAP)) / 2, 96
    local LABEL_Y = 150   -- where every control's label baseline lands in its cell
    local function cell(k: number, key: string, w: number, h: number, make: (x: number, y: number) -> ComponentInstance)
      local cx, cy = X0 + ((k - 1) % 4) * (CW + GAP), Y0 + math.floor((k - 1) / 4) * (CH + GAP)
      items[#items + 1] = Cell.new { key = key .. "_cell", x = cx, y = cy, w = CW, h = CH }
      -- centred across; the control's own label (drawn h + 16 below its top) on the shared line
      items[#items + 1] = make(cx + (CW - w) / 2, cy + LABEL_Y - h - 16)
    end
    cell(1, "time", 90, 76, function(x, y)
      return Knob.new { key = "time", title = "Echo time", bind = p.echo_time, synced = p.echo_synced, note = p.echo_note, x = x, y = y }
    end)
    cell(2, "sync", 80, 34, function(x, y) return Switch.new { key = "sync", title = "Sync", bind = p.echo_synced, x = x, y = y } end)
    cell(3, "note", 120, 34, function(x, y) return Select.new { key = "note", title = "Note (param)", bind = p.echo_note, x = x, y = y } end)
    cell(4, "tmacro", 120, 34, function(x, y) return Select.new { key = "tmacro", title = "Time (macro)", bind = p.time, x = x, y = y } end)
    cell(5, "div", 100, 112, function(x, y) return Pills.new { key = "div", title = "Pulse (macro)", bind = p.div, x = x, y = y, w = 100, h = 112 } end)
    cell(6, "freeze", 80, 34, function(x, y) return Switch.new { key = "freeze", title = "Freeze (macro)", bind = p.freeze, x = x, y = y } end)
    cell(7, "frozen", 60, 28, function(x, y) return Led.new { key = "frozen", title = "Frozen", bind = p.verb_freeze, x = x, y = y } end)
    cell(8, "open", 60, 28, function(x, y)
      return Led.new { key = "open", title = "Gate open", source = p.gate, on_at = 1 / 24, invert = true, x = x, y = y }
    end)
    return items
  end,
}

return { Surface = Surface }
