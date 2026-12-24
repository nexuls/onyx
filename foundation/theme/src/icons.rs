//! Which icon stands for which category.
//!
//! The names come from the freedesktop icon naming specification, which every
//! icon pack for Linux follows.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use onyx_core::Category;

/// The icon files a pack offers. A category it lacks uses the built-in icon, so
/// the default, which has none, stands for the icons that come with Onyx.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CategoryIcons([Option<Arc<Path>>; Category::ALL.len()]);

impl CategoryIcons {
    /// Looks up a file for every category.
    pub fn find(mut find: impl FnMut(Category) -> Option<PathBuf>) -> Self {
        Self(Category::ALL.map(|category| find(category).map(Arc::from)))
    }

    /// The icon file of a category.
    #[must_use]
    pub fn get(&self, category: Category) -> Option<&Arc<Path>> {
        // `Category::ALL` lists the variants in order, so the position matches.
        self.0[category as usize].as_ref()
    }

    /// Whether the pack has no icon we can use, as cursor themes do not.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }
}

/// The names to try for a category, best first.
#[must_use]
pub const fn icon_names(category: Category) -> &'static [&'static str] {
    match category {
        Category::Folder => &["folder", "inode-directory"],
        Category::Image => &["image-x-generic", "image-png"],
        Category::Audio => &["audio-x-generic", "audio-mpeg"],
        Category::Video => &["video-x-generic", "video-mp4"],
        Category::Document => &["x-office-document", "text-x-generic", "text-plain"],
        Category::Code => &[
            "text-x-script",
            "text-x-source",
            "application-x-shellscript",
        ],
        Category::Archive => &[
            "package-x-generic",
            "application-x-archive",
            "application-zip",
        ],
        Category::Other => &["unknown", "application-octet-stream", "text-x-generic"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_category_finds_its_own_file() {
        let icons = CategoryIcons::find(|category| Some(icon_names(category)[0].into()));
        for category in Category::ALL {
            assert_eq!(
                icons.get(category).map(AsRef::as_ref),
                Some(Path::new(icon_names(category)[0]))
            );
        }
        assert!(!icons.is_empty());
        assert!(CategoryIcons::default().is_empty());
    }
}
