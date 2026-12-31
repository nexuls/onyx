//! [`Format`]: which kind of archive a file is, going by its content.
//!
//! Names are no help: a `.apk` is a zip, and a download may have no ending at all.

use std::io::Read as _;

use onyx_core::AbsPath;
use serde::{Deserialize, Serialize};

/// A kind of archive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    /// Each file packed for itself, with a list at the end.
    Zip,
    /// Files packed together, with a list at the end.
    SevenZip,
    /// Like a 7z, or each file for itself. The headers are between the files.
    Rar,
    /// Files one after the other, and all of that packed.
    Tar(Packing),
    /// One file that was packed, without a name of its own.
    Single(Packing),
}

/// Endings of the archives that people unpack. A `.tar.gz` ends with `.gz`.
const ENDINGS: [&str; 17] = [
    "zip", "7z", "rar", "tar", "gz", "tgz", "xz", "txz", "zst", "tzst", "bz2", "tbz", "tbz2",
    "taz", "cbz", "cbr", "cbt",
];

/// Whether the name of a file sounds like an archive that Onyx reads. Good for choosing what
/// to offer, before anybody has opened the file.
#[must_use]
pub fn sounds_like_archive(file: &AbsPath) -> bool {
    has_ending(file, &ENDINGS)
}

/// Whether the name sounds like a file that belongs to a program, but is an archive inside.
#[must_use]
pub fn sounds_like_package(file: &AbsPath) -> bool {
    const PACKAGES: [&str; 13] = [
        "apk", "xapk", "apks", "apkm", "aab", "jar", "war", "ipa", "xpi", "crx", "whl", "nupkg",
        "vsix",
    ];
    has_ending(file, &PACKAGES)
}

/// Whether Onyx can look into a file, going by its name and by how it begins. A part of a RAR
/// is left to other programs, which may be able to put it together. Blocks.
#[must_use]
pub fn opens_as_archive(file: &AbsPath) -> bool {
    if !sounds_like_archive(file) {
        return false;
    }
    let mut start = Vec::with_capacity(BLOCK);
    let read = onyx_fs::open_file(file)
        .ok()
        .and_then(|file| file.take(BLOCK as u64).read_to_end(&mut start).ok());
    let known = || match outside(&start) {
        Outside::Rar => !is_part_of_rar(&start),
        Outside::Packed(Packing::Plain) => is_tar(&start),
        Outside::Zip | Outside::SevenZip | Outside::Packed(_) => true,
    };
    read.is_some() && known()
}

fn has_ending(file: &AbsPath, endings: &[&str]) -> bool {
    let ending = file.as_path().extension();
    ending.is_some_and(|it| endings.iter().any(|ending| it.eq_ignore_ascii_case(ending)))
}

/// How a stream of bytes was made smaller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum Packing {
    /// Not at all.
    Plain,
    Gzip,
    Xz,
    Zstd,
    Bzip2,
}

/// What the first bytes of a file say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outside {
    Zip,
    SevenZip,
    Rar,
    /// What is in there has to be unpacked to know more. Plain if nothing is known.
    Packed(Packing),
}

/// The length of a block of tar, and how much [`is_tar`] needs.
pub(crate) const BLOCK: usize = 512;

pub(crate) fn outside(start: &[u8]) -> Outside {
    let known: [(&[u8], Outside); 10] = [
        (b"PK\x03\x04", Outside::Zip),
        // An empty one.
        (b"PK\x05\x06", Outside::Zip),
        (b"7z\xbc\xaf\x27\x1c", Outside::SevenZip),
        (b"Rar!\x1a\x07", Outside::Rar),
        // The first version, of 1993.
        (b"RE\x7e\x5e", Outside::Rar),
        (b"\x1f\x8b", Outside::Packed(Packing::Gzip)),
        (b"\xfd7zXZ\0", Outside::Packed(Packing::Xz)),
        (b"\x28\xb5\x2f\xfd", Outside::Packed(Packing::Zstd)),
        (b"BZh", Outside::Packed(Packing::Bzip2)),
        (b"", Outside::Packed(Packing::Plain)),
    ];
    let found = known.iter().find(|(magic, _)| start.starts_with(magic));
    found.map_or(Outside::Packed(Packing::Plain), |(_, outside)| *outside)
}

/// Whether a RAR says at its start that it is one of several files. One that hides even its
/// names cannot say it.
fn is_part_of_rar(start: &[u8]) -> bool {
    /// The kind of the header that is about the whole archive, in old ones.
    const MAIN: u8 = 0x73;
    /// In both, among the flags of that header.
    const IS_PART: u8 = 1;
    if let Some(header) = start.strip_prefix(b"Rar!\x1a\x07\0") {
        // Two bytes are a checksum.
        return matches!(header, [_, _, MAIN, flags, ..] if flags & IS_PART != 0);
    }
    let Some(header) = start.strip_prefix(b"Rar!\x1a\x07\x01\0") else {
        return false;
    };
    // Four bytes are a checksum. Numbers go on as long as their highest bit is set.
    let mut numbers = header.get(4..).unwrap_or_default();
    let mut next = || {
        let length = numbers.iter().position(|byte| byte & 0x80 == 0)? + 1;
        let (number, rest) = numbers.split_at(length);
        numbers = rest;
        // The flags that matter are the lowest.
        number.first().copied()
    };
    let (_size, kind, has) = (next(), next(), next());
    if has.is_some_and(|has| has & 1 != 0) {
        // How long the extras are.
        next();
    }
    kind == Some(1) && next().is_some_and(|flags| flags & IS_PART != 0)
}

/// Whether a tar begins with this block. Old ones have no sign, only a sum of all bytes.
pub(crate) fn is_tar(block: &[u8]) -> bool {
    if block.len() < BLOCK {
        return false;
    }
    // An empty one has nothing but its end.
    if block[..BLOCK].iter().all(|byte| *byte == 0) {
        return true;
    }
    let mut header = tar::Header::new_old();
    header.as_mut_bytes().copy_from_slice(&block[..BLOCK]);
    let bytes = header.as_bytes().iter().enumerate();
    // The sum itself counts as spaces.
    let sum = bytes.map(|(place, byte)| {
        let is_sum = (148..156).contains(&place);
        u32::from(if is_sum { b' ' } else { *byte })
    });
    header
        .cksum()
        .is_ok_and(|wanted| wanted == sum.sum::<u32>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sum_tells_a_tar_from_a_text() {
        let mut header = tar::Header::new_old();
        header.set_path("a").unwrap();
        header.set_size(1);
        header.set_cksum();
        assert!(is_tar(header.as_bytes()));
        assert!(is_tar(&[0; BLOCK]));
        header.as_mut_bytes()[0] = b'b';
        assert!(!is_tar(header.as_bytes()));
        assert!(!is_tar(&[b'a'; BLOCK]));
        assert!(!is_tar(&[0; BLOCK - 1]));
    }

    #[test]
    fn a_short_file_is_nothing_known() {
        for start in [&b""[..], b"P", b"7z"] {
            assert_eq!(outside(start), Outside::Packed(Packing::Plain));
        }
    }
}
