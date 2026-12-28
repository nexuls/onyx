//! [`Within`]: a whole number between two limits that belong to its type.

/// A number from `LEAST` to `MOST`. Anything outside is moved to the nearer limit, because
/// that is what somebody who asks for more than there is wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Within<const LEAST: u32, const MOST: u32>(u32);

impl<const LEAST: u32, const MOST: u32> Within<LEAST, MOST> {
    /// The smallest one.
    pub const LEAST: u32 = LEAST;
    /// The largest one.
    pub const MOST: u32 = MOST;

    /// The nearest number that is allowed.
    #[must_use]
    pub const fn nearest(number: u32) -> Self {
        Self(if number < LEAST {
            LEAST
        } else if number > MOST {
            MOST
        } else {
            number
        })
    }

    /// The number itself.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_never_leaves_its_limits() {
        let numbers = [0, 2, 3, 8, 9, u32::MAX];
        let nearest = numbers.map(|number| Within::<3, 8>::nearest(number).get());
        assert_eq!(nearest, [3, 3, 3, 8, 8, 8]);
    }
}
