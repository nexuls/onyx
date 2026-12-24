//! The clipboard of Wayland, over a connection of its own.
//!
//! This needs a compositor with the `data-control` protocol, as KDE, niri, Sway
//! and Hyprland have it. Elsewhere it reports an error, and files can only be
//! pasted inside Onyx.

use std::io::Read as _;

use wl_clipboard_rs::copy::{self, MimeSource, Options, Source};
use wl_clipboard_rs::paste::{self, Seat};

use super::format::{self, GNOME, KDE, TEXT, URIS};
use super::{ClipboardError, FileClip};

/// Another app can send anything. A million paths fit into this.
const LIMIT: u64 = 64 << 20;

pub(super) fn is_used() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|display| !display.is_empty())
}

pub(super) fn write(clip: &FileClip) -> Result<(), ClipboardError> {
    let offers = [
        (URIS, format::uris(clip)),
        (GNOME, format::gnome(clip)),
        (KDE, format::kde(clip)),
        (TEXT, format::text(clip)),
    ];
    let offers = offers.map(|(mime, content)| MimeSource {
        source: Source::Bytes(content.into_bytes().into()),
        mime_type: copy::MimeType::Specific(mime.to_owned()),
    });
    // Our own thread hands out the content until something else is copied.
    let copied = Options::new().copy_multi(offers.into());
    copied.map_err(|error| ClipboardError(error.to_string()))
}

pub(super) fn read() -> Result<Option<FileClip>, ClipboardError> {
    if let Some(text) = content(GNOME)?
        && let Some(clip) = format::parse_gnome(&text)
    {
        return Ok(Some(clip));
    }
    let Some(uris) = content(URIS)? else {
        return Ok(None);
    };
    Ok(format::parse_uris(&uris, content(KDE)?.as_deref()))
}

pub(super) fn clear() {
    if let Err(error) = copy::clear(copy::ClipboardType::Regular, copy::Seat::All) {
        log::warn!("the clipboard could not be cleared: {error}");
    }
}

/// The content in one form, or `None` when it is not offered.
fn content(mime: &str) -> Result<Option<String>, ClipboardError> {
    let offered = paste::get_contents(
        paste::ClipboardType::Regular,
        Seat::Unspecified,
        paste::MimeType::Specific(mime),
    );
    let pipe = match offered {
        Ok((pipe, _)) => pipe,
        Err(paste::Error::NoSeats | paste::Error::ClipboardEmpty | paste::Error::NoMimeType) => {
            return Ok(None);
        }
        Err(error) => return Err(ClipboardError(error.to_string())),
    };
    let mut bytes = Vec::new();
    let read = pipe.take(LIMIT).read_to_end(&mut bytes);
    read.map_err(|error| ClipboardError(error.to_string()))?;
    Ok(String::from_utf8(bytes).ok())
}
