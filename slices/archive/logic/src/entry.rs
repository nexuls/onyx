//! [`Entry`]: one thing in an archive, as the archive describes it.

use std::time::{Duration, SystemTime};

use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use onyx_core::{ByteSize, Permissions};
use serde::{Deserialize, Serialize};

use crate::ArchivePath;

/// Something in an archive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Where it lies.
    pub path: ArchivePath,
    /// What it is.
    pub kind: Kind,
    /// When it was changed last, if the archive says so.
    pub modified: Option<SystemTime>,
    /// Who may do what with it, if it was packed on a system with such permissions. Bits
    /// that run a program as somebody else are left out.
    pub permissions: Option<Permissions>,
    /// Whether its content needs a password.
    pub locked: bool,
}

/// What something in an archive is. Links are as they were written, and may lead anywhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A file with content.
    File {
        /// How long it is unpacked. `None` if only unpacking can tell.
        size: Option<ByteSize>,
    },
    /// A folder. Many archives name only the files in it.
    Folder,
    /// A link that names its target.
    Link {
        /// Where it leads, as bytes from the archive. `None` if finding out would mean
        /// unpacking, or needs a password.
        target: Option<Vec<u8>>,
    },
    /// Another name for a file of the archive.
    SameAs(Vec<u8>),
    /// A device, a pipe or the like.
    Special,
}

/// A time as archives have it. The helper cannot find out where on earth it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Stamp {
    /// Seconds since 1970.
    Exact(i64),
    /// What a clock on the wall showed: year, month, day, hour, minute, second.
    Wall(i16, [i8; 5]),
}

impl Stamp {
    /// `None` if there is no such time.
    pub(crate) fn time(self) -> Option<SystemTime> {
        match self {
            Self::Exact(seconds) => {
                let distance = Duration::from_secs(seconds.unsigned_abs());
                if seconds < 0 {
                    SystemTime::UNIX_EPOCH.checked_sub(distance)
                } else {
                    SystemTime::UNIX_EPOCH.checked_add(distance)
                }
            }
            Self::Wall(year, [month, day, hour, minute, second]) => {
                let time = DateTime::new(year, month, day, hour, minute, second, 0).ok()?;
                let time = time.to_zoned_datetime(TimeZone::system()).ok()?;
                Self::Exact(time.timestamp().as_second()).time()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_times_are_times() {
        let day = Duration::from_hours(24);
        assert_eq!(Stamp::Exact(0).time(), Some(SystemTime::UNIX_EPOCH));
        let before = SystemTime::UNIX_EPOCH.checked_sub(day);
        assert_eq!(Stamp::Exact(-86_400).time(), before);
        assert!(Stamp::Wall(2024, [2, 29, 12, 0, 0]).time().is_some());
        assert_eq!(Stamp::Wall(2023, [2, 29, 12, 0, 0]).time(), None);
        assert_eq!(Stamp::Wall(1980, [0, 0, 0, 0, 0]).time(), None);
        // Must not break down, whatever it says.
        let _ = (Stamp::Exact(i64::MAX).time(), Stamp::Exact(i64::MIN).time());
    }
}
