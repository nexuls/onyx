//! Reads 7z.
//!
//! Files are packed together in blocks. To get at one, all before it in its block have to
//! be unpacked, and a fault costs the rest of its block, but not the other blocks.

use std::io::{BufReader, Read};

use sevenz_rust2::{Archive, ArchiveEntry, BlockDecoder, Error, NtTime, Password};

use super::teller::{Counted, Teller};
use super::{DICTIONARY, trouble_of};
use crate::entry::Stamp;
use crate::wire::{LONGEST_NAME, Meta, Request, What};
use crate::{Format, Trouble};

/// Says that the upper half of the attributes is the mode of a Unix file.
const HAS_MODE: u32 = 0x8000;

pub(super) fn read(
    file: Counted<'_, '_>,
    request: &Request,
    teller: &Teller<'_>,
) -> Result<(), Trouble> {
    let mut file = BufReader::new(file);
    let password = request.password.as_deref();
    let key = password.map_or_else(Password::empty, Password::from);
    let limit = usize::try_from(DICTIONARY >> 10).unwrap_or(usize::MAX);
    let archive = Archive::read_with_memory_limit(&mut file, &key, limit);
    let archive = archive.map_err(|error| trouble(&error, password.is_some()))?;
    let is_locked = |place| archive.is_file_encrypted(place);
    let wanted = |entry: &ArchiveEntry| request.wants(entry.name().as_bytes());
    let mut files = archive.files.iter().enumerate();
    let any_locked = files.any(|(place, entry)| is_locked(place) && wanted(entry));
    if request.content && password.is_none() && any_locked {
        return Err(Trouble::Locked);
    }
    teller.head(Format::SevenZip, None);
    if !request.content {
        for (place, entry) in archive.files.iter().enumerate() {
            tell(entry, is_locked(place), None, teller);
        }
        return Ok(());
    }

    let mut any_whole = false;
    for block in 0..archive.blocks.len() {
        let decoder =
            BlockDecoder::new_with_memory_limit(1, limit, block, &archive, &key, &mut file);
        let entries = decoder.entries().to_vec();
        let mut waiting = entries.iter().filter(|entry| wanted(entry)).count();
        if waiting == 0 {
            continue;
        }
        let mut done = 0;
        let result = decoder.for_each_entries(&mut |entry, content| {
            done += 1;
            if !wanted(entry) {
                return Ok(true);
            }
            one(entry, any_locked, content, teller)?;
            any_whole |= entry.has_stream;
            waiting -= 1;
            // The rest of the block would be unpacked for nothing.
            Ok(request.only.is_none() || waiting > 0)
        });
        if let Err(error) = result {
            let trouble = trouble(&error, password.is_some());
            // With a wrong password everything looks damaged, and that is no use to anybody.
            let is_guess = any_locked && !any_whole && trouble == Trouble::Broken;
            match trouble {
                Trouble::Broken if !is_guess => {}
                Trouble::Broken => return Err(Trouble::WrongPassword),
                Trouble::Unknown
                | Trouble::Locked
                | Trouble::WrongPassword
                | Trouble::Unsupported
                | Trouble::InParts
                | Trouble::TooLarge => return Err(trouble),
            }
            let rest = entries[done.min(entries.len())..].iter();
            for entry in rest.filter(|entry| wanted(entry)) {
                if tell(entry, any_locked, None, teller) {
                    teller.damaged();
                }
            }
        }
    }
    let blocks = &archive.stream_map.file_block_index;
    for (entry, _) in archive
        .files
        .iter()
        .zip(blocks)
        .filter(|(entry, block)| block.is_none() && wanted(entry))
    {
        one(entry, false, &mut [].as_slice(), teller).map_err(|_| Trouble::Broken)?;
    }
    Ok(())
}

/// Tells of an entry with what is in it.
fn one(
    entry: &ArchiveEntry,
    locked: bool,
    content: &mut dyn Read,
    teller: &Teller<'_>,
) -> Result<(), Error> {
    let mut target = None;
    if is_link(entry) {
        let mut text = Vec::new();
        content.take(LONGEST_NAME as u64).read_to_end(&mut text)?;
        target = Some(text);
    }
    if tell(entry, locked, target, teller) {
        teller.content(content)?;
    }
    Ok(())
}

/// Returns whether content has to follow.
fn tell(entry: &ArchiveEntry, locked: bool, target: Option<Vec<u8>>, teller: &Teller<'_>) -> bool {
    // It says that a file is to be deleted, and makes sense only for updates.
    if entry.is_anti_item() {
        return false;
    }
    let what = match (&target, is_link(entry)) {
        _ if entry.is_directory() => What::Folder,
        (Some(_), _) => What::Link,
        (None, true) => What::BlindLink,
        (None, false) => What::File(Some(entry.size())),
    };
    let modified = entry.has_last_modified_date.then(|| {
        let ticks = |time: NtTime| i64::try_from(u64::from(time)).unwrap_or(i64::MAX);
        let since = ticks(entry.last_modified_date()) - ticks(NtTime::UNIX_EPOCH);
        // Of 100 nanoseconds.
        Stamp::Exact(since.div_euclid(10_000_000))
    });
    let meta = Meta {
        what,
        modified,
        mode: mode(entry),
        locked: locked && entry.has_stream(),
    };
    teller.entry(meta, entry.name().as_bytes(), &target.unwrap_or_default());
    matches!(what, What::File(_))
}

fn mode(entry: &ArchiveEntry) -> Option<u32> {
    let attributes = entry.windows_attributes();
    (entry.has_windows_attributes && attributes & HAS_MODE != 0).then_some(attributes >> 16)
}

fn is_link(entry: &ArchiveEntry) -> bool {
    mode(entry).is_some_and(|mode| mode & 0o17_0000 == 0o12_0000)
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "the library has many words for damage"
)]
fn trouble(error: &Error, has_password: bool) -> Trouble {
    match error {
        Error::MaybeBadPassword(_) if has_password => Trouble::WrongPassword,
        Error::PasswordRequired | Error::MaybeBadPassword(_) => Trouble::Locked,
        Error::MaxMemLimited { .. } => Trouble::TooLarge,
        Error::Io(error, _) => trouble_of(error),
        Error::UnsupportedCompressionMethod(_)
        | Error::Unsupported(_)
        | Error::UnsupportedVersion { .. }
        | Error::ExternalUnsupported => Trouble::Unsupported,
        _ => Trouble::Broken,
    }
}
