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
- Both now come from one place, `IcedEditorState::wanted_size` (logical size × zoom × system scale).

## 2. A fixed-size editor answers size checks with its own size (`src/editor.rs`, `adjust_size`)

- For an editor that isn't resizable, `ResizeHint::adjust_size` (nice-plug-core) returns the
  window's *current* size. When the editor asks the host for a new size because the user zoom
  changed, the host first checks that size (VST3 `checkSizeConstraint`, CLAP `adjust_size`), is told
  the old one, and sets it back: in Reaper on Linux the window bounced between 1045 × 893 and
  836 × 714 and the shell was left laid out in 669 × 571 points (log lines `window: …`, 2026-11-29).
  Going back to 100 % then asked for 669 × 571 (the squeezed logical size × 1).
- `adjust_size` now returns `wanted_size()` when the editor can't be resized. Resizable editors
  keep upstream's behaviour.

## 3. Resizable editors: constraints at the zoom, and the size the host gave is kept (`src/editor.rs`)

- `adjust_size` for a resizable editor with logical constraints: the min/max are in the editor's
  points, which the user zoom scales too, so they are multiplied by zoom × system scale (upstream
  applied the window's scale factor only, letting the window get smaller than the layout's minimum
  at 125 %).
- `IcedNiceContext::remember_logical_size(w, h)`: the app stores the size (in its own points, zoom
  1) the host resized it to, so `size()`, the size checks and a zoom change start from it.
  Upstream's `sync_window_size` stores the window's scale factor (which includes the zoom) as the
  system's, so `wanted_size` would apply the zoom twice.

## 4. The current track info, not only its changes (`src/editor.rs`, `IcedNiceContext::track_info`)

- `new_track_info()` reports the host's track name/colour once per change (a flag it clears). The
  first editor window took it; a window opened later never learned the track's name (Listen's
  captures and passive mode said "track-1"). `track_info()` returns the last one the host gave,
  changed or not; the shell reads it when a window opens.

## 5. The track info without a window (`src/editor.rs`, `IcedEditorState::track_info`)

- The host reports track names and colours to the editor object, which the wrapper creates when
  the plugin starts, so they arrive with the window closed too. But only `IcedNiceContext` (an
  open window) could read them. A multi-track Listen names every instance's track, most of which
  have no window open.
- `IcedEditorState::track_info()` returns the last one the host gave, without clearing the
  change flag `new_track_info()` uses.
