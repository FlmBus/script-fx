# Changelog

What changed in each version of ScriptFX, newest first. `cargo xtask release` writes each
version's section from the commit messages; edit it as you like afterwards, later releases
only add sections on top.

## [0.1.0] - 2026-11-29

### Added

- **chain:** ✨ Add Kitchen Sink patch with full audio chain ([e1a80be](https://github.com/FlmBus/script-fx/commit/e1a80beee162468b51ad36ceea57d52ffaf415b9))
- **chain:** add animated block modals and displays ([46af30a](https://github.com/FlmBus/script-fx/commit/46af30a5a97c13da9cd95e56e3e5a3473d4aecb6))
- **chain:** accurate block displays with fixed axes ([e804587](https://github.com/FlmBus/script-fx/commit/e8045871c5423898ea2e57b3ef50dc8273c9cef8))
- **shell:** mod dock, one-row notch with bypass, backdrop blur ([d67fbf3](https://github.com/FlmBus/script-fx/commit/d67fbf3abdefe25d7a64a9233e04d13a8541d279))
- **llm:** chat → validated patch changes (claude CLI / OpenAI-compatible), undo ([55d5269](https://github.com/FlmBus/script-fx/commit/55d5269e5e8f4b52ad3fd4a592d1fd54407ca21a))
- **snapshots:** save, recall, rename, delete, import/export a patch's sounds ([376c5a3](https://github.com/FlmBus/script-fx/commit/376c5a35b60a3cf0b34195341d17381c50eccc8c))
- **shell:** render diagnostics, drags that survive dropped frames, quality settings ([97a95b0](https://github.com/FlmBus/script-fx/commit/97a95b06f7d29f41118e35d50c72c842114caeb8))
- **blocks:** DelayLine, a short interpolated delay (elementary layer) ([185bcd9](https://github.com/FlmBus/script-fx/commit/185bcd9936190059286aa2d5d8ebde46916fd81c))
- **blocks:** TransientSplit, a container that splits hits from tails ([c52b174](https://github.com/FlmBus/script-fx/commit/c52b174f00e2016a7e2c592eb7d9e1ef9fe1ca29))
- **blocks:** Feedback, a container that loops its chain back into itself ([33f705a](https://github.com/FlmBus/script-fx/commit/33f705a2fca0112acfe8e53e8f5bd4aa9d711a65))
- **dynamics:** detector_chain, an internal sidechain on the dynamics blocks ([038ce61](https://github.com/FlmBus/script-fx/commit/038ce61dbbeaac1ce1ed727d4f37d9d0515d3dd8))
- **displays:** live block displays from taps (Gain, Width, DC block, new blocks) ([3f35bb1](https://github.com/FlmBus/script-fx/commit/3f35bb11b32dfff9c01fb0435cbf3dc20c846f85))
- **modal:** knob groups as pages, and choices as cells in the knob grid ([0e97040](https://github.com/FlmBus/script-fx/commit/0e970401fa0b78ad0ec0d3b2aab33d37d0212d81))
- **diag:** log the editor window's size and scale factors ([dab8216](https://github.com/FlmBus/script-fx/commit/dab821671892332d7062bcf19534fd9998650382))
- **shell:** the window can be made bigger and the layout grows with it ([45eccce](https://github.com/FlmBus/script-fx/commit/45eccce0979da3d2429a3dbd4a8de6b115959200))
- ScriptFX by FlmBus (no longer "ScriptFX PoC" by "sandbox") (**breaking**) ([2ddcbd9](https://github.com/FlmBus/script-fx/commit/2ddcbd91475ebf7375da1a55cafbe8060a0c82b1))
- **xtask:** cargo xtask release cuts a version ([ce0d013](https://github.com/FlmBus/script-fx/commit/ce0d0131c0c9d1d200bbb2d6db166652bb3af95e))

### Fixed

- **chain:** rapid ‹ › clicks and ← → retarget the walk instead of being dropped ([9e2fd3e](https://github.com/FlmBus/script-fx/commit/9e2fd3e576c9d827ac6b89ae69cf1f318ea7f7e2))
- **render:** the zoomed chain drew outside the stage (iced layer merge) ([02453d2](https://github.com/FlmBus/script-fx/commit/02453d2ab0aa25219ec154af564ca9695ce54cac))
- **editor:** the host's window includes the UI scale (vendored nice-plug-iced) ([a803fec](https://github.com/FlmBus/script-fx/commit/a803fecf376cd690b300a04edd4fd5296681b145))
- **editor:** a live UI scale change no longer bounces back in the host ([aaa5c53](https://github.com/FlmBus/script-fx/commit/aaa5c53dc17932b8bba2e4250ef0eae9eb88b1ac))
- **editor:** a fixed-size window no longer follows the host's parent size (X11) ([301125b](https://github.com/FlmBus/script-fx/commit/301125bd4a2ee3a478fae9cad533ae7ac82029e3))
- **shell:** follow a window resize at full frame rate ([8c5e090](https://github.com/FlmBus/script-fx/commit/8c5e0901c0989d2c642dcc5f1cac51f02dd11894))
- **shell:** every editor window knows the track's name, not only the first ([c1d7ae9](https://github.com/FlmBus/script-fx/commit/c1d7ae90c015a47bfc01ebc92c1043e407d76362))

### Changed inside

- **shell:** viewport → surfaces, chain surface owns its state ([98a90bc](https://github.com/FlmBus/script-fx/commit/98a90bc03d65de82ce99df6213815ddec7459c93))
- ui.Panel → ui.Surface, "ControlPanel" retired (**breaking**) ([69154fc](https://github.com/FlmBus/script-fx/commit/69154fc040c60a7780d977602b9d0a6d2bc3de98))

### Documentation

- **research:** chain layout alternatives (metro, rack, styled rack) as contender ([f007fe8](https://github.com/FlmBus/script-fx/commit/f007fe83ad9d55d83b52fc1ee43e76452764c1a8))
- session history for the surfaces work; STATUS points at the glossary ([2d26ca5](https://github.com/FlmBus/script-fx/commit/2d26ca58ed98a04b0ce7179ba0c531ff1139ae00))
- **status:** results of the first Reaper and Carla round ([916e894](https://github.com/FlmBus/script-fx/commit/916e8944712bd299b12a874e03f7021df6b574d3))
- **status:** Bitwig passes track names to the VST3 ([29b9ba8](https://github.com/FlmBus/script-fx/commit/29b9ba82846d77e95bc473f02e00c27c23cf5c90))
- **status:** VST3 track names are lost only by Reaper's separate-process bridge ([7f5817d](https://github.com/FlmBus/script-fx/commit/7f5817ddda775188eab9fe75053e4df6b01557d7))
- **status:** the Reaper/Carla round is complete ([6711a4b](https://github.com/FlmBus/script-fx/commit/6711a4b83376dd3a18e6182bf45b56097c5b78c7))
- a visual code guide for readers who don't know Rust ([227a40f](https://github.com/FlmBus/script-fx/commit/227a40fe20c2dd36317fd9c656c702817e410b4b))
- **readme:** link the code guide ([03a1800](https://github.com/FlmBus/script-fx/commit/03a18002eab9e6d407d7f8663c6188171d223643))
- how to release, in the README and the code guide ([a536183](https://github.com/FlmBus/script-fx/commit/a5361833f99ea55d11f42853ab4f89f604d1b9c1))

### Build and CI

- publish the code guide on GitHub Pages ([46f03d1](https://github.com/FlmBus/script-fx/commit/46f03d1416ae5609fa3cb71b572b2466a820f485))
- one version for the whole workspace ([ddc125f](https://github.com/FlmBus/script-fx/commit/ddc125f06af7f4d2a58562d3e70ac8175f7ee8ae))
- release notes from CHANGELOG.md; a tag must match the version ([9528aa0](https://github.com/FlmBus/script-fx/commit/9528aa0a90672feeb2733feffd0760620c79ff2a))

### Other

- ScriptFX PoC: Lua presets (params + macros), resvg preset UI, nih-plug (vendored, runtime param names), CI for linux/windows/macos-universal ([188e805](https://github.com/FlmBus/script-fx/commit/188e80576be4863f9a89abf94590e0f12bb74d54))
- Fix blank editor after reopen: reset egui textures/visuals per window, vendor baseview without GLX panics ([6586833](https://github.com/FlmBus/script-fx/commit/65868336c31db10b046ead605ba4f577ffb6776f))
- Declarative DSP chains: dsp crate (graph, comp fet/opto, rider, transient, drive, eq, LR4 split), bass-helper preset ([89951c3](https://github.com/FlmBus/script-fx/commit/89951c31783ac3336ba27918502223914de57efe))
- capture chain input+output, analysis crate (EBU R128, 1/3-oct spectrum, resonances, dynamics, stereo, pitch), result screen + prompt attachment ([bc0c78f](https://github.com/FlmBus/script-fx/commit/bc0c78fcaa7e7423aae17952549f387f3dee0630))
- Run the no-alloc test only in debug builds ([2da0d3d](https://github.com/FlmBus/script-fx/commit/2da0d3d12aad9b2a5cb3e42884207afe2b74d9d5))
- Add docs/STATUS.md: decisions, findings and TODOs ([839412f](https://github.com/FlmBus/script-fx/commit/839412fcacc40c29e94e6a02edea6baa1ae40cb6))
- patch (was preset), ControlPanel, shell (was editor/chrome); fixed shell style independent of patch themes ([5afffec](https://github.com/FlmBus/script-fx/commit/5afffec029cfb25db1b2b22221bfd15d86e24962))
- reactive Lua components -> SVG -> cached layer per component ([55804c9](https://github.com/FlmBus/script-fx/commit/55804c93cfbe3252d4e9d5e6a24f0909173ea71f))
- Component UIs in the plugin: ui.lua replaces the SVG panel, layer textures, drag/click/hover; Neon Saturator patch; STATUS update ([014f442](https://github.com/FlmBus/script-fx/commit/014f442891689429ea3476acf669edbfc86cfc3c))
- Fire test: Junkyard Amp patch (procedural skeuomorphic UI); engine crops each layer to its content bounds; render example ([6e0edc6](https://github.com/FlmBus/script-fx/commit/6e0edc654e8162c451c07a60c6f41716612540fa))
- Fix broken component rendering in Qt hosts (Carla): run Lua with a per-thread C numeric locale ([568cb27](https://github.com/FlmBus/script-fx/commit/568cb27b194a3bf90149ea13e1afda350be7b910))
- where we left off (component system, Carla locale fix), updated next steps ([5e3f9bd](https://github.com/FlmBus/script-fx/commit/5e3f9bd828f3bb90cdc5610e10c59b8f51c0d028))
- Luau patch API, 50-block catalogue, per-block oversampling, raster UI plan + GPU spike ([b97ab8f](https://github.com/FlmBus/script-fx/commit/b97ab8f48d7e4b1524f6f4cf4cd656f1657e9a7d))
- New shell in iced on nice-plug, patch theme/fonts/assets, init.luau + ui/ modules ([01cdca3](https://github.com/FlmBus/script-fx/commit/01cdca3899c25dc2c49701b7d3789e6febce5ad7))
- let the app resize a fixed-size X11 window ([c641659](https://github.com/FlmBus/script-fx/commit/c641659556bd9dfa6a5b4275dcad2e60b5f57bb5))
- Patch UI: glowing arcs no longer cut off ([9402cc7](https://github.com/FlmBus/script-fx/commit/9402cc70a5287333d9e1dba286a9cd17898a1967))
- Neon Saturator: meter bars straight on the background ([490e9ea](https://github.com/FlmBus/script-fx/commit/490e9ead4c8d5c0ca672db3b62573d3c714b5e4a))
- top bar, theme modes, UI scale, global chat, one-row notch ([61977ed](https://github.com/FlmBus/script-fx/commit/61977ed14f658870494886ca958bcad9ac7a8589))
- LLM adapter layer (backends, CLI runners, patch-domain tools) ([0919102](https://github.com/FlmBus/script-fx/commit/091910290b080cf557748121610c567de6e33212))
- decisions (global chats, graph patches, LLM adapter), polish pass ([bc78334](https://github.com/FlmBus/script-fx/commit/bc78334168ba8287825cb73c9c890a7dc7f5dff9))
- sidechain in/out to other tracks (TODO) ([abae7eb](https://github.com/FlmBus/script-fx/commit/abae7eb159da849baff683c988bb5a6a527f933c))
- Patch UI: layers may overflow their component, never the panel ([c34941c](https://github.com/FlmBus/script-fx/commit/c34941ca6e69b2c56a38babbc38438b82bf2feef))
- parse typed values back (param units, macros) ([77d9d3f](https://github.com/FlmBus/script-fx/commit/77d9d3f8592bb7711e016c93e37837f85e758691))
- settings sheet, library sheet, panel input (wheel, Shift, typed values) ([ffdadf3](https://github.com/FlmBus/script-fx/commit/ffdadf3aac5baadfb46db2100ff3606507911d2e))
- settings/library sheets, panel input, overflow clamp ([81bbb8c](https://github.com/FlmBus/script-fx/commit/81bbb8c2c138928edf341b8a03e9cf73b09c53ca))
- Chain editor: chain view, block pages, Serum-style modulation, knob cell, macro rail ([23455ef](https://github.com/FlmBus/script-fx/commit/23455ef3ee7f84d178cd746146ffe679ba5b397e))
- restructure STATUS, add HISTORY and research index/findings ([6a9f066](https://github.com/FlmBus/script-fx/commit/6a9f0666520ca3f74447f9a5e865b6cf89b5bc74))
- build all platforms on every push, nightly pre-release from main, releases from tags ([9d106aa](https://github.com/FlmBus/script-fx/commit/9d106aa87d006af6584827121a4eefd5fed971a9))
- Modulators, routes, drag & drop, Matrix; filter slope; blocks roadmap ([73fa50c](https://github.com/FlmBus/script-fx/commit/73fa50cc416454009f0a67e965ed3fd789d9586c))
- Versatile compressor, lookahead, linear phase; dev build size ([25251d3](https://github.com/FlmBus/script-fx/commit/25251d3429daf2fc7915110dab3731a613ef5c1a))
- Captures on disk + passive mode; analysis fetched, not pasted ([2e48da0](https://github.com/FlmBus/script-fx/commit/2e48da01cfbe7d4a2b15cb4af55363c4ede731b3))
- **diag:** log VST3 channel-context calls (track name and colour) ([80dc0a9](https://github.com/FlmBus/script-fx/commit/80dc0a963b2b407f4ef674e0a0541e280028d094))


