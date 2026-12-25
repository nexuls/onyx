//! [`Children`]: how many entries are in a folder.

/// The number of entries, counted apart so that it fits what a list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Children {
    /// Those that are always shown.
    pub plain: usize,
    /// Those that the system hides by default.
    pub hidden: usize,
}

impl Children {
    /// How many are seen by someone who sees hidden entries, or does not.
    #[must_use]
    pub const fn seen(self, with_hidden: bool) -> usize {
        if with_hidden {
            self.plain + self.hidden
        } else {
            self.plain
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_ones_count_only_when_they_are_seen() {
        let (plain, hidden) = (3, 2);
        let children = Children { plain, hidden };
        assert_eq!((children.seen(false), children.seen(true)), (3, 5));
    }
}
