//! Every ScriptFX instance in this host process, so a Listen can record them all (multi-track
//! Listen). Only instances in the same process are reachable: tracks without a ScriptFX, or
//! instances a host runs in a separate (bridged) process, aren't on this list.
//!
//! The list holds `Weak`s: an instance the host removes drops out by itself.

use std::sync::{Arc, Mutex, Weak};

use crate::Shared;

static ALL: Mutex<Vec<Weak<Shared>>> = Mutex::new(Vec::new());

pub fn register(shared: &Arc<Shared>) {
    let mut all = ALL.lock().unwrap();
    all.retain(|w| w.strong_count() > 0);
    all.push(Arc::downgrade(shared));
}

/// The other live instances, in the order they were created (roughly the host's track order).
pub fn others(me: &Shared) -> Vec<Arc<Shared>> {
    let mut all = ALL.lock().unwrap();
    all.retain(|w| w.strong_count() > 0);
    all.iter().filter_map(Weak::upgrade).filter(|s| !std::ptr::eq(Arc::as_ptr(s), me)).collect()
}
