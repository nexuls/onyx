//! [`opens`]: which files Onyx shows itself, in a tab.
//!
//! The first bytes decide, since a name may promise too much: there are pictures that only
//! other apps can read. Nothing is decoded here, so this needs no helper.

use std::io::Read as _;

use image::ImageFormat;
use onyx_core::{AbsPath, Category};
use onyx_fs::{open_file, read_entry};

use crate::decode::{START, is_drawing};

/// Whether there is a view for this file. Blocks.
#[must_use]
pub fn opens(path: &AbsPath) -> bool {
    let (Some(folder), Some(name)) = (path.parent(), path.name()) else {
        return false;
    };
    let category = read_entry(&folder, &name).map(|entry| entry.category);
    let is_named = match category {
        Some(Category::Image) => true,
        // Without an ending, only the content tells.
        Some(Category::Other) => false,
        Some(
            Category::Folder
            | Category::Audio
            | Category::Video
            | Category::Document
            | Category::Code
            | Category::Archive,
        )
        | None => return false,
    };
    let mut start = Vec::new();
    let read = open_file(path).map(|file| file.take(START).read_to_end(&mut start));
    if !matches!(read, Ok(Ok(_))) {
        return false;
    }
    match image::guess_format(&start) {
        Ok(format) => ImageFormat::reading_enabled(&format),
        // Web pages have drawings in them as well, and any archive may be compressed.
        Err(_) => is_named && is_drawing(&start),
    }
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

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
