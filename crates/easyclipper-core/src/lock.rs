//! Single-flight clip lock (reject overlapping clip jobs).

use std::sync::atomic::{AtomicBool, Ordering};

/// Process-wide clip mutex. Only one Fast clip may run at a time.
#[derive(Debug, Default)]
pub struct ClipLock {
    busy: AtomicBool,
}

impl ClipLock {
    pub const fn new() -> Self {
        Self {
            busy: AtomicBool::new(false),
        }
    }

    /// Try to start a clip. Returns `false` if another clip is in flight.
    pub fn try_acquire(&self) -> bool {
        self.busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    pub fn release(&self) {
        self.busy.store(false, Ordering::SeqCst);
    }

    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    /// RAII guard that releases on drop.
    pub fn try_guard(&self) -> Option<ClipLockGuard<'_>> {
        if self.try_acquire() {
            Some(ClipLockGuard { lock: self })
        } else {
            None
        }
    }
}

/// Releases the [`ClipLock`] when dropped.
pub struct ClipLockGuard<'a> {
    lock: &'a ClipLock,
}

impl Drop for ClipLockGuard<'_> {
    fn drop(&mut self) {
        self.lock.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_flight() {
        let lock = ClipLock::new();
        let g1 = lock.try_guard().expect("first acquire");
        assert!(lock.try_guard().is_none());
        drop(g1);
        assert!(lock.try_guard().is_some());
    }
}
