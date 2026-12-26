//! Checksums: short numbers that stand for the content of a file (PRP-06).
//!
//! All of them are computed in one go, because reading the file is what takes long.

use std::convert::Infallible;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Read as _};

use blake3::Hasher;
use md5::Md5;
use onyx_core::AbsPath;
use onyx_jobs::{Job, Worker};
use sha2::{Digest as _, Sha256};

/// A way to compute one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sum {
    /// The one that most pages with downloads show.
    Sha256,
    /// Newer, and as safe.
    Blake3,
    /// Old. It finds damage, but somebody can make another file with the same one.
    Md5,
}

impl Sum {
    /// All of them, the most useful first.
    pub const ALL: [Self; 3] = [Self::Sha256, Self::Blake3, Self::Md5];

    /// Its name.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Sha256 => "SHA-256",
            Self::Blake3 => "BLAKE3",
            Self::Md5 => "MD5",
        }
    }
}

/// The checksums of one file, in small letters and digits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sums {
    sha256: String,
    blake3: String,
    md5: String,
}

impl Sums {
    /// One of them.
    #[must_use]
    pub fn of(&self, sum: Sum) -> &str {
        match sum {
            Sum::Sha256 => &self.sha256,
            Sum::Blake3 => &self.blake3,
            Sum::Md5 => &self.md5,
        }
    }
}

/// How far it is, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SumProgress {
    /// What was read.
    pub done: u64,
    /// How long the file was at the start.
    pub total: u64,
}

/// `Ok(None)` if it was cancelled.
pub type SumJob = Job<SumProgress, Infallible, Infallible, io::Result<Option<Sums>>>;

/// How much is read at once.
const PIECE: usize = 1024 * 1024;

/// Begins to compute the checksums of a file. A link is followed.
#[must_use]
pub fn sums(file: AbsPath) -> SumJob {
    Job::start("onyx-checksum", move |worker| run(&file, worker))
}

fn run<Q, A, R>(file: &AbsPath, worker: &Worker<SumProgress, Q, A, R>) -> io::Result<Option<Sums>> {
    // Opening a pipe would wait until somebody writes into it.
    if !std::fs::metadata(file.as_path())?.is_file() {
        return Err(io::Error::other("it is not an ordinary file"));
    }
    let mut file = File::open(file.as_path())?;
    let total = file.metadata()?.len();
    let (mut sha256, mut blake3, mut md5) = (Sha256::new(), Hasher::new(), Md5::new());
    let mut piece = vec![0; PIECE];
    let mut done = 0;
    loop {
        if worker.go_on().is_break() {
            return Ok(None);
        }
        let count = match file.read(&mut piece) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let content = &piece[..count];
        sha256.update(content);
        blake3.update(content);
        md5.update(content);
        done += count as u64;
        worker.report(SumProgress { done, total });
    }
    Ok(Some(Sums {
        sha256: hex(&sha256.finalize()),
        blake3: blake3.finalize().to_string(),
        md5: hex(&md5.finalize()),
    }))
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        // Writing into a text cannot fail.
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// What came of comparing with a checksum from elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    /// The file is the one that is meant.
    Same(Sum),
    /// It is another file, or damaged.
    Different,
    /// There is no checksum in the text that we could compare with.
    Unknown,
}

/// Looks for a checksum in a text, as it is copied from a page or from a file that is
/// made for this: `sha256:ab12…`, `ab12…  name.iso`, or just the number.
#[must_use]
pub fn compare(text: &str, sums: &Sums) -> Comparison {
    let words = text.split(|letter: char| !letter.is_ascii_alphanumeric());
    let is_sum = |word: &&str| {
        let known = Sum::ALL.map(|sum| sums.of(sum).len());
        known.contains(&word.len()) && word.bytes().all(|byte| byte.is_ascii_hexdigit())
    };
    let mut found = words.filter(is_sum).peekable();
    if found.peek().is_none() {
        return Comparison::Unknown;
    }
    let same = found.find_map(|word| {
        let same = |sum: &Sum| sums.of(*sum).eq_ignore_ascii_case(word);
        Sum::ALL.into_iter().find(same)
    });
    same.map_or(Comparison::Different, Comparison::Same)
}

#[cfg(test)]
mod tests {
    use onyx_jobs::Event;
    use onyx_testkit::Tree;

    use super::*;

    fn of(tree: &Tree, name: &str) -> io::Result<Option<Sums>> {
        let job = sums(AbsPath::parse(tree.at(name)).unwrap());
        match job.events.recv_blocking().unwrap() {
            Event::Finished(sums) => sums,
            Event::Asked(question) => match question.about {},
        }
    }

    #[test]
    fn they_are_those_of_other_programs() {
        let tree = Tree::new(&["a = abc", "folder/"]);
        let sums = of(&tree, "a").unwrap().unwrap();
        assert_eq!(
            Sum::ALL.map(|sum| sums.of(sum)),
            [
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
                "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85",
                "900150983cd24fb0d6963f7d28e17f72",
            ]
        );
        assert!(of(&tree, "folder").is_err() && of(&tree, "gone").is_err());
    }

    #[test]
    fn a_checksum_is_found_in_what_people_copy() {
        let tree = Tree::new(&["a = abc"]);
        let sums = of(&tree, "a").unwrap().unwrap();
        let md5 = sums.of(Sum::Md5).to_uppercase();
        let sha = sums.of(Sum::Sha256);
        assert_eq!(
            compare(&format!(" {md5}\n"), &sums),
            Comparison::Same(Sum::Md5)
        );
        for text in [format!("sha256:{sha}"), format!("{sha} *name.iso")] {
            assert_eq!(compare(&text, &sums), Comparison::Same(Sum::Sha256));
        }
        let other = sha.replace('b', "c");
        assert_eq!(compare(&other, &sums), Comparison::Different);
        for text in ["", "abc", &sha[1..], &sha.replace('b', "x")] {
            assert_eq!(compare(text, &sums), Comparison::Unknown);
        }
    }

    #[test]
    fn it_can_be_stopped() {
        let tree = Tree::new(&["a = abc"]);
        let job = sums(AbsPath::parse(tree.at("a")).unwrap());
        job.control.cancel();
        // It may have been faster than we were.
        assert!(matches!(
            job.events.recv_blocking(),
            Ok(Event::Finished(Ok(_)))
        ));
    }
}
