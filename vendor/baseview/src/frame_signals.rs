//! PATCH(scriptfx): how often the platform asked the window to draw (PATCHES.md, patch 5).
//!
//! Counts the macOS display link's callbacks, process-wide. The app's diagnostics read it to see
//! whether the screen's refresh signal reaches the editor at all, and how often. Other platforms
//! don't count (always 0).

use std::sync::atomic::{AtomicU64, Ordering};

static SIGNALS: AtomicU64 = AtomicU64::new(0);

#[allow(dead_code, reason = "only the macOS display link counts")]
pub(crate) fn note() {
    SIGNALS.fetch_add(1, Ordering::Relaxed);
}

/// Frame callbacks so far (macOS: display link fires; elsewhere 0).
pub fn count() -> u64 {
    SIGNALS.load(Ordering::Relaxed)
}
