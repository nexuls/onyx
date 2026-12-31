//! [`NonEmpty`]: a list with at least one item.
//!
//! Many commands make no sense without a target. Taking a `NonEmpty` moves the
//! "nothing selected" case to the caller, which handles it once, instead of
//! leaving an empty loop deep inside a delete or a copy.

/// A list that always has a first item.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NonEmpty<T> {
    first: T,
    rest: Vec<T>,
}

impl<T> NonEmpty<T> {
    /// A list of one.
    #[must_use]
    pub fn one(item: T) -> Self {
        Self {
            first: item,
            rest: Vec::new(),
        }
    }

    /// Parses a list, returning `None` when it is empty.
    pub fn from_items(items: impl IntoIterator<Item = T>) -> Option<Self> {
        let mut items = items.into_iter();
        let first = items.next()?;
        Some(Self {
            first,
            rest: items.collect(),
        })
    }

    /// The first item, which always exists.
    pub fn first(&self) -> &T {
        &self.first
    }

    /// How many items there are; never zero.
    #[must_use]
    pub fn count(&self) -> usize {
        1 + self.rest.len()
    }

    /// The same list with something else in place of each item.
    #[must_use]
    pub fn map<'a, U>(&'a self, mut change: impl FnMut(&'a T) -> U) -> NonEmpty<U> {
        NonEmpty {
            first: change(&self.first),
            rest: self.rest.iter().map(change).collect(),
        }
    }

    /// The items in order.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        std::iter::once(&self.first).chain(&self.rest)
    }
}

impl<T> IntoIterator for NonEmpty<T> {
    type Item = T;
    type IntoIter = std::iter::Chain<std::iter::Once<T>, std::vec::IntoIter<T>>;

    fn into_iter(self) -> Self::IntoIter {
        std::iter::once(self.first).chain(self.rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_list_cannot_be_built() {
        assert_eq!(NonEmpty::<u8>::from_items([]), None);
    }

    #[test]
    fn order_and_count_are_kept() {
        let items = NonEmpty::from_items([3, 1, 2]).unwrap();
        assert_eq!(items.first(), &3);
        assert_eq!(items.count(), 3);
        assert_eq!(items.iter().copied().collect::<Vec<_>>(), [3, 1, 2]);
        assert_eq!(items.into_iter().collect::<Vec<_>>(), [3, 1, 2]);
    }

    #[test]
    fn every_item_is_mapped() {
        let items = NonEmpty::from_items([3, 1, 2]).unwrap();
        let doubled = items.map(|item| item * 2);
        assert_eq!(Some(doubled), NonEmpty::from_items([6, 2, 4]));
    }

    #[test]
    fn one_item_equals_a_list_of_one() {
        assert_eq!(Some(NonEmpty::one("a")), NonEmpty::from_items(["a"]));
    }
}
