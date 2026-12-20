//! A cache of values each worked out once per key, by whichever task asks
//! first: others asking for the same key meanwhile wait for that answer
//! instead of working it out again. Chunk tasks run side by side and often
//! ask for the same river, site or road at once.

use std::{
    hash::Hash,
    sync::{Arc, OnceLock, PoisonError, RwLock},
};

use bevy::platform::collections::HashMap;

pub(crate) struct OnceMap<K, V> {
    slots: RwLock<HashMap<K, Arc<OnceLock<V>>>>,
}

impl<K, V> Default for OnceMap<K, V> {
    fn default() -> Self {
        Self {
            slots: RwLock::default(),
        }
    }
}

impl<K: Copy + Eq + Hash, V: Clone> OnceMap<K, V> {
    /// The value for `key`, from `init` if no task has worked it out yet.
    /// The map is not locked while `init` runs, so it may ask for other
    /// keys; it must not ask, however indirectly, for `key` itself.
    pub(crate) fn get_or_init(&self, key: K, init: impl FnOnce() -> V) -> V {
        self.slot(key).get_or_init(init).clone()
    }

    fn slot(&self, key: K) -> Arc<OnceLock<V>> {
        let known = self
            .slots
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned();
        known.unwrap_or_else(|| {
            let mut slots = self.slots.write().unwrap_or_else(PoisonError::into_inner);
            slots.entry(key).or_default().clone()
        })
    }
}
