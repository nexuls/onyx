//! Reads zips.

use std::io::{BufReader, Read as _};

use zip::result::ZipError;
use zip::{ExtraField, System, ZipArchive};

use super::teller::{Counted, Teller};
use super::trouble_of;
use crate::entry::Stamp;
use crate::wire::{LONGEST_NAME, Meta, Request, What};
use crate::{Encoding, Format, Trouble};

type Archive<'t, 'o> = ZipArchive<BufReader<Counted<'t, 'o>>>;

struct Listed {
    name: Vec<u8>,
    meta: Meta,
}

pub(super) fn read(
    file: Counted<'_, '_>,
    request: &Request,
    teller: &Teller<'_>,
) -> Result<(), Trouble> {
    let mut archive = ZipArchive::new(BufReader::new(file)).map_err(|error| trouble(&error))?;
    let mut raw = Vec::with_capacity(archive.len());
    for place in 0..archive.len() {
        let file = archive
            .by_index_raw(place)
            .map_err(|error| trouble(&error))?;
        raw.push(file.name_raw().to_vec());
    }
    let chosen = request.encoding.as_deref().and_then(Encoding::parse);
    let encoding = chosen.or_else(|| Encoding::guess(raw.iter().map(Vec::as_slice)));
    // Some programs on Windows separate folders in their own way.
    let is_dos = !raw.iter().any(|name| name.contains(&b'/'));

    let password = request.password.as_ref().map(String::as_bytes);
    if request.content && password.is_none() {
        for (place, raw) in raw.iter().enumerate() {
            let listed = list(&mut archive, place, raw, encoding, is_dos)?;
            if listed.meta.locked && request.wants(&listed.name) {
                return Err(Trouble::Locked);
            }
        }
    }
    teller.head(Format::Zip, encoding);
    if request.content {
        teller.count_content();
    }
    for (place, raw) in raw.iter().enumerate() {
        let listed = list(&mut archive, place, raw, encoding, is_dos)?;
        if !request.wants(&listed.name) {
            continue;
        }
        one(&mut archive, place, listed, request, teller)?;
    }
    Ok(())
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "only one of many fields has a time"
)]
fn list(
    archive: &mut Archive<'_, '_>,
    place: usize,
    raw: &[u8],
    encoding: Option<Encoding>,
    is_dos: bool,
) -> Result<Listed, Trouble> {
    let file = archive
        .by_index_raw(place)
        .map_err(|error| trouble(&error))?;
    let text = encoding.and_then(|it| it.decode(raw));
    let mut name = match (encoding, text) {
        (None, _) => raw.to_vec(),
        (Some(_), Some(text)) => text.into_bytes(),
        (Some(_), None) => match file.name() {
            Ok(name) => name.into_owned().into_bytes(),
            Err(_) => raw.to_vec(),
        },
    };
    let is_unix = file.system() == System::Unix;
    if is_dos && !is_unix {
        name.iter_mut()
            .filter(|it| **it == b'\\')
            .for_each(|it| *it = b'/');
    }
    let what = if file.is_dir() || name.ends_with(b"/") {
        What::Folder
    } else if file.is_symlink() {
        What::BlindLink
    } else {
        What::File(Some(file.size()))
    };
    let exact = file.extra_data_fields().find_map(|field| match field {
        ExtraField::ExtendedTimestamp(times) => times.mod_time(),
        _ => None,
    });
    let wall = file.last_modified().and_then(|time| {
        let parts = [
            time.month(),
            time.day(),
            time.hour(),
            time.minute(),
            time.second(),
        ];
        let year = i16::try_from(time.year()).ok()?;
        // Zips have no older time, so this is what stands there when none is known.
        if (year, parts) == (1980, [1, 1, 0, 0, 0]) {
            return None;
        }
        Some(Stamp::Wall(
            year,
            parts.map(|it| i8::try_from(it).unwrap_or(-1)),
        ))
    });
    let meta = Meta {
        what,
        modified: exact.map(|it| Stamp::Exact(it.into())).or(wall),
        mode: file.unix_mode().filter(|_| is_unix),
        locked: file.encrypted(),
    };
    Ok(Listed { name, meta })
}

/// Tells of one entry. One that is damaged does not keep the others back.
fn one(
    archive: &mut Archive<'_, '_>,
    place: usize,
    Listed { name, mut meta }: Listed,
    request: &Request,
    teller: &Teller<'_>,
) -> Result<(), Trouble> {
    let is_file = matches!(meta.what, What::File(_));
    let wanted = (is_file && request.content) || meta.what == What::BlindLink;
    if !wanted {
        teller.entry(meta, &name, &[]);
        return Ok(());
    }
    let password = request.password.as_ref().map(String::as_bytes);
    let opened = match password {
        Some(password) if meta.locked => archive.by_index_decrypt(place, password),
        _ => archive.by_index(place),
    };
    if is_file {
        // Before the entry is told, as this is about all of them.
        if matches!(opened, Err(ZipError::InvalidPassword)) {
            return Err(Trouble::WrongPassword);
        }
        teller.entry(meta, &name, &[]);
        match opened {
            Ok(file) => {
                let (packed, size) = (file.compressed_size(), file.size());
                teller.content_of(file, packed, size);
            }
            Err(_) => teller.damaged(),
        }
        return Ok(());
    }
    let mut target = Vec::new();
    let most = LONGEST_NAME as u64;
    if let Ok(link) = opened
        && link.take(most).read_to_end(&mut target).is_ok()
    {
        meta.what = What::Link;
    }
    teller.entry(meta, &name, &target);
    Ok(())
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "the library has many words for damage"
)]
fn trouble(error: &ZipError) -> Trouble {
    match error {
        ZipError::Io(error) => trouble_of(error),
        ZipError::InvalidPassword => Trouble::WrongPassword,
        ZipError::CompressionMethodNotSupported(_) | ZipError::UnsupportedArchive(_) => {
            Trouble::Unsupported
        }
        _ => Trouble::Broken,
    }
}
