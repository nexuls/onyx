//! [`Allowance`]: how much a guest may say. A person cannot press that often, so whoever goes
//! over it is a program that wants to do harm.

use std::time::{Duration, Instant};

/// Of the smallest things that are said.
const MOST: u32 = 600;
/// So many come back in a second.
const EACH_SECOND: u32 = 150;

#[derive(Debug)]
pub(super) struct Allowance {
    left: u32,
    at: Instant,
}

impl Allowance {
    pub(super) const fn new(now: Instant) -> Self {
        Self {
            left: MOST,
            at: now,
        }
    }

    /// Takes something from it. `false` if there is not enough left.
    #[must_use]
    pub(super) fn take(&mut self, cost: u32, now: Instant) -> bool {
        let one = Duration::from_secs(1) / EACH_SECOND;
        let new = now.saturating_duration_since(self.at).as_nanos() / one.as_nanos();
        let new = u32::try_from(new).unwrap_or(MOST).min(MOST);
        if new > 0 {
            self.left = (self.left + new).min(MOST);
            self.at = now;
        }
        let rest = self.left.checked_sub(cost);
        self.left = rest.unwrap_or(0);
        rest.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quick_hand_is_fine_and_a_flood_is_not() {
        let start = Instant::now();
        let mut quick = Allowance::new(start);
        let mut flood = Allowance::new(start);
        let after = |ms| start + Duration::from_millis(ms);
        assert!((0..1000).all(|press| quick.take(10, after(press * 100))));
        assert!(!(0..1000).all(|press| flood.take(10, after(press))));
    }
}
