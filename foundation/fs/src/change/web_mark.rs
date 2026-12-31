//! [`WebMark`]: the note of Windows that a file came from the web.
//!
//! Windows warns before it starts such a program. Whatever is unpacked from a downloaded
//! archive came from the web as well, so it needs the same note, or unpacking would switch
//! the warning off. It is kept beside the content of the file, under a second name.

#[cfg(windows)]
use std::path::PathBuf;

use onyx_core::AbsPath;

/// The note of one file.
#[derive(Clone, Debug)]
pub struct WebMark(#[cfg(windows)] Vec<u8>);

impl WebMark {
    /// That of a file, if it has one. Only Windows knows such a thing.
    #[must_use]
    pub fn of(file: &AbsPath) -> Option<Self> {
        #[cfg(windows)]
        {
            use std::io::Read as _;
            // It holds a few lines, and anybody can write it.
            const LONGEST: u64 = 64 << 10;
            let mut note = Vec::new();
            let opened = std::fs::File::open(beside(file)).ok()?;
            opened.take(LONGEST).read_to_end(&mut note).ok()?;
            Some(Self(note))
        }
        #[cfg(not(windows))]
        {
            let _ = file;
            None
        }
    }

    /// Gives it to a new file. Not every drive can keep it, and that is no reason to stop.
    pub fn give_to(&self, file: &AbsPath) {
        #[cfg(windows)]
        {
            use std::io::Write as _;
            let mut options = std::fs::OpenOptions::new();
            let opened = options.write(true).create(true).open(beside(file));
            if let Err(error) = opened.and_then(|mut opened| opened.write_all(&self.0)) {
                log::warn!("a file from the web has no mark: {error}");
            }
        }
        #[cfg(not(windows))]
        let _ = file;
    }
}

#[cfg(windows)]
fn beside(file: &AbsPath) -> PathBuf {
    let mut path = file.as_path().as_os_str().to_owned();
    path.push(":Zone.Identifier");
    path.into()
}

#[cfg(windows)]
#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn the_note_goes_along() {
        let tree = Tree::new(&["a = 1", "b = 2"]);
        let path = |name| AbsPath::parse(tree.at(name)).unwrap();
        assert!(WebMark::of(&path("a")).is_none());
        WebMark(b"[ZoneTransfer]\r\nZoneId=3".to_vec()).give_to(&path("a"));
        WebMark::of(&path("a")).unwrap().give_to(&path("b"));
        assert_eq!(WebMark::of(&path("b")).unwrap().0.len(), 24);
        assert_eq!(tree.list(), ["a = 1", "b = 2"]);
    }
}
