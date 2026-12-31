//! Writes tar, packed with zstd or gzip.

use std::io::{self, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use onyx_core::Permissions;
use tar::{Builder, EntryType, Header};

use super::gather::{Thing, What};
use super::source::{Short, Source};
use super::{Desk, threads};
use crate::Strength;

pub(super) fn zstd<W: Write>(
    file: W,
    things: &[Thing],
    strength: Strength,
    desk: &Desk<'_>,
) -> io::Result<W> {
    let level = match strength {
        Strength::Fast => 1,
        Strength::Normal => 6,
        Strength::Small => 19,
    };
    let mut packer = zstd::Encoder::new(file, level)?;
    packer.include_checksum(true)?;
    packer.multithread(threads())?;
    entries(packer, things, desk)?.finish()
}

pub(super) fn gzip<W: Write>(
    file: W,
    things: &[Thing],
    strength: Strength,
    desk: &Desk<'_>,
) -> io::Result<W> {
    let level = super::deflate_level(strength);
    let packer = flate2::write::GzEncoder::new(file, flate2::Compression::new(level));
    entries(packer, things, desk)?.finish()
}

fn entries<W: Write>(to: W, things: &[Thing], desk: &Desk<'_>) -> io::Result<W> {
    let mut tar = Builder::new(to);
    for thing in things {
        desk.go_on()?;
        let name = path_of(&thing.name);
        let name = name.as_ref();
        let mut header = Header::new_gnu();
        let (kind, usual) = match thing.what {
            What::File(_) => (EntryType::Regular, 0o644),
            What::Folder => (EntryType::Directory, 0o755),
            What::Link(_) => (EntryType::Symlink, 0o777),
        };
        header.set_entry_type(kind);
        header.set_mode(thing.permissions.map_or(usual, Permissions::mode) & 0o777);
        header.set_mtime(seconds(thing.modified));
        header.set_size(0);
        match &thing.what {
            What::File(_) => {
                if let Some(source) = Source::open(desk, thing, Short::Fill) {
                    header.set_size(source.size());
                    tar.append_data(&mut header, name, source)?;
                }
                continue;
            }
            What::Folder => tar.append_data(&mut header, name, io::empty())?,
            What::Link(target) => tar.append_link(&mut header, name, target)?,
        }
        desk.done(&thing.path, 1, 0);
    }
    tar.into_inner()
}

/// 1970 for whatever is older, as a tar can hold nothing before that.
fn seconds(time: Option<SystemTime>) -> u64 {
    let since = time.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    since.unwrap_or_default().as_secs()
}

#[cfg(unix)]
fn path_of(name: &[u8]) -> impl AsRef<Path> {
    use std::os::unix::ffi::OsStrExt as _;
    std::ffi::OsStr::from_bytes(name)
}

#[cfg(not(unix))]
fn path_of(name: &[u8]) -> impl AsRef<Path> {
    String::from_utf8_lossy(name).into_owned()
}
