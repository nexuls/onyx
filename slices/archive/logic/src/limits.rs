//! [`Limits`]: how much may come out of an archive.
//!
//! A few kilobytes can become petabytes. So the user is asked once when an archive becomes
//! much larger than archives do, and the drive is never filled to the end, which would
//! hurt all other programs as well.

use onyx_core::{AbsPath, ByteSize};
use onyx_platform::volumes::capacity_of;

/// Below this nothing is suspicious.
const LARGE: u64 = 10_000_000_000;
/// More than this many times the size of the archive is. Zeros can be packed 1000 to 1,
/// but what people pack rarely gets beyond 20.
const TIMES: u64 = 200;
/// This stays free on a large drive.
const RESERVE: u64 = 1_000_000_000;
/// And this part of a small one.
const PART: u64 = 20;
/// After so many bytes the drive is looked at again. Smaller archives never are.
const STRIDE: u64 = 64 << 20;

/// Counts what is written.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    large: u64,
    stride: u64,
    written: u64,
    /// What was written when the drive was looked at last.
    looked: u64,
}

/// Whether to go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Fine,
    /// The user has to know that it is this large. Said once.
    Suspicious(ByteSize),
    /// Less than this would stay free.
    NoRoom(ByteSize),
}

impl Limits {
    /// For an archive of this size.
    pub(crate) const fn of(archive: ByteSize) -> Self {
        let large = archive.bytes().saturating_mul(TIMES);
        Self {
            large: if large > LARGE { large } else { LARGE },
            stride: STRIDE,
            written: 0,
            looked: 0,
        }
    }

    #[cfg(test)]
    pub(crate) const fn low(large: u64) -> Self {
        Self {
            large,
            stride: 1,
            written: 0,
            looked: 0,
        }
    }

    /// Before so many more bytes are written into a folder.
    pub(crate) fn add(&mut self, more: u64, folder: &AbsPath) -> Verdict {
        self.written += more;
        if self.written - self.looked >= self.stride {
            self.looked = self.written;
            if let Some(capacity) = capacity_of(folder) {
                let reserve = RESERVE.min(capacity.total().bytes() / PART);
                if capacity.free().bytes() < reserve.saturating_add(more) {
                    return Verdict::NoRoom(ByteSize::new(reserve));
                }
            }
        }
        if self.written > self.large {
            self.large = u64::MAX;
            return Verdict::Suspicious(ByteSize::new(self.written));
        }
        Verdict::Fine
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_large_and_out_of_proportion_is_suspicious() {
        let folder = AbsPath::parse(std::env::temp_dir()).unwrap();
        for (archive, large) in [(1, LARGE), (LARGE, LARGE * TIMES), (u64::MAX, u64::MAX)] {
            assert_eq!(Limits::of(ByteSize::new(archive)).large, large);
        }
        let mut limits = Limits {
            stride: u64::MAX,
            ..Limits::low(10)
        };
        assert_eq!(limits.add(10, &folder), Verdict::Fine);
        let size = ByteSize::new(11);
        assert_eq!(limits.add(1, &folder), Verdict::Suspicious(size));
        // The user has answered.
        assert_eq!(limits.add(1, &folder), Verdict::Fine);
    }

    #[test]
    fn no_drive_is_filled_to_the_end() {
        let folder = AbsPath::parse(std::env::temp_dir()).unwrap();
        // More than any drive has.
        let verdict = Limits::low(1).add(1 << 60, &folder);
        assert!(matches!(verdict, Verdict::NoRoom(_)), "{verdict:?}");
    }
}
