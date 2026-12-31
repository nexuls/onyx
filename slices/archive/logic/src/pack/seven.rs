//! Writes 7z.
//!
//! Small files are packed together, which makes them much smaller, since they are often
//! alike. But to get at one of them, all before it have to be unpacked, so such a block
//! must not become too large.

use std::io::{self, Seek, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use onyx_core::Permissions;
use sevenz_rust2::encoder_options::{AesEncoderOptions, Lzma2Options};
use sevenz_rust2::{ArchiveEntry, ArchiveWriter, Error, NtTime, SourceReader};

use super::gather::{Thing, What};
use super::source::{Short, Source};
use super::{Desk, threads};
use crate::{Password, Strength};

/// How many files at most are packed, and so open, together.
const FILES: usize = 128;
/// How much they have together.
const BLOCK: u64 = 64 << 20;
/// How much each thread works on.
const CHUNK: u64 = 32 << 20;

/// The upper half of the attributes is the mode of a Unix file.
const HAS_MODE: u32 = 0x8000;
const IS_FOLDER: u32 = 0x10;

pub(super) fn write<W: Write + Seek>(
    file: W,
    things: &[Thing],
    password: Option<&Password>,
    strength: Strength,
    desk: &Desk<'_>,
) -> io::Result<W> {
    // More would need gigabytes of memory for each thread.
    let (level, threads) = match strength {
        Strength::Fast => (1, threads()),
        Strength::Normal => (5, threads()),
        Strength::Small => (7, threads().min(2)),
    };
    let mut seven = ArchiveWriter::new(file).map_err(plain)?;
    let packing = Lzma2Options::from_level_mt(level, threads, CHUNK).into();
    seven.set_content_methods(match password {
        Some(password) => vec![
            AesEncoderOptions::new(password.text().into()).into(),
            packing,
        ],
        None => vec![packing],
    });
    seven.set_encrypt_header(password.is_some());
    let mut block = Block::default();
    for thing in things {
        desk.go_on()?;
        let name = thing.text(desk);
        let entry = describe(thing, &name);
        match &thing.what {
            What::File(_) => {
                let Some(source) = Source::open(desk, thing, Short::End) else {
                    continue;
                };
                if source.size() == 0 {
                    push(&mut seven, entry, None)?;
                } else {
                    block.size += source.size();
                    block.entries.push(entry);
                    block.sources.push(source.into());
                    if block.is_full() {
                        std::mem::take(&mut block).write(&mut seven)?;
                    }
                    continue;
                }
            }
            What::Folder => push(&mut seven, entry, None)?,
            What::Link(target) => {
                let target = target.to_string_lossy();
                push(&mut seven, entry, Some(target.as_bytes()))?;
            }
        }
        desk.done(&thing.path, 1, 0);
    }
    block.write(&mut seven)?;
    seven.finish()
}

/// Files that are packed together.
#[derive(Default)]
struct Block<'a, 'p> {
    entries: Vec<ArchiveEntry>,
    sources: Vec<SourceReader<Source<'a, 'p>>>,
    size: u64,
}

impl Block<'_, '_> {
    fn is_full(&self) -> bool {
        self.entries.len() >= FILES || self.size >= BLOCK
    }

    fn write<W: Write + Seek>(self, seven: &mut ArchiveWriter<W>) -> io::Result<()> {
        if self.entries.is_empty() {
            return Ok(());
        }
        let pushed = seven.push_archive_entries(self.entries, self.sources);
        pushed.map(drop).map_err(plain)
    }
}

fn push<W: Write + Seek>(
    seven: &mut ArchiveWriter<W>,
    entry: ArchiveEntry,
    content: Option<&[u8]>,
) -> io::Result<()> {
    let pushed = seven.push_archive_entry(entry, content);
    pushed.map(drop).map_err(plain)
}

fn describe(thing: &Thing, name: &str) -> ArchiveEntry {
    let is_folder = matches!(thing.what, What::Folder);
    let mut entry = if is_folder {
        ArchiveEntry::new_directory(name)
    } else {
        ArchiveEntry::new_file(name)
    };
    let kind = match thing.what {
        What::File(_) => 0o10_0000,
        What::Folder => 0o4_0000,
        What::Link(_) => 0o12_0000,
    };
    let is_link = matches!(thing.what, What::Link(_));
    // Without a mode, a link would come out as a file.
    let mode = thing.permissions.map(Permissions::mode);
    let mode = mode.or_else(|| is_link.then_some(0o777));
    let folder = if is_folder { IS_FOLDER } else { 0 };
    let mode = mode.map_or(0, |mode| (kind | mode & 0o777) << 16 | HAS_MODE);
    entry.has_windows_attributes = true;
    entry.windows_attributes = mode | folder;
    if let Some(ticks) = thing.modified.and_then(ticks) {
        entry.has_last_modified_date = true;
        entry.last_modified_date = NtTime::from(ticks);
    }
    entry
}

/// Of 100 nanoseconds, since 1601.
fn ticks(time: SystemTime) -> Option<u64> {
    let since = time.duration_since(UNIX_EPOCH).ok()?;
    let ticks = u64::try_from(since.as_nanos() / 100).ok()?;
    u64::from(NtTime::UNIX_EPOCH).checked_add(ticks)
}

fn plain(error: Error) -> io::Error {
    if let Error::Io(error, _) = error {
        return error;
    }
    io::Error::other(error.to_string())
}
