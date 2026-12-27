//! Reads PDFs with `hayro`, see decision 0014. All of it runs in the helper only, as the
//! files may be broken or hostile.
//!
//! Lengths are in points, as in the file, from the upper left corner of a page that is
//! turned and cut as the file says.

use std::fs::File;
use std::io::{Read as _, Seek as _};

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_interpret::TransformExt as _;
use hayro::hayro_syntax::page::Page;
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro::kurbo::Affine;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};
use hayro::{RenderCache, RenderSettings, render_into};

use crate::document::{Contents, PageSize, Words};
use crate::picture::{Decoded, Picture, Side, Size, Unreadable};
use crate::wire::{DocumentKey, PagePart};

mod letters;
mod links;
mod outline;
#[cfg(test)]
pub(crate) mod tests;

/// The whole file is held in memory, beside the pictures in it.
const LARGEST: u64 = 512 << 20;
/// Mail and other things may stand before the beginning.
const START: usize = 1024;
/// More than anybody can use, and no danger to the numbers.
const CLOSEST: f32 = 100.0;

pub(crate) fn is_pdf(start: &[u8]) -> bool {
    let start = &start[..start.len().min(START)];
    start.windows(5).any(|five| five == b"%PDF-")
}

/// The document that was asked for last. Most questions are about the same one.
#[derive(Default)]
pub(crate) struct Desk(Option<(DocumentKey, Pdf)>);

impl Desk {
    /// Opens a document, unless it is still open.
    pub(crate) fn open(&mut self, file: File, key: DocumentKey) -> Result<&Pdf, Unreadable> {
        if self.0.as_ref().is_none_or(|(open, _)| *open != key) {
            // Two of them could be too much.
            self.0 = None;
            let pdf = open(file, &key.password)?;
            self.0 = Some((key, pdf));
        }
        let (_, pdf) = self.0.as_ref().ok_or(Unreadable::Broken)?;
        Ok(pdf)
    }
}

fn open(mut file: File, password: &str) -> Result<Pdf, Unreadable> {
    let mut bytes = Vec::new();
    file.rewind().map_err(|_| Unreadable::Broken)?;
    let read = file.take(LARGEST + 1).read_to_end(&mut bytes);
    read.map_err(|_| Unreadable::Broken)?;
    if bytes.len() as u64 > LARGEST {
        return Err(Unreadable::TooLarge);
    }
    if !is_pdf(&bytes) {
        return Err(Unreadable::Unknown);
    }
    let pdf = Pdf::new_with_password(bytes, password).map_err(|error| match error {
        LoadPdfError::Decryption(DecryptionError::PasswordProtected) => Unreadable::Locked,
        LoadPdfError::Decryption(
            DecryptionError::InvalidEncryption | DecryptionError::UnsupportedAlgorithm,
        )
        | LoadPdfError::Invalid => Unreadable::Broken,
    })?;
    if pdf.pages().is_empty() {
        return Err(Unreadable::Broken);
    }
    Ok(pdf)
}

pub(crate) fn contents(pdf: &Pdf) -> Contents {
    let pages = pdf.pages().iter().map(|page| {
        let (width, height) = page.render_dimensions();
        PageSize { width, height }
    });
    Contents {
        pages: pages.collect(),
        outline: outline::read(pdf),
    }
}

pub(crate) fn words(pdf: &Pdf, page: usize) -> Result<Words, Unreadable> {
    let sheet = pdf.pages().get(page).ok_or(Unreadable::Broken)?;
    let mut words = letters::read(sheet);
    words.links = links::read(pdf, sheet);
    Ok(words)
}

/// Draws a part of a page.
pub(crate) fn draw(pdf: &Pdf, page: usize, part: PagePart) -> Result<Decoded, Unreadable> {
    let sheet = pdf.pages().get(page).ok_or(Unreadable::Broken)?;
    let (width, height) = (part.width, part.height);
    let most = Side::LARGEST.get();
    let is_fine = part.scale > 0.0 && part.scale <= CLOSEST;
    if !is_fine || width.max(height) > most || width.min(height) == 0 {
        return Err(Unreadable::TooLarge);
    }
    let away = Affine::translate((-f64::from(part.left), -f64::from(part.top)));
    let picture = paint(
        sheet,
        width,
        height,
        away * Affine::scale(part.scale.into()),
    )?;
    let original = picture.size();
    Ok(Decoded { picture, original })
}

/// The first page of a file, as its picture.
pub(crate) fn cover(file: File, side: Side) -> Result<Decoded, Unreadable> {
    let pdf = open(file, "")?;
    let sheet = pdf.pages().first().ok_or(Unreadable::Broken)?;
    let (width, height) = sheet.render_dimensions();
    let scale = f32::from(side.get()) / width.max(height);
    let [across, down] = [width, height].map(|it| whole(it * scale).min(side.get()));
    let picture = paint(sheet, across, down, Affine::scale(scale.into()))?;
    let original = Size {
        width: whole(width).into(),
        height: whole(height).into(),
    };
    Ok(Decoded { picture, original })
}

/// Pixels for a length, at least one.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "too large and strange numbers stop at the ends"
)]
fn whole(length: f32) -> u16 {
    (length.round() as u16).max(1)
}

fn paint(page: &Page<'_>, width: u16, height: u16, seen: Affine) -> Result<Picture, Unreadable> {
    let mut paper = RenderContext::new(width, height);
    let seen = seen * page.initial_transform(true).to_kurbo();
    let (settings, look) = (InterpreterSettings::default(), RenderSettings::default());
    render_into(
        page,
        &RenderCache::new(),
        &settings,
        &look,
        &mut paper,
        seen,
    );
    paper.flush();
    let mut pixels = Pixmap::new(width, height);
    let how = RasterizerSettings {
        // Paper is white, also where the interface is dark.
        target_init: TargetInit::Clear(WHITE),
        ..RasterizerSettings::default()
    };
    paper.render_with(&mut pixels, &mut Resources::default(), how);
    // Nothing shines through, so the colours are as they are. Blue has to come first.
    let bytes = pixels.data_as_u8_slice().as_chunks::<4>().0.iter();
    let bytes = bytes.flat_map(|&[red, green, blue, _]| [blue, green, red, 255]);
    let size = Size {
        width: width.into(),
        height: height.into(),
    };
    Picture::new(size, bytes.collect()).ok_or(Unreadable::Broken)
}
