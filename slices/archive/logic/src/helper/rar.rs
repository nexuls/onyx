//! Reads RAR.
//!
//! The library gives content to writers that must own all they need, but only this thread can
//! talk to the app. So a second thread unpacks, in one go even if files are packed together,
//! and [`Unpacked`] is where its content arrives. The library checks what it unpacks against
//! the checksums in the archive.

use std::fs::File;
use std::io::{self, Read as _};

use rars::{ArchiveReadOptions, ArchiveReader, Error, ErrorKind};

use super::DICTIONARY;
use super::teller::Teller;
use crate::wire::{LONGEST_NAME, Request, What};
use crate::{Format, Trouble};

mod list;
mod unpacked;

use list::{Listed, list};
use unpacked::{Unpack, Unpacked};

/// What the library may use while it unpacks. The rest of the helper needs some too.
const WORKSPACE: u64 = DICTIONARY + (256 << 20);

pub(super) fn read(file: File, request: &Request, teller: &Teller<'_>) -> Result<(), Trouble> {
    let password = request.password.as_deref().map(str::as_bytes);
    let archive = ArchiveReader::read_reader_with_options(file, options(password));
    let archive = archive.map_err(|error| trouble(&error))?;
    if archive.is_volume() {
        return Err(Trouble::InParts);
    }
    let (encoding, members) = list(&archive, request);
    let is_wanted = |member: &&Listed| member.unpack == Unpack::Send;
    if password.is_none() && members.iter().filter(is_wanted).any(|it| it.meta.locked) {
        return Err(Trouble::Locked);
    }
    teller.head(Format::Rar, encoding);
    if request.content {
        teller.count_content();
        let plan = members.iter().map(|it| (it.unpack, it.packed)).collect();
        let password = request.password.clone().map(String::into_bytes);
        let mut unpacked = Unpacked::start(archive.clone(), plan, password, teller);
        unpack(members, request, &mut unpacked, teller)?;
    } else {
        for member in members.iter().filter(|it| request.wants(&it.name)) {
            teller.entry(member.meta.clone(), &member.name, &member.target);
        }
    }
    // Everything before the cut was read.
    archive
        .truncation()
        .map_or(Ok(()), |_| Err(Trouble::Broken))
}

fn options(password: Option<&[u8]>) -> ArchiveReadOptions<'_> {
    ArchiveReadOptions::with_optional_password(password)
        .with_max_rar50_dictionary_bytes(DICTIONARY)
        .with_max_reader_workspace_bytes(WORKSPACE)
        .with_threads(1)
        .with_rar50_decode_workers(0)
}

/// Tells of everything that is wanted, with its content.
fn unpack(
    members: Vec<Listed>,
    request: &Request,
    unpacked: &mut Unpacked<'_, '_>,
    teller: &Teller<'_>,
) -> Result<(), Trouble> {
    let (mut any_whole, mut any_opened) = (false, false);
    for mut member in members.into_iter().filter(|it| request.wants(&it.name)) {
        if member.unpack != Unpack::Send {
            teller.entry(member.meta, &member.name, &member.target);
            continue;
        }
        let locked = member.meta.locked;
        let is_link = member.meta.what == What::BlindLink;
        // Before the entry is told, as this is about all of them.
        if unpacked.begin() == Some(Trouble::WrongPassword) && !any_opened {
            return Err(Trouble::WrongPassword);
        }
        if is_link {
            let mut target = Vec::new();
            let most = LONGEST_NAME as u64;
            let read = unpacked.by_ref().take(most).read_to_end(&mut target);
            if read.is_ok() && io::copy(unpacked, &mut io::sink()).is_ok() {
                (member.meta.what, member.target) = (What::Link, target);
            }
        }
        let size = match member.meta.what {
            What::File(size) => size,
            What::Folder | What::Link | What::BlindLink | What::SameAs | What::Special => None,
        };
        teller.entry(member.meta, &member.name, &member.target);
        if !is_link {
            teller.content_of(&mut *unpacked, member.packed, size.unwrap_or(0));
        }
        match unpacked.trouble {
            None => {
                any_whole = true;
                // Nothing had to be unlocked for an empty one.
                any_opened |= locked && member.packed > 0;
            }
            // Older ones show it only after unpacking.
            Some(Trouble::WrongPassword) if !any_opened => return Err(Trouble::WrongPassword),
            Some(trouble @ (Trouble::Unsupported | Trouble::TooLarge)) if !any_whole => {
                return Err(trouble);
            }
            Some(_) => {}
        }
    }
    Ok(())
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "the library has many words for damage"
)]
fn trouble(error: &Error) -> Trouble {
    match error.kind() {
        ErrorKind::PasswordRequired => Trouble::Locked,
        ErrorKind::BadPassword => Trouble::WrongPassword,
        ErrorKind::UnsupportedFormat | ErrorKind::UnsupportedFeature => Trouble::Unsupported,
        ErrorKind::ResourceLimit => Trouble::TooLarge,
        _ => Trouble::Broken,
    }
}
