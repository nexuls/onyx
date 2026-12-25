//! Finds names for new things: `photo (2).jpg` where `photo.jpg` is taken.

use std::ffi::OsString;

use onyx_core::EntryName;

/// The longest name most volumes can store, in bytes.
const LONGEST: usize = 255;

/// Endings that belong together, as in `backup.tar.gz`.
const DOUBLE: &str = ".tar";

/// `name` with a number, counted on by `by` from one that it may already
/// have. Its own name counts as the first.
pub(crate) fn numbered(name: &EntryName, by: u32, folder: bool) -> Option<EntryName> {
    let bytes = name.as_os_str().as_encoded_bytes();
    let (stem, ending) = if folder {
        (bytes, &[][..])
    } else {
        split_ending(bytes)
    };
    let (stem, first) = split_number(stem);
    let number = format!(" ({})", first.checked_add(by)?);
    // A long name gives up its end, so that the number fits.
    let room = LONGEST.checked_sub(number.len() + ending.len())?;
    let stem = shortened(stem, room);
    joined([stem, number.as_bytes(), ending])
}

/// The name of a link that lies beside `name`.
pub(crate) fn link_to(name: &EntryName) -> EntryName {
    const START: &[u8] = b"Link to ";
    let bytes = name.as_os_str().as_encoded_bytes();
    let (stem, ending) = split_ending(bytes);
    let room = LONGEST.checked_sub(START.len() + ending.len());
    let short = room.and_then(|room| joined([START, shortened(stem, room), ending]));
    // Taken, so it gets a number.
    short.unwrap_or_else(|| name.clone())
}

fn joined(parts: [&[u8]; 3]) -> Option<EntryName> {
    let mut name = OsString::new();
    for part in parts {
        name.push(os_str(part)?);
    }
    EntryName::parse(name).ok()
}

/// The ending with its dot. A dot at the start hides a file and begins no
/// ending.
fn split_ending(name: &[u8]) -> (&[u8], &[u8]) {
    let dot = |name: &[u8]| {
        let dot = name.iter().rposition(|byte| *byte == b'.');
        dot.filter(|dot| *dot > 0)
    };
    let Some(mut at) = dot(name) else {
        return (name, &[]);
    };
    if let Some(earlier) = dot(&name[..at])
        && name[earlier..at].eq_ignore_ascii_case(DOUBLE.as_bytes())
    {
        at = earlier;
    }
    name.split_at(at)
}

/// Takes ` (2)` off, or counts the name itself as the first.
fn split_number(stem: &[u8]) -> (&[u8], u32) {
    let number = || {
        let inside = stem.strip_suffix(b")")?;
        let open = inside.iter().rposition(|byte| *byte == b'(')?;
        let number: u32 = std::str::from_utf8(&inside[open + 1..])
            .ok()?
            .parse()
            .ok()?;
        let rest = inside[..open].strip_suffix(b" ")?;
        (!rest.is_empty()).then_some((rest, number))
    };
    number().unwrap_or((stem, 1))
}

fn shortened(stem: &[u8], room: usize) -> &[u8] {
    let mut end = stem.len().min(room);
    // Never in the middle of a letter.
    while end > 0 && end < stem.len() && stem[end] & 0b1100_0000 == 0b1000_0000 {
        end -= 1;
    }
    &stem[..end]
}

#[cfg(unix)]
#[allow(clippy::unnecessary_wraps, reason = "other systems do refuse names")]
fn os_str(bytes: &[u8]) -> Option<&std::ffi::OsStr> {
    use std::os::unix::ffi::OsStrExt as _;
    Some(std::ffi::OsStr::from_bytes(bytes))
}

#[cfg(not(unix))]
fn os_str(bytes: &[u8]) -> Option<&std::ffi::OsStr> {
    std::str::from_utf8(bytes).ok().map(std::ffi::OsStr::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn next(name: &str, step: u32, folder: bool) -> String {
        let name = EntryName::parse(name).unwrap();
        let new = numbered(&name, step, folder).unwrap();
        new.as_os_str().to_str().unwrap().to_owned()
    }

    #[test]
    fn the_number_goes_before_the_ending() {
        for (name, wanted) in [
            ("photo.jpg", "photo (2).jpg"),
            ("photo (2).jpg", "photo (3).jpg"),
            ("backup.tar.gz", "backup (2).tar.gz"),
            ("README", "README (2)"),
            (".bashrc", ".bashrc (2)"),
            ("(1).txt", "(1) (2).txt"),
            ("a (x).txt", "a (x) (2).txt"),
        ] {
            assert_eq!(next(name, 1, false), wanted);
        }
        assert_eq!(next("v1.0", 1, true), "v1.0 (2)");
        assert_eq!(next("a", 4, false), "a (5)");
    }

    #[test]
    fn long_names_stay_possible() {
        let name = format!("{}.txt", "ä".repeat(125));
        let new = next(&name, 1, false);
        assert!(new.len() <= LONGEST && new.ends_with("ä (2).txt"), "{new}");
        let link = link_to(&EntryName::parse(&name).unwrap());
        let link = link.as_os_str().to_str().unwrap();
        assert!(link.len() <= LONGEST && link.ends_with("ä.txt"), "{link}");
    }
}
