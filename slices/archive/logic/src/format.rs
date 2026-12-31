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
    /// Files one after the other, and all of that packed.
    Tar(Packing),
    /// One file that was packed, without a name of its own.
    Single(Packing),
}

/// Endings of the archives that people unpack. A `.tar.gz` ends with `.gz`.
const ENDINGS: [&str; 15] = [
    "zip", "7z", "tar", "gz", "tgz", "xz", "txz", "zst", "tzst", "bz2", "tbz", "tbz2", "taz",
    "cbz", "cbt",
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

/// Whether Onyx can look into a file, going by its name and by how it begins. Blocks.
#[must_use]
pub fn opens_as_archive(file: &AbsPath) -> bool {
    if !sounds_like_archive(file) {
        return false;
    }
    let mut start = Vec::with_capacity(BLOCK);
    let read = onyx_fs::open_file(file)
        .ok()
        .and_then(|file| file.take(BLOCK as u64).read_to_end(&mut start).ok());
    read.is_some() && (outside(&start) != Outside::Packed(Packing::Plain) || is_tar(&start))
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
    /// What is in there has to be unpacked to know more. Plain if nothing is known.
    Packed(Packing),
}

/// The length of a block of tar, and how much [`is_tar`] needs.
pub(crate) const BLOCK: usize = 512;

pub(crate) fn outside(start: &[u8]) -> Outside {
    let known: [(&[u8], Outside); 8] = [
        (b"PK\x03\x04", Outside::Zip),
        // An empty one.
        (b"PK\x05\x06", Outside::Zip),
        (b"7z\xbc\xaf\x27\x1c", Outside::SevenZip),
        (b"\x1f\x8b", Outside::Packed(Packing::Gzip)),
        (b"\xfd7zXZ\0", Outside::Packed(Packing::Xz)),
        (b"\x28\xb5\x2f\xfd", Outside::Packed(Packing::Zstd)),
        (b"BZh", Outside::Packed(Packing::Bzip2)),
        (b"", Outside::Packed(Packing::Plain)),
    ];
    let found = known.iter().find(|(magic, _)| start.starts_with(magic));
    found.map_or(Outside::Packed(Packing::Plain), |(_, outside)| *outside)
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
