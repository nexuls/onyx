//! Reads tar in all its packings, and single files that were packed.

use std::io::{self, BufRead, BufReader, Read};

use bzip2::bufread::MultiBzDecoder;
use flate2::bufread::MultiGzDecoder;
use lzma_rust2::XzReader;
use tar::{Archive, EntryType};

use super::teller::{Counted, Teller};
use super::{DICTIONARY, trouble_of};
use crate::entry::Stamp;
use crate::format::{BLOCK, is_tar};
use crate::wire::{Meta, Request, What};
use crate::{Format, Packing, Trouble};

const BUFFER: usize = 256 << 10;

pub(super) fn read(
    file: Counted<'_, '_>,
    packing: Packing,
    request: &Request,
    teller: &Teller<'_>,
) -> Result<(), Trouble> {
    let file = BufReader::with_capacity(BUFFER, file);
    let mut content = unpacked(file, packing).map_err(|error| trouble_of(&error))?;
    let mut start = Vec::new();
    let read = (&mut content).take(BLOCK as u64).read_to_end(&mut start);
    // Even a little may be a file, and the end of a damaged one comes again below.
    if let Err(error) = read
        && start.is_empty()
    {
        return Err(trouble_of(&error));
    }
    if is_tar(&start) {
        teller.head(Format::Tar(packing), None);
        let content = BufReader::with_capacity(BUFFER, start.chain(content));
        return entries(content, request, teller).map_err(|error| trouble_of(&error));
    }
    if packing == Packing::Plain {
        return Err(Trouble::Unknown);
    }
    teller.head(Format::Single(packing), None);
    let meta = Meta {
        what: What::File(None),
        modified: None,
        mode: None,
        locked: false,
    };
    teller.entry(meta, &request.alone, &[]);
    if request.content {
        let sent = teller.content(start.chain(content));
        return sent.map_err(|error| trouble_of(&error));
    }
    Ok(())
}

fn unpacked<'a>(file: impl BufRead + 'a, packing: Packing) -> io::Result<Box<dyn Read + 'a>> {
    Ok(match packing {
        Packing::Plain => Box::new(file),
        Packing::Gzip => Box::new(MultiGzDecoder::new(file)),
        Packing::Bzip2 => Box::new(MultiBzDecoder::new(file)),
        Packing::Xz => {
            let kilobytes = u32::try_from(DICTIONARY >> 10).unwrap_or(u32::MAX);
            Box::new(XzReader::new_mem_limit(file, true, kilobytes))
        }
        Packing::Zstd => {
            let mut decoder = zstd::Decoder::with_buffer(file)?;
            decoder.window_log_max(DICTIONARY.ilog2())?;
            Box::new(decoder)
        }
    })
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "there are many kinds, and few are of use"
)]
fn entries(content: impl Read, request: &Request, teller: &Teller<'_>) -> io::Result<()> {
    for entry in Archive::new(content).entries()? {
        let entry = entry?;
        let header = entry.header();
        let name = entry.path_bytes().into_owned();
        if !request.wants(&name) {
            continue;
        }
        let mut target = Vec::new();
        let what = match header.entry_type() {
            EntryType::Regular | EntryType::Continuous | EntryType::GNUSparse => {
                What::File(Some(entry.size()))
            }
            EntryType::Directory => What::Folder,
            kind @ (EntryType::Symlink | EntryType::Link) => {
                target = entry.link_name_bytes().unwrap_or_default().into_owned();
                if kind == EntryType::Link {
                    What::SameAs
                } else {
                    What::Link
                }
            }
            // It is about the entries that follow.
            EntryType::XGlobalHeader => continue,
            _ => What::Special,
        };
        let seconds = header.mtime().ok().and_then(|it| i64::try_from(it).ok());
        let meta = Meta {
            what,
            modified: seconds.map(Stamp::Exact),
            mode: header.mode().ok(),
            locked: false,
        };
        // Very old ones have no other sign for a folder.
        let is_folder = matches!(what, What::File(_)) && name.ends_with(b"/");
        let meta = if is_folder {
            let what = What::Folder;
            Meta { what, ..meta }
        } else {
            meta
        };
        teller.entry(meta, &name, &target);
        if request.content && matches!(what, What::File(_)) && !is_folder {
            teller.content(entry)?;
        }
    }
    Ok(())
}
