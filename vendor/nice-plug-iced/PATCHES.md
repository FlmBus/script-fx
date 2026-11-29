# Local patches to nice-plug-iced

Vendored from crates.io: `nice-plug-iced` 0.5.0. Applied via `[patch.crates-io]`. Changes are
marked `PATCH(scriptfx)`.

## 1. The editor's size includes the user zoom (`src/editor.rs`, `Editor::size`)

- `size()` (what the host asks for to make the plugin's container window) reported the logical size
  times the system scale only. But `spawn` creates the window with the user zoom as its scale
  factor (`with_scale_factor(zoom_factor)`), so it draws `zoom` times bigger. With the shell's UI
  scale at 125 %, Reaper on Linux (VST3 and CLAP) made an 836 × 714 container for a 1045 × 893
  window: the dock, the top bar's right end and the patch surface's right edge were cut off.
- `size()` now multiplies the logical size by the zoom.
