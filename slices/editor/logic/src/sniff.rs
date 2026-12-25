//! Decides whether a file is opened as text when nobody said how to open it.
//!
//! Names alone do not tell: `Makefile` has no ending, and `.ts` is a program or a
//! film. So the start of the file is read. Names matter only for files that are
//! text to a computer but not to people, such as a drawing in SVG.

use std::fs::File;
use std::io::Read as _;

use onyx_core::{AbsPath, Category};
use onyx_fs::read_entry;

use crate::Form;
use crate::document::MOST;

/// Enough to meet a character that no text has, in any other kind of file.
const START: u64 = 16 << 10;

/// Documents that may be written in letters only, and still need a viewer.
const DOCUMENTS: [&[u8]; 3] = [b"%PDF-", b"%!PS", b"{\\rtf"];

/// Whether the editor is the right place for a file. Anything that cannot be read
/// is not. Blocks.
#[must_use]
pub fn opens_as_text(path: &AbsPath) -> bool {
    let (Some(folder), Some(name)) = (path.parent(), path.name()) else {
        return false;
    };
    let Some(entry) = read_entry(&folder, &name) else {
        return false;
    };
    // Only ordinary files have a size. Reading from a pipe might never end.
    let fits = entry.kind.size().is_some_and(|size| size.bytes() <= MOST);
    let written = match entry.category {
        Category::Document | Category::Code | Category::Other => true,
        Category::Folder
        | Category::Image
        | Category::Audio
        | Category::Video
        | Category::Archive => false,
    };
    fits && written && starts_as_text(path)
}

fn starts_as_text(path: &AbsPath) -> bool {
    let mut start = Vec::new();
    let read = File::open(path.as_path()).and_then(|file| file.take(START).read_to_end(&mut start));
    let is_document = DOCUMENTS.iter().any(|mark| start.starts_with(mark));
    // An even length, so that no pair of UTF-16 is cut. Half a character of UTF-8
    // at the end does no harm, since it is read as another encoding then.
    read.is_ok() && !is_document && Form::read(&start).is_ok()
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn what_people_write_opens_as_text() {
        let long = "ä".repeat(20_000);
        let tree = Tree::new(&["folder/"]);
        for (name, content, wanted) in [
            ("notes.md", "# Notes", true),
            ("Makefile", "all:\n\tcargo build\n", true),
            ("empty", "", true),
            ("app.ts", "let a = 1;", true),
            // The start ends in the middle of a character.
            ("long.txt", &*format!("a{long}"), true),
            ("film.ts", "G@\0\x11", false),
            ("drawing.svg", "<svg/>", false),
            ("paper.pdf", "%PDF-1.7 only letters", false),
            ("letter.docx", "PK\x03\x04", false),
        ] {
            tree.write(name, content);
            let path = AbsPath::parse(tree.at(name)).unwrap();
            assert_eq!(opens_as_text(&path), wanted, "{name}");
        }
        for name in ["folder", "missing"] {
            let path = AbsPath::parse(tree.at(name)).unwrap();
            assert!(!opens_as_text(&path), "{name}");
        }
    }
}
