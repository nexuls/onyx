//! Files that git does not know yet, which are in none of its diffs.
//!
//! People still want to see them among their changes. They are read here, and look
//! as if they had been added.

use std::fs::{self, File};
use std::io::{ErrorKind, Read as _};
use std::path::Path;

use onyx_core::AbsPath;
use onyx_jobs::{Control, State};

use super::parse::Lines;
use super::{Content, FileDiff, Mode, Patch};
use crate::os_bytes::{os_bytes, records};
use crate::{Edit, GitError, RepoPath};

/// What a larger file has in it was hardly written by hand.
const MOST: u64 = 2 * 1024 * 1024;
/// Together they get so much. Somebody may have forgotten to ignore a folder with
/// whole programs in it.
const MOST_TOGETHER: u64 = 32 * 1024 * 1024;
/// Git looks so far for a byte that no text has.
const BEGINNING: usize = 8_000;

/// Reads the files that git has listed, each path ended by NUL. Blocks.
pub(crate) fn read(
    list: &[u8],
    root: &AbsPath,
    control: &Control,
) -> Result<Vec<FileDiff>, GitError> {
    let mut left = MOST_TOGETHER;
    let mut files = Vec::new();
    for path in records(list) {
        if control.state() == State::Cancelled {
            return Err(GitError::Cancelled);
        }
        // Another repository, which git does not look into.
        let folder = path.strip_suffix(b"/");
        let path = RepoPath::parse(folder.unwrap_or(path)).map_err(|_| GitError::Misunderstood)?;
        let found = if folder.is_some() {
            let (old, new) = (None, None);
            Some((Mode::Submodule, Content::Submodule { old, new }))
        } else {
            match look_at(path.in_folder(root).as_path(), &mut left) {
                Ok(found) => Some(found),
                // It is gone by now, so there is nothing to show.
                Err(error) if error.kind() == ErrorKind::NotFound => None,
                Err(_) => Some((Mode::File, Content::Unreadable)),
            }
        };
        files.extend(found.map(|(mode, content)| FileDiff {
            path,
            edit: Edit::Added,
            mode: Some(mode),
            mode_before: None,
            content,
        }));
    }
    Ok(files)
}

fn look_at(file: &Path, left: &mut u64) -> std::io::Result<(Mode, Content)> {
    let metadata = file.symlink_metadata()?;
    if metadata.is_symlink() {
        // Where it leads is all that git keeps of it.
        let target = fs::read_link(file)?;
        return Ok((Mode::Link, content(&os_bytes(target.as_os_str()))));
    }
    let mode = mode(&metadata);
    // Reading from anything else than a file could wait for ever.
    if !metadata.is_file() || metadata.len() > MOST.min(*left) {
        return Ok((mode, Content::TooLarge));
    }
    let mut bytes = Vec::new();
    // It may be growing.
    File::open(file)?.take(MOST).read_to_end(&mut bytes)?;
    *left = left.saturating_sub(bytes.len() as u64);
    Ok((mode, content(&bytes)))
}

#[cfg(unix)]
fn mode(metadata: &fs::Metadata) -> Mode {
    use std::os::unix::fs::PermissionsExt as _;
    if metadata.permissions().mode() & 0o100 == 0 {
        Mode::File
    } else {
        Mode::Program
    }
}

#[cfg(not(unix))]
const fn mode(_: &fs::Metadata) -> Mode {
    Mode::File
}

/// The content of a new file with these bytes.
pub(crate) fn content(bytes: &[u8]) -> Content {
    if bytes.is_empty() {
        return Content::Same;
    }
    if bytes[..bytes.len().min(BEGINNING)].contains(&0) {
        return Content::Binary;
    }
    // Written down as git does it, so that there is one way to read lines.
    let ended = bytes.ends_with(b"\n");
    let lines = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    let lines = lines.split(|byte| *byte == b'\n');
    let mut answer = format!("@@ -0,0 +1,{} @@\n", lines.clone().count()).into_bytes();
    for line in lines {
        answer.push(b'+');
        answer.extend_from_slice(line);
        answer.push(b'\n');
    }
    if !ended {
        answer.extend_from_slice(b"\\ No newline at end of file\n");
    }
    Patch::parse(&mut Lines::new(&answer)).map_or(Content::Binary, Content::Text)
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Repo;

    use super::*;

    #[test]
    fn a_file_looks_as_if_it_was_added() {
        let Content::Text(patch) = content(b"one\n\n-- two") else {
            panic!("no text");
        };
        let lines = &patch.hunks()[0].lines;
        let texts: Vec<_> = lines.iter().map(|line| patch.text(line)).collect();
        assert_eq!(texts, [&b"one"[..], b"", b"-- two"]);
        assert_eq!(lines.iter().filter(|line| line.ended).count(), 2);
        assert_eq!(content(b""), Content::Same);
        assert_eq!(content(b"a\0b"), Content::Binary);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_nobody_may_read_is_there_all_the_same() {
        let repo = Repo::new();
        repo.write("secret", "abc\n");
        repo.chmod("secret", 0o000);
        let files = read(b"gone\0secret\0", &repo.path(), &Control::default()).unwrap();
        // Root may read everything.
        let is_root = fs::read(repo.at("secret")).is_ok();
        let [secret] = <[FileDiff; 1]>::try_from(files).unwrap();
        assert!(is_root || secret.content == Content::Unreadable);
    }

    #[test]
    fn large_files_are_not_read() {
        let repo = Repo::new();
        repo.write("small", "abc\n");
        repo.write("large", &"x\n".repeat(2 * 1024 * 1024));
        let look = |name, mut left| look_at(&repo.at(name), &mut left).unwrap().1;
        assert_eq!(look("large", u64::MAX), Content::TooLarge);
        assert_eq!(look("small", 3), Content::TooLarge);
        assert!(matches!(look("small", 4), Content::Text(_)));
    }
}
