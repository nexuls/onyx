//! Finds icon packs, and the icons of categories and file types in them.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use onyx_theme::icon_theme::IconTheme;
use onyx_theme::{PackIcons, PackName, icon_names};

use super::{Folders, names, read};
use crate::file_types::TypeNames;
use crate::themes::{IconPack, ThemeError};

/// The size to look for. Packs draw their colourful icons from here up; the
/// smaller sizes are often single-colour. It also stays sharp when scaled down.
const SIZE: u32 = 48;

/// Tried in order. Vector icons stay sharp at every size.
const ENDINGS: [&str; 2] = ["svg", "png"];

/// A pack ready for lookups. One pack may be spread over several folders.
struct Pack {
    theme: IconTheme,
    folders: Vec<PathBuf>,
}

impl Pack {
    fn load(folders: &Folders, name: &str) -> Option<Self> {
        let folders: Vec<PathBuf> = folders
            .shared("icons")
            .map(|f| f.join(name))
            .filter(|f| f.is_dir())
            .collect();
        let index = folders
            .iter()
            .find_map(|folder| read(&folder.join("index.theme")))?;
        Some(Self {
            theme: IconTheme::parse(&index)?,
            folders,
        })
    }

    fn file(&self, icon: &str) -> Option<PathBuf> {
        for inner in self.theme.folders_for(SIZE) {
            for folder in &self.folders {
                for ending in ENDINGS {
                    let file = folder.join(inner).join(format!("{icon}.{ending}"));
                    if file.is_file() {
                        return Some(file);
                    }
                }
            }
        }
        None
    }
}

impl Pack {
    /// The icons of file types by name. A pack has many hundreds, and asking for
    /// each in every folder would take far longer than reading the folders.
    fn type_icons(&self) -> HashMap<String, PathBuf> {
        let mut icons = HashMap::new();
        for inner in self.theme.file_type_folders_for(SIZE) {
            for folder in self.folders.iter().map(|folder| folder.join(inner)) {
                let names = names(&folder);
                for ending in ENDINGS {
                    let icon_file = |name: &String| {
                        let (icon, end) = name.rsplit_once('.')?;
                        (end == ending).then(|| (icon.to_owned(), folder.join(name)))
                    };
                    for (icon, file) in names.iter().filter_map(icon_file) {
                        // The first folder is the best.
                        icons.entry(icon).or_insert(file);
                    }
                }
            }
        }
        icons
    }
}

/// Every pack with icons, sorted by title.
pub(super) fn packs(folders: &Folders) -> Vec<IconPack> {
    let mut found: Vec<String> = folders.shared("icons").flat_map(|f| names(&f)).collect();
    found.sort();
    found.dedup();
    let packs = found.into_iter().filter_map(|name| {
        let theme = Pack::load(folders, &name)?.theme;
        // Checked before looking for files: most entries here are cursor themes.
        if theme.hidden || !theme.has_icons() {
            return None;
        }
        Some(IconPack {
            title: theme.title,
            icons: find(folders, &name).ok()?,
            name: name.parse().ok()?,
        })
    });
    let mut packs: Vec<IconPack> = packs.collect();
    packs.sort_by_cached_key(|pack| (pack.title.to_lowercase(), pack.name.clone()));
    packs
}

/// The icon file of every category, from the pack or one it inherits from.
pub(super) fn find(folders: &Folders, name: &str) -> Result<PackIcons, ThemeError> {
    let packs = family(folders, name);
    if packs.is_empty() {
        return Err(ThemeError::NotFound);
    }
    let icons = PackIcons::find(|category| {
        // The best name wins, even if only an inherited pack has it.
        icon_names(category)
            .iter()
            .find_map(|icon| packs.iter().find_map(|pack| pack.file(icon)))
    });
    if icons.is_empty() {
        Err(ThemeError::Unusable)
    } else {
        Ok(icons)
    }
}

/// The same with an icon for each type of file, where there is one.
pub(super) fn find_all(folders: &Folders, name: &str) -> Result<PackIcons, ThemeError> {
    let icons = find(folders, name)?;
    let types = TypeNames::read(&folders.data);
    let packs: Vec<_> = family(folders, name).iter().map(Pack::type_icons).collect();
    let file = |kind: &str| {
        let names = types.icons(kind);
        // The nearest pack wins, so that a folder does not mix the styles of two.
        let mut files = packs.iter().flat_map(|pack| {
            let names = names.iter();
            names.filter_map(|name| pack.get(name.as_ref()))
        });
        files.next().cloned()
    };
    Ok(icons.with_types(types.of_files.clone(), file))
}

/// The pack and everything it inherits from, nearest first, each only once.
fn family(folders: &Folders, name: &str) -> Vec<Pack> {
    let mut seen = HashSet::new();
    let mut names = std::collections::VecDeque::from([name.to_owned()]);
    let mut family = Vec::new();
    while let Some(name) = names.pop_front() {
        // `Inherits` is text from a file, so it must not lead out of the folder.
        // The specification keeps `hicolor` as the last resort. It holds icons
        // of apps, not of file types, so searching it here would find nothing.
        if name == "hicolor" || !seen.insert(name.clone()) || name.parse::<PackName>().is_err() {
            continue;
        }
        if let Some(pack) = Pack::load(folders, &name) {
            names.extend(pack.theme.inherits.iter().cloned());
            family.push(pack);
        }
    }
    family
}
