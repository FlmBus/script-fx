# Local patches to nice-plug (+ nice-plug-core)

Vendored from crates.io: `nice-plug` 0.4.2 (`vendor/nice-plug`) and `nice-plug-core` 0.4.2
(`vendor/nice-plug-core`), ISC. Upstream: https://codeberg.org/RustAudio/nice-plug (the community
continuation of nih-plug). Applied via `[patch.crates-io]` in the root `Cargo.toml`. All changes are
marked `PATCH(scriptfx)`. Ported from our former nih-plug patch (same behaviour).

## 1. Runtime-changeable parameter names

Hosts key automation by parameter ID, so renaming a parameter is safe; nice-plug has no way to do it.

- core `Param::dynamic_name()` / `Param::display_name()` (default: static name), `ParamPtr::display_name()`
- core `FloatParam::with_dynamic_name(Arc<RwLock<String>>)`: empty string falls back to the static name
- core `GuiContext::rescan_param_info()`, `GuiContextInner::rescan_param_info()` and
  `ActivateContext::rescan_param_info()` (default no-op, e.g. standalone)
- VST3 `getParameterInfo` and CLAP `params_get_info` report `display_name()`
- VST3: `restartComponent(kParamTitlesChanged)` via the GUI task queue;
  CLAP: `host_params.rescan(RESCAN_INFO | RESCAN_TEXT)` (new `Task::RescanParamInfo`)

Worth upstreaming. Whether a host re-reads names is host-specific: test per DAW.

## 2. Log VST3 channel-context calls (`src/wrapper/vst3/wrapper.rs`, `setChannelContextInfos`)

- One log line per call, with the track name and colour the host passed. CLAP instances in Reaper
  got the track name; VST3 instances never did (2026-11-29), and the log tells whether the host
  calls `IInfoListener::setChannelContextInfos` at all.

## 3. CLAP: ask a host that stopped processing to run us again (`src/wrapper/clap/wrapper.rs`)

- Reaper stops calling `process()` while the plugin is bypassed (diagnostics log: `audio: no
  callbacks (stopped or bypassed)`). A GUI parameter change in CLAP waits in the output queue until
  the next `process()` or `params.flush()`, and Reaper answered `request_flush` with neither: the
  shell's bypass button could turn bypass on but not off (2026-11-29). VST3 doesn't have this
  problem (its GUI changes go to the host directly).
- `process()` records when it last ran. `queue_parameter_event` additionally calls
  `host->request_process()` when there was no `process()` for 250 ms (`PROCESS_IDLE_MS`) or none
  yet, and logs one line per value change (`… while the host isn't processing: requesting
  process`), so a log shows whether the host ran us afterwards.
- Untested in Reaper so far: if the bypass button still can't turn bypass off, the log line plus
  the audio heartbeat say whether Reaper ignores `request_process` too.

## 4. Tell the plugin when the host restored its state (`nice-plug-core` `Plugin::state_restored_task`, `src/wrapper/clap/wrapper.rs`, `src/wrapper/vst3/inner.rs`)

- nih-plug reactivated the plugin after a state load; nice-plug's CLAP and VST3 wrappers don't (the
  audio thread owns the plugin behind a `TryLock`), they only tell an open editor
  (`Task::StateChanged`). A host that restores state *after* activating, as Reaper does when it
  opens a project, left ScriptFX playing the graph `activate()` built from the empty state:
  passthrough until the editor was opened and loaded the patch itself (2026-12-01).
- New `Plugin::state_restored_task()` (default `None`): when the wrappers handle
  `Task::StateChanged` on the main thread, they first run that task through the plugin's
  `task_executor`, editor or not. ScriptFX rebuilds its graph from the restored fields there
  (`rebuild_from_state` in `crates/plugin/src/lib.rs`).
- The standalone wrapper still reactivates the plugin after a state load, so it doesn't run the task.
