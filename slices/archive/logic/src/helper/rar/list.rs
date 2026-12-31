//! [`list`]: what the headers of a RAR say.

use rars::rar50::FileHeader;
use rars::{
    Archive, ArchiveFamily, ArchiveMember, AttrSource, StoredTimestamp,
    filename::LegacyNameEncoding,
};

use super::unpacked::Unpack;
use crate::Encoding;
use crate::entry::Stamp;
use crate::wire::{Meta, Request, What};

/// What a member is, with its name as text.
pub(super) struct Listed {
    pub(super) name: Vec<u8>,
    pub(super) meta: Meta,
    pub(super) target: Vec<u8>,
    /// How much of the archive it takes.
    pub(super) packed: u64,
    pub(super) unpack: Unpack,
}

pub(super) fn list(archive: &Archive, request: &Request) -> (Option<Encoding>, Vec<Listed>) {
    let members: Vec<_> = archive.members().collect();
    // What was packed without a file of its own may not know how long it is.
    let sizes: Vec<_> = if let Archive::Rar50Plus(archive) = archive {
        let sizes = archive.files().map(FileHeader::known_unpacked_size);
        sizes.collect()
    } else {
        Vec::new()
    };
    let vague = members.iter().filter(|it| !it.name_is_unicode());
    let chosen = request.encoding.as_deref().and_then(Encoding::parse);
    let guess = || Encoding::guess(vague.map(|it| it.meta.name_bytes()));
    let encoding = chosen.or_else(guess);
    let is_solid = match archive {
        Archive::Rar13(archive) => archive.main.is_solid(),
        Archive::Rar15To40(archive) => archive.main.is_solid(),
        Archive::Rar50Plus(archive) => archive.main.is_solid(),
        // Only costs time if it is not.
        _ => true,
    };
    let members: Vec<_> = members
        .iter()
        .enumerate()
        .map(|(place, member)| {
            let mut listed = listed(member, encoding, is_solid, request);
            if let (What::File(size), Some(known)) = (&mut listed.meta.what, sizes.get(place)) {
                *size = *known;
            }
            listed
        })
        .collect();
    (encoding, members)
}

fn listed(
    member: &ArchiveMember,
    encoding: Option<Encoding>,
    is_solid: bool,
    request: &Request,
) -> Listed {
    let raw = member.meta.name_bytes();
    let text = encoding.filter(|_| !member.name_is_unicode()).map(|it| {
        let dos = || LegacyNameEncoding::Cp437.decode(raw).ok();
        it.decode(raw).or_else(dos)
    });
    let mut name = text
        .flatten()
        .map_or_else(|| raw.to_vec(), String::into_bytes);
    // Only the newest separate folders with a slash, wherever they were made.
    if member.meta.family != ArchiveFamily::Rar50Plus {
        name = name.into_iter().map(slash).collect();
    }

    let is_unix = member.meta.attr_source() == AttrSource::Unix;
    let mode = u32::try_from(member.meta.file_attr)
        .ok()
        .filter(|_| is_unix);
    let is_old_link = mode.is_some_and(|mode| mode & 0o17_0000 == 0o12_0000);
    let (what, target) = match member.readable_redirection() {
        Some(link) => redirection(link.redirection_type, &link.target_name),
        None if member.meta.is_redirection => (What::Special, Vec::new()),
        None if member.meta.is_directory => (What::Folder, Vec::new()),
        None if is_old_link => (What::BlindLink, Vec::new()),
        None => (What::File(Some(member.meta.unpacked_size)), Vec::new()),
    };
    let wanted = request.content && request.wants(&name);
    let unpack = match what {
        What::File(_) | What::BlindLink if wanted => Unpack::Send,
        _ if is_solid && member.meta.has_payload() => Unpack::PassOver,
        What::File(_)
        | What::BlindLink
        | What::Folder
        | What::Link
        | What::SameAs
        | What::Special => Unpack::Leave,
    };
    let meta = Meta {
        what,
        modified: modified(member),
        mode,
        locked: member.meta.is_encrypted,
    };
    Listed {
        name,
        meta,
        target,
        packed: member.meta.packed_size,
        unpack,
    }
}

fn slash(byte: u8) -> u8 {
    if byte == b'\\' { b'/' } else { byte }
}

/// Newer archives have these instead of content.
fn redirection(kind: u64, target: &[u8]) -> (What, Vec<u8>) {
    match kind {
        1 => (What::Link, target.to_vec()),
        // Of Windows.
        2 => (What::Link, target.iter().copied().map(slash).collect()),
        // The same file under another name, or a file with the same content.
        4 | 5 => (What::SameAs, target.to_vec()),
        // A junction leads to a place on the computer where it was packed.
        _ => (What::Special, Vec::new()),
    }
}

fn modified(member: &ArchiveMember) -> Option<Stamp> {
    let stored = member.meta.stored_modification_time()?;
    if !matches!(stored, StoredTimestamp::DosLocal(_)) {
        let time = member.meta.modification_time()?;
        return Some(Stamp::Exact(time.unix_seconds()));
    }
    let (year, month, day, hour, minute, second) = stored.calendar_fields()?;
    let parts = [month, day, hour, minute, second];
    let parts = parts.map(|it| i8::try_from(it).unwrap_or(-1));
    Some(Stamp::Wall(i16::try_from(year).ok()?, parts))
}
