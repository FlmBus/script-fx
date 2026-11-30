-- Throw Delay: tempo-synced echoes that get darker and dirtier with every repeat, and step back
-- while the singer sings. Automate Throw on the last word of a line ("throw it into the delay").
--
--   input ─ delay (quarter notes, ping-pong) ─ output
--             └ every repeat: high-pass → low-pass (Dark) → tape (Dirt) ┘
--   Follow (the input's level) pulls the echo level down while the input is loud: ducking
--
-- Why the loop processing: real tape and analog echoes lose top and gain grit on each pass, so
-- the repeats fall behind the voice instead of fighting it. Why ducking: the echoes fill the gaps
-- between phrases and stay out of the way of the words.
-- On a send: Throw all the way up = only the echoes (no dry signal).
-- The lesson: processing inside the feedback loop, a modulator (Follow) on a knob, and a macro
-- on a synced knob (Time: its range given as note lengths, it steps through them). How hard it ducks is that route's amount: drag
-- it in the Matrix.

local dark = Blocks.LowPass.new("dark", { freq = 5000, slope = 12 })
local dirt = Blocks.Tape.new("dirt", { drive = 4, wow = 10, flutter = 5 })
local echo = Blocks.Delay.new("echo", {
  sync = "1/4", feedback = 35, mix = 30, pingpong = true,
  feedback_chain = Chain.new { Blocks.HighPass.new("thin", { freq = 300, slope = 12 }), dark, dirt },
})

local macros = {
  Macro.new("throw", "Throw", { default = 0.3 }):drives(echo.params.mix, { from = 0, to = 100 }),
  -- a sixteenth to a half note; the default is the quarter (sync = "1/4" above)
  Macro.new("time", "Time"):drives(echo.params.time, { from = "1/16", to = "1/2" }),
  Macro.new("repeats", "Repeats", { default = 0.4 }):drives(echo.params.feedback, { from = 0, to = 90 }),
  Macro.new("dark", "Dark", { default = 0.4 }):drives(dark.params.freq, { from = 14000, to = 1500, curve = "exp" }),
  Macro.new("dirt", "Dirt", { default = 0.25 })
    :drives(dirt.params.drive, { from = 0, to = 18 })
    :drives(dirt.params.wow, { from = 0, to = 40 }),
}

-- the echo steps back while the input is loud (how much: the route's amount, in the Matrix)
local modulators: { ModulatorConfig } = { { id = "follow", attack_ms = 5, release_ms = 250 } }
local assignments: { ModAssignment } = { { source = "follow", destination = echo.params.mix, amount = -1 } }

-- Styles. Time steps through 1/16, 1/8T, 1/16., 1/8, 1/4T, 1/8., 1/4, 1/2T, 1/4., 1/2 (k / 9).
local snapshots: { Snapshot } = {
  { name = "Quarter throw", macros = { throw = 0.35, time = 6 / 9, repeats = 0.4,  dark = 0.45, dirt = 0.25 } },
  { name = "Dotted eighth", macros = { throw = 0.3,  time = 5 / 9, repeats = 0.45, dark = 0.4,  dirt = 0.2 } },
  -- one quick unsynced repeat (Time at its start, so the knob is just the 110 ms)
  { name = "Slapback",      macros = { throw = 0.3,  time = 0,     repeats = 0,    dark = 0.3,  dirt = 0.4 },
    -- (typed: Luau would read the table's values as booleans from the first one)
    params = { [echo.params.synced] = false, [echo.params.time] = 110 } :: { [Param]: boolean | number } },
  { name = "Dub",           macros = { throw = 0.45, time = 8 / 9, repeats = 0.7,  dark = 0.7,  dirt = 0.6 } },
}
return Patch.new("Throw Delay", {
  author = "FlmBus",
  description = "Echoes that duck under vocals",
  chain = Chain.new { echo },
  macros = macros,
  snapshots = snapshots,
  modulators = modulators,
  assignments = assignments,
  theme = { colors = { accent = "#ffd166", bg = "#16130c", ink = "#fff6df" } },
})
