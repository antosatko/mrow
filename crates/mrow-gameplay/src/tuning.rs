//! Numbers of the renderer to try out while the game runs, with the
//! console's `tune` command: `tune("ray-sky", 1.3)` is 1.3 until then.

use std::{
    collections::BTreeMap,
    sync::{
        LazyLock, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU32, Ordering},
    },
};

/// Every number asked for or set so far.
static VALUES: LazyLock<Mutex<BTreeMap<String, f32>>> = LazyLock::new(Mutex::default);
static CHANGES: AtomicU32 = AtomicU32::new(0);

fn values() -> MutexGuard<'static, BTreeMap<String, f32>> {
    VALUES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The number called `name`, which is `usual` until set.
pub(crate) fn tune(name: &str, usual: f32) -> f32 {
    let mut values = values();
    if let Some(value) = values.get(name) {
        return *value;
    }
    values.insert(name.to_owned(), usual);
    usual
}

pub(crate) fn set(name: &str, value: f32) {
    values().insert(name.to_owned(), value);
    CHANGES.fetch_add(1, Ordering::Relaxed);
}

/// How often `set` was called: systems that read a number once look here.
pub(crate) fn changes() -> u32 {
    CHANGES.load(Ordering::Relaxed)
}

/// Every number and its value, by name.
pub(crate) fn list() -> Vec<(String, f32)> {
    let values = values();
    values
        .iter()
        .map(|(name, value)| (name.clone(), *value))
        .collect()
}
