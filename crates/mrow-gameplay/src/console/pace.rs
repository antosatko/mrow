//! How fast a console search may work: freely, or, in the background, a
//! share of each frame that the game hands out, so it barely competes with
//! the drive. Searches check it between pieces of work, where it waits for
//! the next share, and stop there once asked to.

use std::{
    sync::{
        Arc, Condvar, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// Work a background search may do per frame.
const SHARE: Duration = Duration::from_millis(2);
/// Longest a paused search sleeps before checking whether it was stopped.
const NAP: Duration = Duration::from_millis(50);

/// Handed to a search; `None` lets it run freely.
pub(super) struct Pace {
    shared: Option<Arc<Shared>>,
    /// When the search last checked in.
    last: std::cell::Cell<Instant>,
}

/// What the game and a background search both hold.
#[derive(Default)]
pub(super) struct Shared {
    /// Work left in this frame's share.
    left: Mutex<Duration>,
    refilled: Condvar,
    stopped: AtomicBool,
    /// Until then the search runs freely: the line waits for it at first.
    free_until: Mutex<Option<Instant>>,
}

impl Pace {
    /// No limit: the game waits for the search.
    pub fn free() -> Self {
        Self {
            shared: None,
            last: Instant::now().into(),
        }
    }

    /// Limited by `shared`, but free for `free_for` first.
    pub fn shared(shared: Arc<Shared>, free_for: Duration) -> Self {
        *shared
            .free_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Instant::now() + free_for);
        Self {
            shared: Some(shared),
            last: Instant::now().into(),
        }
    }

    /// Called between pieces of work: counts the work since the last call
    /// against this frame's share, waits for the next share once it is used
    /// up, and says whether to go on (false once stopped).
    pub fn go_on(&self) -> bool {
        let Some(shared) = &self.shared else {
            return true;
        };
        let now = Instant::now();
        let used = now - self.last.replace(now);
        if shared.stopped.load(Ordering::Relaxed) {
            return false;
        }
        let free_until = *shared
            .free_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if free_until.is_some_and(|until| now < until) {
            return true;
        }
        let mut left = shared.left.lock().unwrap_or_else(PoisonError::into_inner);
        *left = left.saturating_sub(used);
        while left.is_zero() {
            if shared.stopped.load(Ordering::Relaxed) {
                return false;
            }
            left = (shared.refilled.wait_timeout(left, NAP))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        drop(left);
        self.last.set(Instant::now());
        true
    }
}

impl Shared {
    /// Hands out the next frame's share.
    pub fn refill(&self) {
        *self.left.lock().unwrap_or_else(PoisonError::into_inner) = SHARE;
        self.refilled.notify_all();
    }

    /// Makes the search stop at its next check.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
        self.refilled.notify_all();
    }
}
