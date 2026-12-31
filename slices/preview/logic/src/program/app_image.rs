//! The icon of an `AppImage`: a program with a file system behind it, which is a squashfs.
//!
//! The older kind with a CD behind it, and those with other file systems, have none here.

use std::fs::File;
use std::io::{BufReader, Seek as _};
use std::path::{Component, Path, PathBuf};

use backhand::{FilesystemReader, InnerNode, SquashfsFileReader};

use super::numbers::{u16_at, u32_at, u64_at};
use super::{picture, read_all, read_at};
use crate::picture::{Decoded, Side, Unreadable};

/// Where the icon has to be. Often it is a link to another file.
const ICON: &str = "/.DirIcon";

/// A link that leads to itself has no end.
const MOST_LINKS: usize = 8;

pub(super) fn icon(mut file: File, side: Side) -> Result<Decoded, Unreadable> {
    let head = read_at(&file, 0, 64).ok_or(Unreadable::Unknown)?;
    let end = end_of_program(&head).ok_or(Unreadable::Unknown)?;
    if read_at(&file, end, 4).as_deref() != Some(b"hsqs") {
        return Err(Unreadable::Unknown);
    }
    file.rewind().map_err(|_| Unreadable::Broken)?;
    let files = FilesystemReader::from_reader_with_offset(BufReader::new(file), end);
    let files = files.map_err(|_| Unreadable::Broken)?;
    // Some forget the first one, but the desktop file needs the others.
    let beside = files.files().map(|node| &*node.fullpath).filter(|path| {
        let ending = path.extension().and_then(|it| it.to_str());
        path.parent() == Some(Path::new("/")) && matches!(ending, Some("png" | "svg"))
    });
    let mut found = Err(Unreadable::Unknown);
    for path in std::iter::once(Path::new(ICON)).chain(beside) {
        let Some(file) = follow(&files, path) else {
            continue;
        };
        let content = read_all(files.file(file).reader());
        found = picture(content.ok_or(Unreadable::Broken)?, side);
        if found.is_ok() {
            break;
        }
    }
    found
}

/// The table of sections is the last part of a program.
fn end_of_program(head: &[u8]) -> Option<u64> {
    let (table, sizes) = match head.get(4..6)? {
        [1, 1] => (u64::from(u32_at(head, 0x20)?), 0x2e),
        [2, 1] => (u64_at(head, 0x28)?, 0x3a),
        _ => return None,
    };
    let (size, count) = (u16_at(head, sizes)?, u16_at(head, sizes + 2)?);
    table.checked_add(u64::from(size) * u64::from(count))
}

fn follow<'a>(files: &'a FilesystemReader<'_>, path: &Path) -> Option<&'a SquashfsFileReader> {
    let mut path = path.to_owned();
    for _ in 0..MOST_LINKS {
        let node = files.files().find(|node| node.fullpath == path)?;
        match &node.inner {
            InnerNode::File(file) => return Some(file),
            InnerNode::Symlink(link) => path = beside(&path, &link.link),
            InnerNode::Dir(_)
            | InnerNode::CharacterDevice(_)
            | InnerNode::BlockDevice(_)
            | InnerNode::NamedPipe
            | InnerNode::Socket => return None,
        }
    }
    None
}

/// Where a link leads. It never leaves these files, as nothing else is looked at.
fn beside(link: &Path, target: &Path) -> PathBuf {
    let mut path = link.parent().unwrap_or(link).to_owned();
    for part in target.components() {
        match part {
            Component::RootDir => path = PathBuf::from("/"),
            Component::ParentDir => drop(path.pop()),
            Component::Normal(name) => path.push(name),
            Component::CurDir | Component::Prefix(_) => {}
        }
    }
    path
}
