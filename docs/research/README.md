# Research, concepts, measurements

What each file is and how current it is. Decisions are in
[`../DECISIONS.md`](../DECISIONS.md), open work in the [issues](https://github.com/FlmBus/script-fx/issues); a file here is background, not
the last word, unless it says it is the source of truth.

| File | What | Status |
|---|---|---|
| [`serum-modulation.md`](serum-modulation.md) | How Serum does modulation (slots, normalized deltas, knob layers, matrix) | **Source of truth** for our modulation; partly built |
| [`stdlib.md`](stdlib.md) | The standard library: the ten factory patches + the Visualizer, house rules, per-patch chains/macros/snapshots/tests, what each needs, build order | **Source of truth** for the factory patches (decided 2026-11-29); not built |
| [`blocks.md`](blocks.md) | What blocks are for (building blocks: expose every parameter), the catalogue, what's missing for professional chains (sidechain, convolution, …) and the elementary layer (DelayLine, TransientSplit, Feedback, …) | **Source of truth** for the block roadmap; compressor, lookahead, linear phase built |
| [`block-displays.md`](block-displays.md) | Block modal: a display per block type (build order), live data from the audio thread (taps, subscription, timing), knob groups and choices | **Source of truth** for the displays; modal built, displays next |
| [`shell-layout.md`](shell-layout.md) | The "dock, don't float" shell layout (mockup in `mockups/shell-layout/`): the stage never covered, the mod dock, docked columns, slim notch | **Source of truth** for the shell layout; the mod dock built (branch `mod-dock`), the rest open |
| [`chain-editor.md`](chain-editor.md) | Concept: chain view, block pages, drawer, modulators, Matrix, knob cell (mockup session) | Reference; partly built, deviations listed at its top |
| [`chain-layout.md`](chain-layout.md) | Chain view alternatives sketched 2026-11-25: metro map, vertical rack, styled rack with bus-bar splits (mockups `chain-*.html`); tree kept, wire-free editing gestures | Contender only; the current chain view stays |
| [`llm-adapter.md`](llm-adapter.md) | Which layer the LLM integration builds on (backends, CLI runners, patch tools) | Decided (own `Backend` layer); not built |
| [`patch-code-and-sharing.md`](patch-code-and-sharing.md) | How much code patches get; sharing them safely (precedents, threat model) | Background for [#36](https://github.com/FlmBus/script-fx/issues/36) and [#37](https://github.com/FlmBus/script-fx/issues/37) |
| [`kontakt-ui.md`](kontakt-ui.md) | How Kontakt does instrument UIs | Background |
| [`raster-ui-plan.md`](raster-ui-plan.md) | Raster layers, sprite sheets, shader layers, effects toggle | Its "scrap the components" decision was reversed; the rest are open ideas |
| [`patch-fonts.md`](patch-fonts.md) | Image-based and SVG fonts for patches | Built for titles; ControlPanel text next |
| [`render-performance.md`](render-performance.md) | Windows stutter + mangled input, macOS at 10–15 s per frame and pink squares: the reports, what the code says, and the render diagnostics built for it (frame lines, stall watchdog, GPU report, bisect switches) | **Current work** (2026-11-26); problem 3's cause found, 1 and 2 await the logs |
| [`findings.md`](findings.md) | Measurements and lessons from the proofs of concept (resvg, chains, components, Linux) | Archive; numbers from the time |

Images: `img/` (mockup screenshots in `img/chain-editor/`, spike screenshots).
