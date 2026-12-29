//! In which order the pictures of the slides are made for guests.

use std::collections::BTreeSet;

/// The one that is needed next: the slide itself, then those around it.
pub(super) fn nearest(left: &BTreeSet<usize>, now: usize) -> Option<usize> {
    let after = left.range(now..).next().copied();
    let before = left.range(..now).next_back().copied();
    match (before, after) {
        (Some(before), Some(after)) if now - before < after - now => Some(before),
        (_, Some(after)) => Some(after),
        (before, None) => before,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slides_come_from_the_current_one_outwards() {
        let mut left: BTreeSet<usize> = (0..6).collect();
        let mut order = Vec::new();
        while let Some(slide) = nearest(&left, 2) {
            left.remove(&slide);
            order.push(slide);
        }
        assert_eq!(order, [2, 3, 1, 4, 0, 5]);
    }
}
