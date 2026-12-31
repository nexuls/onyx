//! [`look_of`]: which files Onyx shows itself, in a tab, and how.
//!
//! The first bytes decide, since a name may promise too much: there are pictures that only
//! other apps can read. Nothing is decoded here, so this needs no helper.

use std::io::Read as _;

use image::ImageFormat;
use onyx_core::{AbsPath, Category};
use onyx_fs::{category_by_name, open_file, read_entry};

use crate::decode::{START, is_drawing};
use crate::office::{self, Kind, Pages, is_named_office};
use crate::pdf::is_pdf;
use crate::program::is_named_program;
use crate::table::{TableSource, is_separated};

/// How a file can be looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// One picture.
    Picture,
    /// Pages.
    Document,
    /// Pages that another program has to make first.
    Office(Pages),
    /// Cells in rows and columns.
    Table(TableSource),
    /// A text with headings, lists and pictures. It can also be shown as pages, if
    /// `LibreOffice` makes them.
    Prose(Pages),
}

/// Whether there is a view for this file. Blocks.
#[must_use]
pub fn opens(path: &AbsPath) -> bool {
    match look_of(path) {
        // The usual app has more to show of it.
        None | Some(Look::Office(Pages::NoProgram)) => false,
        Some(
            Look::Picture
            | Look::Document
            | Look::Table(_)
            | Look::Prose(_)
            | Look::Office(Pages::Kept | Pages::ToMake),
        ) => true,
    }
}

/// The view for a file, if there is one. Blocks.
#[must_use]
pub fn look_of(path: &AbsPath) -> Option<Look> {
    let category = read_entry(&path.parent()?, &path.name()?)?.category;
    match category {
        Category::Image | Category::Document | Category::Other => {}
        Category::Folder
        | Category::Audio
        | Category::Video
        | Category::Code
        | Category::Archive => return None,
    }
    let mut start = Vec::new();
    let file = open_file(path).ok()?;
    (&file).take(START).read_to_end(&mut start).ok()?;
    if let Some(kind) = Kind::of(path, &start) {
        let pages = office::pages(path, &file);
        return Some(if kind.is_table() {
            Look::Table(TableSource::Book(pages))
        } else if kind.is_prose(&start) {
            Look::Prose(pages)
        } else {
            Look::Office(pages)
        });
    }
    if is_separated(path, &start) {
        return Some(Look::Table(TableSource::Text));
    }
    if category != Category::Document {
        let is_picture = match image::guess_format(&start) {
            Ok(format) => ImageFormat::reading_enabled(&format),
            // Web pages have drawings in them as well, and any archive may be compressed.
            Err(_) => category == Category::Image && is_drawing(&start),
        };
        if is_picture {
            return Some(Look::Picture);
        }
    }
    // Texts may speak of PDFs in their first lines.
    let is_document = start.starts_with(b"%PDF-") || (is_named_pdf(path) && is_pdf(&start));
    (is_document && category != Category::Image).then_some(Look::Document)
}

/// What the name of a file promises.
#[must_use]
pub fn seems(path: &AbsPath) -> Category {
    path.name()
        .map_or(Category::Folder, |name| category_by_name(&name))
}

/// Whether a file with this name may have a small picture. Cheap enough for every frame.
#[must_use]
pub fn has_thumbnail(path: &AbsPath) -> bool {
    seems(path) == Category::Image
        || is_named_pdf(path)
        || is_named_office(path)
        || is_named_program(path)
}

/// Whether a file with this name may bring an icon of its own, as programs do.
#[must_use]
pub fn has_icon(path: &AbsPath) -> bool {
    is_named_program(path)
}

fn is_named_pdf(path: &AbsPath) -> bool {
    let ending = path.as_path().extension();
    ending.is_some_and(|ending| ending.eq_ignore_ascii_case("pdf"))
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn only_names_of_pictures_and_documents_promise_a_small_picture() {
        for (name, wanted) in [
            ("a.jpg", true),
            ("a.Pdf", true),
            ("a.PPTX", true),
            ("a.md", false),
            ("a.AppImage", true),
            ("a.exe", true),
            ("pdf", false),
        ] {
            let path = AbsPath::parse(std::env::temp_dir().join(name)).unwrap();
            assert_eq!(has_thumbnail(&path), wanted, "{name}");
        }
    }

    #[test]
    fn the_content_decides() {
        let tree = Tree::new(&["folder.png/"]);
        let png = "\u{89}PNG";
        for (name, content, wanted) in [
            ("photo.gif", "GIF89a", true),
            ("photo", "GIF89a", true),
            ("drawing.svg", "<?xml?><svg/>", true),
            ("page", "<html><svg/></html>", false),
            ("page.html", "<svg/>", false),
            ("song.mp3", "GIF89a", false),
            ("photo.heic", "....ftypheic", false),
            ("empty.png", "", false),
            ("wrong.png", png, false),
            ("paper.PDF", "\n%PDF-1.7", true),
            ("paper", "%PDF-1.7", true),
            ("list.csv", "a,b", true),
            ("empty.csv", "", false),
            ("about.md", "It begins with %PDF-1.7", false),
            ("paper.png", "%PDF-1.7", false),
        ] {
            tree.write(name, content);
            let path = AbsPath::parse(tree.at(name)).unwrap();
            assert_eq!(opens(&path), wanted, "{name}");
        }
        for name in ["folder.png", "missing.png"] {
            assert!(!opens(&AbsPath::parse(tree.at(name)).unwrap()));
        }
    }
}
