//! [`Shared`]: a value that many files may have in common.

/// What several files say about one thing. "Mixed" is not the same as "nothing": the
/// first needs care when it is changed, the second has nothing to change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shared<T> {
    /// None of them has it.
    Nothing,
    /// All have the same.
    Same(T),
    /// They differ, or only some have it.
    Mixed,
}

impl<T: PartialEq> Shared<T> {
    /// Puts together what each of them says.
    pub fn of(values: impl IntoIterator<Item = Option<T>>) -> Self {
        let mut values = values.into_iter();
        let Some(first) = values.next() else {
            return Self::Nothing;
        };
        if values.any(|value| value != first) {
            return Self::Mixed;
        }
        first.map_or(Self::Nothing, Self::Same)
    }

    /// The value, if there is a single one.
    pub fn same(self) -> Option<T> {
        match self {
            Self::Same(value) => Some(value),
            Self::Nothing | Self::Mixed => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_difference_is_not_hidden() {
        assert_eq!(Shared::of([Some(1), Some(1)]), Shared::Same(1));
        assert_eq!(Shared::of([Some(1), Some(2)]), Shared::Mixed);
        assert_eq!(Shared::of([Some(1), None]), Shared::Mixed);
        assert_eq!(Shared::<u8>::of([None, None]), Shared::Nothing);
        assert_eq!(Shared::<u8>::of([]), Shared::Nothing);
    }
}
