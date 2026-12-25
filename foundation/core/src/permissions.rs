//! [`Permissions`]: who may do what with a file, as systems like Unix store it.

use std::fmt::{self, Display, Formatter};

/// What the owner, the group and everybody else may do. Shown as `rwxr-xr-x`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Permissions(u32);

/// Each place in the text: the bit for it, its letter, the bit of what else may be set
/// there, and the letter for both.
const PLACES: [(u32, char, u32, char); 9] = [
    (0o400, 'r', 0, 'r'),
    (0o200, 'w', 0, 'w'),
    (0o100, 'x', 0o4000, 's'),
    (0o040, 'r', 0, 'r'),
    (0o020, 'w', 0, 'w'),
    (0o010, 'x', 0o2000, 's'),
    (0o004, 'r', 0, 'r'),
    (0o002, 'w', 0, 'w'),
    (0o001, 'x', 0o1000, 't'),
];

impl Permissions {
    /// Takes them out of the mode of a file, which also says what kind of file it is.
    #[must_use]
    pub const fn from_mode(mode: u32) -> Self {
        Self(mode & 0o7777)
    }
}

/// As `ls` writes them.
impl Display for Permissions {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let has = |bit| self.0 & bit != 0;
        let text = PLACES.map(|(bit, letter, more, both)| match (has(bit), has(more)) {
            (true, true) => both,
            (true, false) => letter,
            (false, true) => both.to_ascii_uppercase(),
            (false, false) => '-',
        });
        f.pad(&text.iter().collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_written_as_everywhere() {
        for (mode, text) in [
            (0o100_644, "rw-r--r--"),
            (0o040_755, "rwxr-xr-x"),
            (0o000, "---------"),
            (0o4755, "rwsr-xr-x"),
            (0o2640, "rw-r-S---"),
            (0o1777, "rwxrwxrwt"),
            (0o1776, "rwxrwxrwT"),
        ] {
            assert_eq!(Permissions::from_mode(mode).to_string(), text, "{mode:o}");
        }
    }
}
