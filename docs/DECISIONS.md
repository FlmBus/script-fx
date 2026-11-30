# ScriptFX: vision & decisions

_What ScriptFX is for, and the decisions it is built on, with why. Open work, bugs and the next
steps are [GitHub issues](https://github.com/FlmBus/script-fx/issues) (label `next`: what comes
first). How to build, run and write patches: [`README.md`](../README.md). What everything is
called: [`GLOSSARY.md`](GLOSSARY.md). What each session built: [`HISTORY.md`](HISTORY.md).
Concepts, research and measurements: [`research/`](research/)._

## Vision

"Max for Live with an LLM": an effect plugin where **patches are Lua scripts** that
*declaratively* describe an effect chain built from native blocks, the host-facing macros,
and the patch's own UI. An LLM (prompt / chat inside the plugin) writes and adjusts these
patches, informed by an analysis of the actual audio on the track (and the mix).

## Decisions

| Topic | Decision | Why |
|---|---|---|
| Language | **Rust** | readable for a Go dev, compiler catches real-time mistakes (`assert_no_alloc`) |
| Plugin framework | **nice-plug** (community continuation of nih-plug), vendored + patched (`vendor/nice-plug`, `vendor/nice-plug-core`) | nih-plug is in maintenance mode; nice-plug maintains the iced adapter. Before: nih-plug (vendored); clack + clap-wrapper lost its advantage once we went VST3-first |
| Formats | **VST3 first** (CLAP built for free) | all 3 machines (Fender Studio/Win, Studio One 6/Mac, Reaper+Carla/Linux) speak VST3. No AU, no AAX |
| Identity | **ScriptFX** by **FlmBus**; CLAP id `de.flmbus.scriptfx`, VST3 class id `FlmBusScriptFX01`, factory patches `author = "FlmBus"` (Flemming, 2026-11-29) | the PoC name and the `sandbox` vendor are gone; the ids are permanent (projects find the plugin by them), so projects saved with "ScriptFX PoC" don't load this one |
| Platforms | Linux x86_64, Windows x86_64, macOS universal (arm64 + x86_64) | via GitHub Actions |
| Blocks | **Building blocks for professional chains**: expose every parameter a device or engineer would set; continuous ones are Params; styles are presets of one versatile block where possible (Flemming, 2026-11-21) | patches (and the LLM) can only build what the blocks allow; see [`research/blocks.md`](research/blocks.md) |
| Modulation amount | **One control**: the amount's sign is the direction (no separate invert); it is the size of the range for both polarities (bipolar swings ±amount/2) (Flemming, 2026-11-21) | one knob says everything; switching uni/bi doesn't change how far the knob moves |
| Viewport terminology | **viewport → surface**, two tiers: the chain and the Matrix are surfaces like a patch's own UI, each owning its state; a patch may declare 0..n surfaces and the notch switcher lists them. "page" and "view" (as nouns) retired (Flemming, 2026-11-25) | one tier instead of three; per-view special cases become per-surface metadata, and the chain's modal state leaves the shell struct. See [`GLOSSARY.md`](GLOSSARY.md) |
| Lua's role | **describes only** (params, macros, chain, theme) and renders the UI components (UI thread, sandboxed + instruction budget); never on the audio thread | real-time safety, LLM-friendly validation |
| Patch model | **params** = the blocks' knobs (unlimited, base value saved with the project) + **macros** (max 16, host-automatable, each drives 1..n params) | 8–16 macros are enough when macros can drive many params; hosts can't handle changing parameter lists |
| Modulation | **Serum's model** (2026-11-20, source of truth: [`research/serum-modulation.md`](research/serum-modulation.md)): every source → param link is a slot (amount −1…+1 of the knob's travel, uni/bi, curve, bypass; no invert, see "Modulation amount"); deltas sum on the knob's base in normalized space, clamped, then the param's scale; any number of slots per knob. Sources: macros and the modulators (Follow, LFO 1–3, Step). Slot edits saved per DAW project | the earlier unit-based from/to mappings didn't add up across lin/log knobs; Serum's model is proven and intuitive |
| Chain editor | a **tree** with container slots (not a free graph); surfaces: Surface, Chain (+ block modals), Matrix; concept: [`research/chain-editor.md`](research/chain-editor.md) | cable salad at mid-size patches in the free-graph mockup |
| Host parameters | 16 fixed host slots, **names follow the patch** (patched nice-plug: VST3 `kParamTitlesChanged`, CLAP `RESCAN_INFO`). **Verified in Reaper.** Automation stays on the slot across patch changes (same contract as Serum's macros) | plugins can't delete host automation; renaming is safe because hosts key automation by ID |
| DSP | declarative `chain` → `dsp::Graph` compiled off the audio thread, swapped lock-free (rtrb), old graphs freed off-thread | |
| Patch UI | **reactive Luau components** → SVG → one cached layer each (resvg), fixed 840×560. Parked on 2026-11-18 for the raster plan, then revised and back: **still the plan**; raster layers / sprite sheets / shaders stay open ideas ([`research/raster-ui-plan.md`](research/raster-ui-plan.md)) | declarative, cached, sandboxed; the earlier SVG + bindings panel was removed |
| Block tags / categories | Doc comments in the definitions file (`--- <Category> · …`), checked by a test | LSP hover/completion and LLM search from one place; no runtime field until something needs it |
| Oversampling | Per block via one generic wrapper (`oversampling` on every block, auto for nonlinear ones); linear-phase FIR + latency compensation (PDC) | only blocks that need it pay; linear phase + branch delays keep parallel blends from comb filtering; PDC is needed anyway for lookahead/pitch blocks |
| Script language | **Luau** (mlua `luau` feature) with luau-lsp type checking (strict) | relative `require` (per-patch UI files, no name collisions), typed props across files, built-in sandbox; LuaLS couldn't resolve per-folder requires or infer prop types |
| Lua API style | builder objects; identity positional, settings in an options table; namespaced; enums as strings; separate block types instead of a `type`/`style` option | readable, one way to do things, typo-proof for LLMs |
| Plugin's own UI (shell) | **iced** (`nice-plug-iced`, wgpu), one module per section | clean, sectioned code; wgpu (no GL) |
| Fonts | bundled Noto Sans (+ optional `<patch>/fonts/`) | system font scan took 7.5 s cold |
| Factory patches | compiled into the binary, installed to `<data dir>/ScriptFX/patches`, **updated unless user-modified** (`.factory-manifest`) | |
| Strict patches | unknown fields are errors | catches typos (`treshold`), important for LLM output |
| Listen / analysis | user-triggered capture of the chain's **input and output** (10/20/30 s, silence skipped), per selected instance (see "Mix context"); planned LLM integration sends **all** analyses (~2.5–3k tokens per stream). A summarising LLM pass is a later optimisation — and the first place to look once multi-track captures get big | |
| Listening | **Explicit only**: every capture is one the user started, for a window they chose. **Rejected: a rolling ~30 s buffer** anywhere, including in passive mode (Flemming, 2026-11-25) | the user can't know what's in a hidden buffer most of the time; an explicit capture is something they can reason about and point the LLM at |
| ARA | **No** (evaluated 2026-11-25). Revisit only as an *extra* source once the LLM loop works | ARA would make track analysis passive, but it reads a clip's **source audio**: not our chain's output (layer 2 needs that), not the plugins before us, nothing for the master (no clips), nothing for live input. So it wouldn't replace Listen, and the C++ SDK + document controller + a fifth nice-plug patch is a large, orthogonal build. Licensing is fine (Apache 2.0) and Reaper/Studio One do host ARA 2 |
| Mix context | **the user picks the instances** a Listen records, default: only the current one (Flemming, 2026-11-25). Each contributes input + output, full analysis. Supersedes the earlier "current track + master only" rule, which stays as *guidance*: the master is the useful second target, and a bus or send skews a track-vs-bus comparison | the earlier fixed pair was a guess at what's useful; the selector costs one UI and makes "compare these two guitars" possible too. Only in-process instances are reachable, so the choice is limited to tracks that carry a ScriptFX |
| Chat model (planned) | **Global chats**, stored in the user data dir (with model auth/config); one default chat, more allowed (decided 2026-11-19). Today there is one in-memory chat per shell | per-patch chats would have to be saved per patch; a chat can span several patches |
| Patch kinds | **Graph patches** get a visual graph editor: a new, data-only chain definition next to the coded Luau patches (decided 2026-11-19; design open, [#36](https://github.com/FlmBus/script-fx/issues/36)) | Luau code can't be edited visually (loops/helpers don't round-trip) |
| LLM integration (planned) | **Layer 1**: the user attaches a capture to the prompt. **Layer 2**: the LLM gets tools: `get_analysis(section, detail)` and `request_listen(where)` → closed loop: write a patch, listen to the output, compare, adjust | the LLM can't press play; the human always plays the track |
| Questions to the user | **An answer type, not a tool call**: besides `none` / `edit` / `create` the model may answer `ask` with 1–4 questions (2–4 options each). The worker waits; the user picks in a card in the chat (or types their own words, or skips), and the answers go back to the model **in the same turn**. At most 2 rounds per message (decided 2026-11-30, [#51](https://github.com/FlmBus/script-fx/issues/51)) | neither backend uses native tools: both return one JSON answer, and `claude -p` runs with `--tools ""`. One shape works on both and needs no tool loop; when #13 adds tools, `ask` can become one without changing the card |

