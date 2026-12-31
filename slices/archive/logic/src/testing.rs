//! Archives for tests, all with the same few things in them.

use std::io::{Cursor, Write as _};

use onyx_core::ByteSize;
use onyx_platform::confined::Program;
use sevenz_rust2::{ArchiveEntry, ArchiveWriter};
use zip::System;
use zip::write::SimpleFileOptions;

use crate::look::look_on;
use crate::{About, End, Entry, LeftOut, News, Packing, ReadError, Reading};

pub(crate) mod rar;

/// Longer than what goes through the pipe at once.
pub(crate) const LONG: usize = 700_000;

/// 2020-01-01 at noon, UTC.
pub(crate) const NOON: u64 = 1_577_880_000;

/// How much of a 7z a password hides.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Hidden {
    Content,
    NamesToo,
}

/// What each archive holds: path, content, mode. Folders have no content.
pub(crate) fn things() -> Vec<(&'static str, Option<Vec<u8>>, u32)> {
    let long = (0..LONG).map(|it| u8::try_from(it % 251).unwrap());
    vec![
        ("a.txt", Some(b"alpha".to_vec()), 0o644),
        ("docs/", None, 0o755),
        ("docs/größe.bin", Some(long.collect()), 0o600),
        ("docs/empty", Some(Vec::new()), 0o644),
        ("docs/run.sh", Some(b"#!/bin/sh".to_vec()), 0o755),
    ]
}

pub(crate) const LINK: (&str, &str) = ("docs/link", "../a.txt");

/// Everything that [`crate::look()`] tells.
#[derive(Debug)]
pub(crate) struct Contents {
    pub(crate) about: About,
    pub(crate) entries: Vec<Entry>,
    pub(crate) left_out: Vec<LeftOut>,
    pub(crate) end: End,
}

pub(crate) fn contents(reading: Reading) -> Result<Contents, ReadError> {
    let (mut about, mut entries, mut left_out) = (None, Vec::new(), Vec::new());
    let mut tell = |news| match news {
        News::About(it) => about = Some(it),
        News::Piece(piece) => {
            entries.extend(piece.entries);
            left_out.extend(piece.left_out);
        }
    };
    let end = look_on(reading, ByteSize::new(1), &mut tell, &|| false)?;
    Ok(Contents {
        about: about.unwrap(),
        entries,
        left_out,
        end,
    })
}

/// The test program itself: it is started with the name of a test that is otherwise ignored.
pub(crate) fn helper_program() -> Program {
    let name = "reading::tests::the_helper";
    let more = ["--ignored", "--nocapture", "--test-threads=1"];
    Program::this(&[&["--exact", name], &more[..]].concat()).unwrap()
}

pub(crate) fn zip(options: SimpleFileOptions) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    // Otherwise it says on which system the test runs, and Windows has no modes.
    let options = options.system(System::Unix);
    for (name, content, mode) in things() {
        let options = options.unix_permissions(mode);
        if let Some(content) = content {
            zip.start_file(name, options).unwrap();
            zip.write_all(&content).unwrap();
        } else {
            zip.add_directory(name, options).unwrap();
        }
    }
    zip.add_symlink(LINK.0, LINK.1, options).unwrap();
    zip.finish().unwrap().into_inner()
}

pub(crate) fn seven(password: Option<(&str, Hidden)>) -> Vec<u8> {
    use sevenz_rust2::encoder_options::AesEncoderOptions;
    use sevenz_rust2::{EncoderMethod, NtTime};

    let mut seven = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    if let Some((password, hidden)) = password {
        seven.set_encrypt_header(matches!(hidden, Hidden::NamesToo));
        let locked = AesEncoderOptions::new(password.into());
        seven.set_content_methods(vec![locked.into(), EncoderMethod::LZMA2.into()]);
    }
    let link = (LINK.0, Some(LINK.1.as_bytes().to_vec()), 0o12_0777);
    let things = things().into_iter().map(|(name, content, mode)| {
        let kind = if content.is_some() {
            0o10_0000
        } else {
            0o4_0000
        };
        (name, content, kind | mode)
    });
    for (name, content, mode) in things.chain([link]) {
        let name = name.trim_end_matches('/');
        let mut entry = match &content {
            Some(_) => ArchiveEntry::new_file(name),
            None => ArchiveEntry::new_directory(name),
        };
        entry.has_windows_attributes = true;
        entry.windows_attributes = mode << 16 | 0x8000;
        entry.has_last_modified_date = true;
        let noon = u64::from(NtTime::UNIX_EPOCH) + NOON * 10_000_000;
        entry.last_modified_date = NtTime::from(noon);
        let content = content.map(Cursor::new);
        seven.push_archive_entry(entry, content).unwrap();
    }
    seven.finish().unwrap().into_inner()
}

pub(crate) fn header(kind: tar::EntryType, size: usize, mode: u32) -> tar::Header {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(kind);
    header.set_size(size as u64);
    header.set_mode(mode);
    header.set_mtime(NOON);
    header
}

pub(crate) fn tar() -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    let mut top = header(tar::EntryType::Directory, 0, 0o755);
    tar.append_data(&mut top, "./", &[][..]).unwrap();
    for (name, content, mode) in things() {
        let kind = match &content {
            Some(_) => tar::EntryType::Regular,
            None => tar::EntryType::Directory,
        };
        let content = content.unwrap_or_default();
        let mut header = header(kind, content.len(), mode);
        tar.append_data(&mut header, name, &*content).unwrap();
    }
    let mut link = header(tar::EntryType::Symlink, 0, 0o777);
    tar.append_link(&mut link, LINK.0, LINK.1).unwrap();
    tar.into_inner().unwrap()
}

pub(crate) fn pack(content: &[u8], packing: Packing) -> Vec<u8> {
    match packing {
        Packing::Plain => content.to_vec(),
        Packing::Gzip => {
            let level = flate2::Compression::fast();
            let mut packer = flate2::write::GzEncoder::new(Vec::new(), level);
            packer.write_all(content).unwrap();
            packer.finish().unwrap()
        }
        Packing::Bzip2 => {
            let level = bzip2::Compression::fast();
            let mut packer = bzip2::write::BzEncoder::new(Vec::new(), level);
            packer.write_all(content).unwrap();
            packer.finish().unwrap()
        }
        Packing::Xz => {
            let options = lzma_rust2::XzOptions::with_preset(1);
            let mut packer = lzma_rust2::XzWriter::new(Vec::new(), options).unwrap();
            packer.write_all(content).unwrap();
            packer.finish().unwrap()
        }
        Packing::Zstd => zstd::encode_all(content, 1).unwrap(),
    }
}
