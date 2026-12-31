//! Writes zip.

use std::collections::HashSet;
use std::io::{self, Seek, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use jiff::Timestamp;
use jiff::tz::TimeZone;
use onyx_core::Permissions;
use zip::write::{FileOptions, SimpleFileOptions};
use zip::{AesMode, CompressionMethod, DateTime, ZipWriter};

use super::Desk;
use super::gather::{Thing, What};
use super::source::{Short, Source};
use crate::{Password, Strength};

/// Beyond this a file needs the newer form, in which sizes have 8 bytes. Below the real
/// limit, as content that cannot be packed grows a little.
const LARGE: u64 = 0xF000_0000;

pub(super) fn write<W: Write + Seek>(
    file: W,
    things: &[Thing],
    password: Option<&Password>,
    strength: Strength,
    desk: &Desk<'_>,
) -> io::Result<W> {
    let mut zip = ZipWriter::new(file);
    let level = super::deflate_level(strength);
    let mut names = HashSet::new();
    for thing in things {
        desk.go_on()?;
        let name = thing.text(desk);
        if !names.insert(name.clone()) {
            desk.left_out(&name, "another one has this name already");
            continue;
        }
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(level.into()))
            .last_modified_time(wall(thing.modified));
        let options = match thing.permissions {
            Some(permissions) => options.unix_permissions(Permissions::mode(permissions)),
            None => options,
        };
        // The time above has steps of two seconds, and does not say where on earth it is.
        let options = options.with_extended_timestamp(seconds(thing.modified), None, None)?;
        let options = match password {
            Some(password) => options.with_aes_encryption(AesMode::Aes256, password.text()),
            None => options,
        };
        match &thing.what {
            What::File(_) => {
                let Some(mut source) = Source::open(desk, thing, Short::End) else {
                    continue;
                };
                let options: FileOptions<'_, '_, _> = options.large_file(source.size() >= LARGE);
                zip.start_file(name, options)?;
                io::copy(&mut source, &mut zip)?;
                continue;
            }
            What::Folder => zip.add_directory(name, options)?,
            What::Link(target) => zip.add_symlink(name, target.to_string_lossy(), options)?,
        }
        desk.done(&thing.path, 1, 0);
    }
    Ok(zip.finish()?)
}

fn seconds(time: Option<SystemTime>) -> Option<u32> {
    let since = time?.duration_since(UNIX_EPOCH).ok()?;
    // Readers take it for a number with a sign.
    let seconds = i32::try_from(since.as_secs()).ok()?;
    u32::try_from(seconds).ok()
}

/// What the clock on the wall showed. A zip has no time before 1980.
fn wall(time: Option<SystemTime>) -> DateTime {
    let parse = || {
        let time = Timestamp::try_from(time?).ok()?;
        let time = TimeZone::system().to_datetime(time);
        let part = |number: i8| u8::try_from(number).ok();
        DateTime::from_date_and_time(
            u16::try_from(time.year()).ok()?,
            part(time.month())?,
            part(time.day())?,
            part(time.hour())?,
            part(time.minute())?,
            part(time.second())?,
        )
        .ok()
    };
    parse().unwrap_or_default()
}
