//! [`ClosedTabs`]: what "reopen closed tab" brings back.

use std::collections::VecDeque;

/// Nobody steps back further, and each may hold a history.
const MOST: usize = 20;

/// The tabs closed last, with the position each one had.
#[derive(Debug)]
pub struct ClosedTabs<T>(VecDeque<(usize, T)>);

impl<T> Default for ClosedTabs<T> {
    fn default() -> Self {
        Self(VecDeque::new())
    }
}

impl<T> ClosedTabs<T> {
    /// Remembers a tab, and forgets the oldest when there are too many.
    pub fn push(&mut self, position: usize, tab: T) {
        if self.0.len() == MOST {
            self.0.pop_front();
        }
        self.0.push_back((position, tab));
    }

    /// The tab closed last and where it was.
    pub fn pop(&mut self) -> Option<(usize, T)> {
        self.0.pop_back()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_closed_comes_back_first_and_old_ones_are_forgotten() {
        let mut closed = ClosedTabs::default();
        for tab in 0..=MOST {
            closed.push(0, tab);
        }
        assert_eq!(closed.pop(), Some((0, MOST)));
        let rest = std::iter::from_fn(|| closed.pop());
        assert_eq!(rest.last(), Some((0, 1)));
    }
}
