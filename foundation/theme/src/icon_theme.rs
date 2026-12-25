//! The `index.theme` file of an icon pack.
//!
//! This follows the freedesktop icon theme specification. A pack lists folders,
//! each made for one size or a range of sizes. A lookup tries the folder closest
//! to the wanted size first, then the packs it inherits from.

use std::path::{Component, Path};

use crate::ini::Sections;

/// The parts of `index.theme` that a lookup needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconTheme {
    /// The name shown to people.
    pub title: String,
    /// Packs to search when this one has no icon, in order.
    pub inherits: Vec<String>,
    /// Packs that are not meant to be offered for choosing.
    pub hidden: bool,
    folders: Vec<Folder>,
}

/// What the icons of a folder are for, as far as Onyx asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    /// Types of files.
    FileTypes,
    /// Installed apps.
    Apps,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Folder {
    path: String,
    /// The smallest and largest size the icons are meant for, in pixels.
    sizes: (u32, u32),
    holds: Option<Holds>,
}

impl IconTheme {
    /// Reads `index.theme`, or returns `None` when it is not an icon theme.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let ini = Sections::read(text);
        let main = |key| ini.get("Icon Theme", key);
        let list = |key| {
            let text: &str = main(key).unwrap_or_default();
            // Some packs quote the list, against the specification.
            text.trim_matches('"')
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
        };
        let folders = list("Directories")
            .chain(list("ScaledDirectories"))
            .filter(|path| stays_inside(path))
            .filter_map(|path| Folder::parse(path, &ini))
            .collect();
        Some(Self {
            title: main("Name")?.to_owned(),
            inherits: list("Inherits")
                .filter(|name| stays_inside(name))
                .map(Into::into)
                .collect(),
            hidden: main("Hidden").is_some_and(|value| value.eq_ignore_ascii_case("true")),
            folders,
        })
    }

    /// Whether the pack has icons at all. Cursor themes use the same file but
    /// list no folders.
    #[must_use]
    pub fn has_icons(&self) -> bool {
        !self.folders.is_empty()
    }

    /// The folders of the pack, the best for a size in pixels first.
    #[must_use]
    pub fn folders_for(&self, size: u32) -> Vec<&str> {
        self.sorted_for(size, |_| true)
    }

    /// Those of [`folders_for`](Self::folders_for) that hold icons of one kind.
    #[must_use]
    pub fn folders_with(&self, icons: Holds, size: u32) -> Vec<&str> {
        self.sorted_for(size, |folder| folder.holds == Some(icons))
    }

    fn sorted_for(&self, size: u32, wanted: impl Fn(&Folder) -> bool) -> Vec<&str> {
        let mut folders: Vec<_> = self.folders.iter().filter(|f| wanted(f)).collect();
        // The sort is stable, so equally good folders keep the pack's order.
        folders.sort_by_key(|folder| {
            let (min, max) = folder.sizes;
            // Shrinking an icon looks better than enlarging it.
            if size > max {
                (size - max) * 2
            } else {
                min.saturating_sub(size)
            }
        });
        folders
            .into_iter()
            .map(|folder| folder.path.as_str())
            .collect()
    }
}

impl Folder {
    fn parse(path: &str, ini: &Sections<'_>) -> Option<Self> {
        let number = |key| {
            ini.get(path, key)
                .and_then(|value| value.parse::<u32>().ok())
        };
        let size = number("Size")?;
        let scale = number("Scale").unwrap_or(1);
        let (min, max) = match ini.get(path, "Type").unwrap_or("Threshold") {
            "Scalable" => (
                number("MinSize").unwrap_or(size),
                number("MaxSize").unwrap_or(size),
            ),
            "Fixed" => (size, size),
            _ => {
                let threshold = number("Threshold").unwrap_or(2);
                (
                    size.saturating_sub(threshold),
                    size.saturating_add(threshold),
                )
            }
        };
        let sizes = (min.saturating_mul(scale), max.saturating_mul(scale));
        Some(Self {
            path: path.to_owned(),
            sizes,
            holds: match ini.get(path, "Context").map(str::to_lowercase).as_deref() {
                Some("mimetypes") => Some(Holds::FileTypes),
                Some("applications") => Some(Holds::Apps),
                _ => None,
            },
        })
    }
}

/// Packs are downloaded from the internet, so their paths are not trusted.
fn stays_inside(path: &str) -> bool {
    Path::new(path)
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = "\
[Icon Theme]
Name=Pebble
Inherits=\"breeze, hicolor\"
Directories=16x16/places,48x48/places,scalable/places,../../secret,missing

[16x16/places]
Size=16
Type=Fixed
[48x48/places]
Size=48
Type=Fixed
[scalable/places]
Context=MimeTypes
Size=64
MinSize=56
MaxSize=512
Type=Scalable
[../../secret]
Size=48
";

    #[test]
    fn the_closest_size_comes_first() {
        let theme = IconTheme::parse(INDEX).unwrap();
        assert_eq!(theme.folders_for(16)[0], "16x16/places");
        assert_eq!(theme.folders_for(48)[0], "48x48/places");
        assert_eq!(theme.folders_for(200)[0], "scalable/places");
        // Between two sizes, the larger one is shrunk.
        assert_eq!(theme.folders_for(32)[0], "48x48/places");
        assert_eq!(
            theme.folders_with(Holds::FileTypes, 48),
            ["scalable/places"]
        );
    }

    #[test]
    fn folders_outside_the_pack_are_dropped() {
        let theme = IconTheme::parse(INDEX).unwrap();
        assert!(!theme.folders_for(48).contains(&"../../secret"));
        assert_eq!(theme.folders_for(48).len(), 3);
    }

    #[test]
    fn inherited_packs_are_listed_in_order() {
        assert_eq!(
            IconTheme::parse(INDEX).unwrap().inherits,
            ["breeze", "hicolor"]
        );
    }

    #[test]
    fn cursor_themes_have_no_icons() {
        let theme = IconTheme::parse("[Icon Theme]\nName=Cursors\n").unwrap();
        assert!(!theme.has_icons());
        assert_eq!(IconTheme::parse("[Desktop Entry]\nName=App\n"), None);
    }
}
