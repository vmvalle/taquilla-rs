//! The same problem in memory: a counter of free places shared by threads.
//!
//! Not used by the service (the database is the only place every replica
//! sees), but it shows with plain types what Rust guarantees and what it
//! does not.

use std::sync::atomic::{AtomicU32, Ordering};

/// Free places of one session, shared by any number of threads with no
/// lock: `&Quota` is enough to take places, because `AtomicU32` is `Sync`.
#[derive(Debug)]
pub struct Quota {
    remaining: AtomicU32,
}

impl Quota {
    /// A quota with `places` free.
    #[must_use]
    pub const fn new(places: u32) -> Self {
        Self {
            remaining: AtomicU32::new(places),
        }
    }

    /// Takes `n` places if there are enough, atomically.
    ///
    /// `try_update` (`fetch_update` in older Rust versions) loads the value, computes the new one with the
    /// closure and stores it with a *compare-and-swap*; if another thread
    /// changed it in between, it repeats with the fresh value. The closure
    /// returning `None` (not enough places) stops the loop.
    ///
    /// `Ordering::Relaxed` is enough, and was chosen on purpose: every
    /// operation on one atomic is indivisible whatever the ordering, and
    /// this counter does not publish any other data. If taking a place had
    /// to make *other* writes visible (say, the buyer's name in another
    /// field), the store would need `Release` and the load `Acquire`.
    ///
    /// ```
    /// use taquilla_booking::quota::Quota;
    ///
    /// let quota = Quota::new(3);
    /// assert!(quota.take(2));
    /// assert!(!quota.take(2));
    /// assert_eq!(quota.remaining(), 1);
    /// ```
    pub fn take(&self, n: u32) -> bool {
        self.remaining
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |left| {
                left.checked_sub(n)
            })
            .is_ok()
    }

    /// Gives `n` places back (an expired booking).
    pub fn give_back(&self, n: u32) {
        self.remaining.fetch_add(n, Ordering::Relaxed);
    }

    /// Free places right now; may be stale as soon as it is read.
    #[must_use]
    pub fn remaining(&self) -> u32 {
        self.remaining.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::sync::atomic::AtomicUsize;
    use std::thread;

    use super::*;

    #[test]
    fn a_thousand_takers_never_oversell() {
        let quota = Quota::new(100);
        let sold = AtomicUsize::new(0);
        // Scoped threads borrow `quota` and `sold` without `Arc` (chapter 08).
        thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..125 {
                        if quota.take(1) {
                            sold.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                });
            }
        });
        assert_eq!(sold.into_inner(), 100);
        assert_eq!(quota.remaining(), 0);
    }

    /// Check-then-act with **no data race** still oversells. Every access is
    /// atomic and the code compiles, yet both buyers see the last place
    /// free, because reading and writing are two separate steps. The
    /// barrier forces the unlucky interleaving every time.
    #[test]
    fn check_then_act_oversells_without_a_data_race() {
        let remaining = AtomicU32::new(1);
        let both_read = Barrier::new(2);
        let sold = AtomicUsize::new(0);
        thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    let left = remaining.load(Ordering::Relaxed); // check
                    both_read.wait();
                    if left >= 1 {
                        remaining.store(left - 1, Ordering::Relaxed); // act
                        sold.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });
        assert_eq!(sold.into_inner(), 2, "two tickets for one place");
    }

    #[test]
    fn places_given_back_can_be_taken_again() {
        let quota = Quota::new(1);
        assert!(quota.take(1));
        assert!(!quota.take(1));
        quota.give_back(1);
        assert!(quota.take(1));
    }
}
