-- Master: colours and how the meters' levels read back (the engine sends 0..1).
local M = {
  BG = "#0c1018", PANEL = "#131a26", EDGE = "#243049",
  ACCENT = "#8ab4ff", TEXT = "#e6ecf8", DIM = "#7f8aa3", WARN = "#ff6b6b", OK = "#7ee2a8",
  -- the graph's loudness axis, LUFS
  TOP = 0, BOTTOM = -36,
}

-- A LoudnessMeter's level: −60..0 as 0..1.
function M.db(level: number?): number
  return (level or 0) * 60 - 60
end

-- The Loudness macro's target: −20..−6 LUFS.
function M.target(v: number?): number
  return -20 + 14 * (v or 0)
end

-- The Ceiling macro: −3..−0.1 dBTP.
function M.ceiling(v: number?): number
  return -3 + 2.9 * (v or 0)
end

return M
