# Local patches to baseview

Vendored from crates.io: `baseview` 0.4.2 (MIT OR Apache-2.0), the version iced_baseview 0.6 uses.
Applied via `[patch.crates-io]`. Changes are marked `PATCH(scriptfx)`.

## 1. X11: always pace frames with the timer (`src/platform/x11/present.rs`)

baseview paces X11 frames with Present-extension MSC notifications. Under XWayland (NVIDIA,
Hyprland) these never arrive for our windows: with the original path the editor drew at ~5 fps
(only iced_baseview's poll timer drew). baseview's own fallback (a 15 ms frame timer, used when
Present isn't available) works, so it's now always used. `BASEVIEW_X11_PRESENT=1` restores the
Present path for testing.

Related finding (not a patch): iced_baseview's poll timer also triggers a redraw; at its default
interval (1/64 s) it fired ~1000×/s here (1000+ fps, 35–40 % CPU). The shell sets a 250 ms poll
interval (`crates/plugin/src/shell/mod.rs`). Result: ~70 fps, 9–13 % CPU with an animated panel.

## 2. X11: let the app resize a fixed-size window (`src/platform/x11/sizing.rs`)

Found with the shell's UI scale option (window didn't resize; iced already used the new scale, so
the mouse was offset). Two bugs in `resize_from_handler`:
- `SizingStrategy::adjust_size` returns the *current* size for a fixed (non-resizable) window, so
  every resize the app requested was dropped before reaching X11. Fixed means "the user can't
  drag-resize it", not "the app can't resize it": the requested size is now used as is (fixed
  windows have no min/max). `adjust_size` itself is unchanged (hosts asking to resize a fixed
  window still get "no").
- The size hints (min = max = size for a fixed window) were updated *after* the configure
  request, so the window manager would clamp it to the old size. Hints now go first (also in
  `resize_from_host`).
The resulting ConfigureNotify resizes iced and tells the host (`HostCallbacks::request_resize`).

## 3. X11: a fixed-size window doesn't follow its parent's size (`src/platform/x11/sizing.rs`)

- Upstream resizes the plugin window whenever the host's parent window changes size (a workaround
  for hosts that never call `set_size`). For a fixed-size window that raced the app's own resizes:
  on a UI scale change the app resized itself and asked the host for room, the parent's *old* size
  arrived first and shrank the window back, then the host grew the parent and the window grew
  again. Reaper settled after a few rounds (the `window:` lines in the diagnostics log alternated
  between 1045 × 893 and 836 × 714); Carla kept alternating and stopped responding.
- Fixed-size windows now ignore the parent's size; the app decides it and the host gets it through
  `request_resize` / the editor's `size()`. Resizable windows follow the parent as before.

## 4. X11: the frame timer starts with the window, not on `MapNotify` (`src/platform/x11/present.rs`, `event_loop.rs`)

- Patch 1's frame timer was set up when the window got its `MapNotify`. In Reaper on Linux
  (XWayland, NVIDIA) the first editor window got one; after closing and reopening the editor, the
  new window didn't, so it had no frame timer and drew only on iced_baseview's 250 ms poll: ~4 fps,
  each frame ~1 ms of work and ~250 ms of waiting (diagnostics log, 2026-11-29: 60 fps until the
  first `editor: closed`, 3–7 fps in every window after it).
- `EventLoop::new` now starts the timer (`PresentState::start_frame_timer`), unless
  `BASEVIEW_X11_PRESENT=1` asks for the Present path. A flag keeps it to one timer per window, so a
  later `MapNotify` (or the Present fallback) doesn't add a second one and double the frame rate.

## 5. macOS: the display link never pauses, the timers run in every run-loop mode (`src/platform/macos/view.rs`, `timer.rs`, `src/frame_signals.rs`)

- Upstream's macOS view starts its `CADisplayLink` paused and resumes it only when someone asks
  for a redraw (`WindowContext::request_redraw`, the waker, a damaged rect), pausing it again
  after every frame. iced_baseview never asks: it expects `draw` to be called steadily (on X11
  that's patch 1's timer). So the editor drew only when iced_baseview's poll timer fired, every
  250 ms (`shell/mod.rs`). Found on a Mac mini M4 (macOS 26, 2026-11-30): exactly 4.0 fps in every
  render-check run, standalone and in Studio One, each frame ~1 ms of work and ~249 ms of waiting;
  input waited for the next of those ticks too. The same shape as patch 4 on Linux.
- The display link now starts unpaused when the view is made and `trigger_frame` keeps it
  running. A display-link frame with nothing to do is cheap (iced_baseview skips the draw when no
  message, event or redraw is pending); the shell's frame clock still decides the frame rate and
  the idle throttle (`shell/quality.rs`).
- `NSTimer::scheduledTimer…` only runs in the run loop's default mode, so iced_baseview's poll
  timer stopped whenever the host's run loop was in another mode (mouse tracking, menus,
  modals). Timers are now added to the common modes as well, like the display link already was.
- `baseview::frame_signals::count()`: display-link callbacks so far (0 on other platforms). The
  diagnostics log prints it per 5 s window (`refresh signals N/s`): far below the display's
  refresh rate means the refresh signal isn't reaching the editor.
