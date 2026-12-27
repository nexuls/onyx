//! [`BytesPart`]: some bytes of any file, for those who want to see what is really in it
//! (PRV-10).
//!
//! The file is opened for each part and closed again, so that looking at it never keeps a
//! drive from being ejected.

use std::io::{self, Read as _, Seek as _, SeekFrom};

use onyx_core::AbsPath;
use onyx_fs::{ChangeError, open_file};

/// Some bytes in a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BytesPart {
    /// Fewer than were asked for at the end of the file.
    pub bytes: Vec<u8>,
    /// How many the whole file has now.
    pub length: u64,
}

impl BytesPart {
    /// Reads at most `count` bytes from a place in the file. Blocks.
    ///
    /// # Errors
    ///
    /// Fails when the file is gone, may not be read, or is a pipe or a device.
    pub fn read(path: &AbsPath, start: u64, count: u16) -> Result<Self, ChangeError> {
        let read = |mut file: std::fs::File| -> io::Result<Self> {
            let length = file.metadata()?.len();
            let mut bytes = Vec::with_capacity(count.into());
            file.seek(SeekFrom::Start(start))?;
            file.take(count.into()).read_to_end(&mut bytes)?;
            Ok(Self { bytes, length })
        };
        Ok(read(open_file(path)?)?)
    }
}

/// How a byte is shown among letters. Whatever has no form of its own is a dot.
#[must_use]
pub const fn letter(byte: u8) -> char {
    if byte.is_ascii_graphic() || byte == b' ' {
        byte as char
    } else {
        '.'
    }
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn a_part_ends_with_the_file() {
        let tree = Tree::new(&["a = 0123456789", "folder/"]);
        let path = |name| AbsPath::parse(tree.at(name)).unwrap();
        let part = |start, count| BytesPart::read(&path("a"), start, count).unwrap();
        assert_eq!(part(2, 3).bytes, b"234");
        assert_eq!((&*part(8, 9).bytes, part(8, 9).length), (&b"89"[..], 10));
        assert_eq!(part(50, 9).bytes, b"");
        assert!(BytesPart::read(&path("folder"), 0, 1).is_err());
        assert!(BytesPart::read(&path("missing"), 0, 1).is_err());
    }

    #[test]
    fn only_plain_letters_are_shown() {
        assert_eq!(
            [b'a', b' ', b'\n', 0, 0xe9].map(letter),
            ['a', ' ', '.', '.', '.']
        );
    }
}
