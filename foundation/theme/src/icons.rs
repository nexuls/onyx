//! Which icon stands for which file.
//!
//! The names come from the freedesktop icon naming specification, which every
//! icon pack for Linux follows.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use onyx_core::{Category, FileTypes};

/// The icon files a pack offers. What it lacks uses the built-in icon, so the
/// default, which has none, stands for the icons that come with Onyx.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackIcons {
    categories: [Option<Arc<Path>>; Category::ALL.len()],
    /// Guesses the type of a file, which is the key to `types`.
    names: Arc<FileTypes>,
    /// Only types that have an icon of their own.
    types: HashMap<Box<str>, Arc<Path>>,
}

impl PackIcons {
    /// Looks up a file for every category.
    pub fn find(mut find: impl FnMut(Category) -> Option<PathBuf>) -> Self {
        Self {
            categories: Category::ALL.map(|category| find(category).map(Arc::from)),
            ..Self::default()
        }
    }

    /// Looks up a file for every type as well, so that a spreadsheet and a letter
    /// look different.
    #[must_use]
    pub fn with_types(
        mut self,
        names: Arc<FileTypes>,
        find: impl Fn(&str) -> Option<PathBuf>,
    ) -> Self {
        let types = names.all().into_iter();
        let files = types.filter_map(|kind| Some((kind.into(), find(kind)?.into())));
        self.types = files.collect();
        self.names = names;
        self
    }

    /// The icon file of a category.
    #[must_use]
    pub fn get(&self, category: Category) -> Option<&Arc<Path>> {
        // `Category::ALL` lists the variants in order, so the position matches.
        self.categories[category as usize].as_ref()
    }

    /// The icon file for a file with this name, or for its category when the type
    /// has none. Quick enough to be called for each row that is drawn.
    #[must_use]
    pub fn of_file(&self, category: Category, name: &str) -> Option<&Arc<Path>> {
        // A folder may be named like a file.
        let special = (category != Category::Folder && !self.types.is_empty())
            .then(|| self.types.get(self.likeliest(category, name)?))
            .flatten();
        special.or_else(|| self.get(category))
    }

    /// Where a name leaves several types open, ours decides. Otherwise a program
    /// that ends in `.ts` could look like a film.
    fn likeliest(&self, category: Category, name: &str) -> Option<&str> {
        let fits = |kind: &&str| match kind.split('/').next() {
            Some("image") => category == Category::Image,
            Some("audio") => category == Category::Audio,
            Some("video") => category == Category::Video,
            _ => true,
        };
        let mut types = self.names.of(name);
        types.find(fits).or_else(|| self.names.of(name).next())
    }

    /// Whether the pack has no icon we can use, as cursor themes do not.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.categories.iter().all(Option::is_none)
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
        let icons = PackIcons::find(|category| Some(icon_names(category)[0].into()));
        for category in Category::ALL {
            assert_eq!(
                icons.get(category).map(AsRef::as_ref),
                Some(Path::new(icon_names(category)[0]))
            );
        }
        assert!(!icons.is_empty());
        assert!(PackIcons::default().is_empty());
    }

    #[test]
    fn a_type_has_its_own_icon_or_that_of_its_category() {
        let mut names = FileTypes::default();
        names.read("50:text/csv:*.csv\n50:video/mp2t:*.ts\n50:text/x-code:*.ts\n50:a/b:*.b\n");
        let icons = PackIcons::find(|category| Some(format!("{category:?}").into()));
        let icons = icons.with_types(Arc::new(names), |kind| (kind != "a/b").then(|| kind.into()));
        for (category, name, wanted) in [
            (Category::Document, "table.csv", "text/csv"),
            (Category::Folder, "table.csv", "Folder"),
            (Category::Code, "app.ts", "text/x-code"),
            (Category::Video, "film.ts", "video/mp2t"),
            (Category::Other, "x.b", "Other"),
            (Category::Other, "x", "Other"),
        ] {
            let icon = icons.of_file(category, name).map(AsRef::as_ref);
            assert_eq!(icon, Some(Path::new(wanted)), "{name}");
        }
    }
}
