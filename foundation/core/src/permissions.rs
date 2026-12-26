//! [`Permissions`]: who may do what with a file, as systems like Unix store it.

use std::fmt::{self, Display, Formatter};

/// What the owner, the group and everybody else may do. Shown as `rwxr-xr-x`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Permissions(u32);

/// Whom a permission is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Who {
    /// The user it belongs to.
    Owner,
    /// Everybody in its group.
    Group,
    /// All the rest.
    Others,
}

impl Who {
    /// All of them, in the usual order.
    pub const ALL: [Self; 3] = [Self::Owner, Self::Group, Self::Others];
}

/// What a permission allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Right {
    /// To see the content, or for a folder the names in it.
    Read,
    /// To change the content, or for a folder what is in it.
    Write,
    /// To run it, or for a folder to reach what is in it.
    Execute,
}

impl Right {
    /// All of them, in the usual order.
    pub const ALL: [Self; 3] = [Self::Read, Self::Write, Self::Execute];
}

/// One switch among the permissions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PermissionBit {
    /// Allows somebody something.
    Allow(Who, Right),
    /// Runs a program as the owner of the file.
    RunAsOwner,
    /// Runs a program as the group of the file. In a folder, new files get its group.
    RunAsGroup,
    /// In a folder, only the owner of a file may delete or rename it.
    KeepNames,
}

impl PermissionBit {
    /// Its place in the mode of a file.
    pub(crate) const fn mask(self) -> u32 {
        match self {
            Self::Allow(who, right) => {
                let right = match right {
                    Right::Read => 0o4,
                    Right::Write => 0o2,
                    Right::Execute => 0o1,
                };
                match who {
                    Who::Owner => right << 6,
                    Who::Group => right << 3,
                    Who::Others => right,
                }
            }
            Self::RunAsOwner => 0o4000,
            Self::RunAsGroup => 0o2000,
            Self::KeepNames => 0o1000,
        }
    }
}

/// Why a text is no number for permissions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("permissions are three or four digits from 0 to 7, such as 644")]
pub struct PermissionsError;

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
    /// Every bit there is.
    pub(crate) const EVERY_BIT: u32 = 0o7777;

    /// Takes them out of the mode of a file, which also says what kind of file it is.
    #[must_use]
    pub const fn from_mode(mode: u32) -> Self {
        Self(mode & Self::EVERY_BIT)
    }

    /// Parses the number that people write, such as `644` or `0755`. Fewer digits are
    /// refused, since somebody may still be typing.
    ///
    /// # Errors
    ///
    /// Fails for anything but three or four digits from 0 to 7.
    pub fn parse_octal(text: &str) -> Result<Self, PermissionsError> {
        let text = text.trim();
        let digits = text.bytes().all(|digit| matches!(digit, b'0'..=b'7'));
        if !digits || !matches!(text.len(), 3 | 4) {
            return Err(PermissionsError);
        }
        u32::from_str_radix(text, 8)
            .map(Self::from_mode)
            .map_err(|_| PermissionsError)
    }

    /// The number for the system, without the kind of file.
    #[must_use]
    pub const fn mode(self) -> u32 {
        self.0
    }

    /// The number as people write it. The first digit is left out if it is 0.
    #[must_use]
    pub fn octal(self) -> String {
        format!("{:03o}", self.0)
    }

    /// Whether this bit is set.
    #[must_use]
    pub const fn has(self, bit: PermissionBit) -> bool {
        self.0 & bit.mask() != 0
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
    use proptest::prelude::*;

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
    #[test]
    fn a_number_needs_all_its_digits() {
        for (text, mode) in [
            ("644", 0o644),
            (" 0755 ", 0o755),
            ("4711", 0o4711),
            ("000", 0),
        ] {
            assert_eq!(Permissions::parse_octal(text), Ok(Permissions(mode)));
        }
        for text in ["", "64", "648", "00644", "+44", "rwx", "٦٤٤"] {
            assert_eq!(
                Permissions::parse_octal(text),
                Err(PermissionsError),
                "{text}"
            );
        }
    }

    proptest! {
        #[test]
        fn a_number_survives_a_round_trip(mode in 0..=0o7777_u32) {
            let permissions = Permissions::from_mode(mode);
            prop_assert_eq!(Permissions::parse_octal(&permissions.octal()), Ok(permissions));
        }
    }
}
