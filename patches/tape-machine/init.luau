-- Tape Machine: tape colour for drums, buses, anything — the head bump, the soft top, wow and
-- flutter, hiss, the way tape squashes a loud signal.
--
--   input ─┬──────────────────────────────────────────────────────────────┬─ output
--          └ (Mix) tape → worn heads → tape compression → trim → hiss ────┘
--
-- Why one Speed control: on a real machine the tape speed moves the head bump and the top together
-- (slower tape: a lower, bigger bump and an earlier roll-off), so Speed is a choice of 7.5, 15 and
-- 30 ips on the Tape block, not two knobs. Drive turns the tape up and the trim down, so more drive
-- means more colour, not just more level. Hiss is pink and follows the music a little, as tape's
-- does; at 0 it is off (the patch is silent on silence). Age makes all of it a bit worse at once:
-- more wobble, more hiss, duller heads, a little more drive.
-- The lesson: one macro moving several knobs that belong together (Age), and a macro that is a
-- choice because the knob it drives is one (Speed).

local ui = require("@self/ui")

local tape = Blocks.Tape.new("tape", { drive = 6, wow = 0, flutter = 0, speed = "15 ips" })
local worn = Blocks.LowPass.new("worn_heads", { freq = 20000 })
local squash = Blocks.Compressor.new("tape_comp", { threshold = -14, ratio = 1.8, attack = 20, release = 150, knee = 8 })
local trim = Blocks.Gain.new("drive_trim", { db = 0 })
local hiss = Blocks.Noise.new("hiss", { level = -90, color = "Pink", follow = 50 })
local machine = Blocks.Parallel.new("machine", { branches = {
  Chain.new(),
  Chain.new { tape, worn, squash, trim, hiss },
}, mix = 100 })
local out = Blocks.Gain.new("out", { db = 0 })

local macros = {
  -- more colour, the same level: the trim takes back about half of what the drive adds
  Macro.new("drive", "Drive", { default = 0.35 })
    :drives(tape.params.drive, { from = 0, to = 18 })
    :drives(trim.params.db, { from = 0, to = -5 }),
  Macro.new("speed", "Speed", { default = 0.5 }):drives(tape.params.speed, { from = "7.5 ips", to = "30 ips" }),
  Macro.new("wow_flutter", "Wow & Flutter", { default = 0.1 })
    :drives(tape.params.wow, { from = 0, to = 60 })
    :drives(tape.params.flutter, { from = 0, to = 50 }),
  Macro.new("hiss", "Hiss", { default = 0 }):drives(hiss.params.level, { from = -90, to = -48 }),
  -- all of it a bit worse
  Macro.new("age", "Age", { default = 0 })
    :drives(tape.params.wow, { from = 0, to = 25 })
    :drives(tape.params.flutter, { from = 0, to = 20 })
    :drives(hiss.params.level, { from = -90, to = -66 })
    :drives(tape.params.drive, { from = 0, to = 5 })
    :drives(worn.params.freq, { from = 20000, to = 6500, curve = "exp" }),
  Macro.new("mix", "Mix", { default = 1 }):drives(machine.params.mix, { from = 0, to = 100 }),
  Macro.new("output", "Output", { default = 0.5 }):drives(out.params.db, { from = -12, to = 12 }),
}

local snapshots: { Snapshot } = {
  { name = "15 ips clean",     macros = { drive = 0.2,  speed = 0.5, wow_flutter = 0.05 } },
  { name = "7.5 ips warm",     macros = { drive = 0.55, speed = 0,   wow_flutter = 0.2,  hiss = 0.25 } },
  { name = "30 ips mastering", macros = { drive = 0.15, speed = 1,   wow_flutter = 0,    mix = 0.7 } },
  { name = "Old cassette",     macros = { drive = 0.6,  speed = 0,   wow_flutter = 0.55, hiss = 0.5, age = 0.75 } },
}

return Patch.new("Tape Machine", {
  author = "FlmBus",
  description = "Tape colour, wobble and hiss",
  chain = Chain.new { machine, out },
  macros = macros,
  snapshots = snapshots,
  theme = { colors = { accent = "#ff8a3d", bg = "#17141c" }, fonts = { title = Font.new("fonts/PlayfairDisplay-SemiBoldItalic.ttf") } },
  surface = ui.Surface.new {
    drive = macros[1], speed = macros[2], wow_flutter = macros[3], hiss = macros[4], age = macros[5],
    mix = macros[6], output = macros[7],
  },
})
