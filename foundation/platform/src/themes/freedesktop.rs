//! Themes on Linux and the BSDs: GTK, KDE, qt5ct, qt6ct and icon packs.
//!
//! No single setting covers all desktops. Plasma keeps its colours in
//! `kdeglobals`. Everything else is treated as a GTK desktop: the theme named in
//! the settings, with the user's own `gtk.css` on top. Tools that colour the
//! desktop after the wallpaper write exactly that file.

use std::io::Read as _;
use std::path::{Path, PathBuf};

use onyx_theme::{Appearance, PackIcons, PackName, SystemColors, ThemeId, ThemeKind, gtk, kde, qt};

use super::{IconPack, InstalledTheme, ThemeError, ThemeService};

mod desktop;
mod icons;
mod style_sheet;
#[cfg(test)]
mod tests;

use desktop::Desktop;
pub(crate) use icons::AppIcons;

/// Larger files are not theme files, and reading them would waste memory.
const MAX_FILE_SIZE: u64 = 4 * 1024 * 1024;

/// Reads themes from the folders of one user.
pub(crate) struct Themes {
    folders: Folders,
    desktop: Desktop,
}

/// Where to look. Folders of the user come before those of the system.
pub(crate) struct Folders {
    pub(crate) config: Option<PathBuf>,
    pub(crate) home: Option<PathBuf>,
    pub(crate) data: Vec<PathBuf>,
}

impl Folders {
    /// `~/.themes` or `~/.icons`, then the same without a dot in each data
    /// folder.
    fn shared<'a>(&'a self, name: &'a str) -> impl Iterator<Item = PathBuf> + 'a {
        let old = self
            .home
            .iter()
            .map(move |home| home.join(format!(".{name}")));
        old.chain(self.data.iter().map(move |data| data.join(name)))
    }

    fn config_file(&self, file: &str) -> Option<String> {
        read(&self.config.as_ref()?.join(file))
    }

    /// The folders that hold the themes of a kind.
    fn themes(&self, kind: ThemeKind) -> Vec<PathBuf> {
        let tools = ["qt6ct/colors", "qt5ct/colors"];
        match kind {
            ThemeKind::Gtk => self.shared("themes").collect(),
            ThemeKind::Kde => self
                .data
                .iter()
                .map(|data| data.join("color-schemes"))
                .collect(),
            ThemeKind::Qt => {
                let own = self.config.iter().chain(&self.data);
                own.flat_map(|folder| tools.map(|tool| folder.join(tool)))
                    .collect()
            }
        }
    }
}

impl Themes {
    pub(crate) fn from_env() -> Self {
        Self {
            folders: Folders::from_env(),
            desktop: Desktop::from_env(),
        }
    }

    /// The icons of apps in the pack of the desktop.
    pub(crate) fn app_icons(&self) -> AppIcons {
        let pack = self.desktop.icon_theme(&self.folders);
        AppIcons::new(&self.folders, pack.as_deref())
    }

    /// The text of a theme and the colours in it.
    fn load(&self, id: &ThemeId) -> Result<(String, SystemColors), ThemeError> {
        let name = id.name();
        let folders = self.folders.themes(id.kind());
        let first = |file: String| folders.iter().find_map(|folder| read(&folder.join(&file)));
        let (text, colors) = match id.kind() {
            ThemeKind::Gtk => {
                let folder = folders
                    .iter()
                    .map(|folder| folder.join(name))
                    .find(|f| f.is_dir());
                let folder = folder.ok_or(ThemeError::NotFound)?;
                return style_sheet::of_theme(&folder, None)
                    .into_iter()
                    .find_map(|css| gtk::parse(&css).map(|colors| (css, colors)))
                    .ok_or(ThemeError::Unusable);
            }
            ThemeKind::Kde => {
                let text = first(format!("{name}.colors")).ok_or(ThemeError::NotFound)?;
                let colors = kde::parse(&text);
                (text, colors)
            }
            ThemeKind::Qt => {
                let text = first(format!("{name}.conf")).ok_or(ThemeError::NotFound)?;
                let colors = qt::parse(&text);
                (text, colors)
            }
        };
        colors
            .map(|colors| (text, colors))
            .ok_or(ThemeError::Unusable)
    }

    fn installed(&self, kind: ThemeKind) -> Vec<InstalledTheme> {
        let ending = match kind {
            ThemeKind::Gtk => "",
            ThemeKind::Kde => ".colors",
            ThemeKind::Qt => ".conf",
        };
        let mut names: Vec<String> = self
            .folders
            .themes(kind)
            .iter()
            .flat_map(|folder| names(folder))
            .filter_map(|name| name.strip_suffix(ending).map(ToOwned::to_owned))
            .collect();
        names.sort();
        names.dedup();
        // Loading each one is the only way to leave out themes without colours.
        let themes = names.into_iter().filter_map(|name| {
            let id = ThemeId::new(kind, &name).ok()?;
            let (text, colors) = self.load(&id).ok()?;
            let title = if kind == ThemeKind::Kde {
                kde::title(&text)
            } else {
                None
            };
            Some(InstalledTheme {
                title: title.unwrap_or(&name).to_owned(),
                id,
                colors,
            })
        });
        themes.collect()
    }
}

impl ThemeService for Themes {
    fn themes(&self) -> Vec<InstalledTheme> {
        let kinds = [ThemeKind::Gtk, ThemeKind::Kde, ThemeKind::Qt];
        let mut themes: Vec<_> = kinds
            .into_iter()
            .flat_map(|kind| self.installed(kind))
            .collect();
        themes.sort_by_cached_key(|theme| (theme.title.to_lowercase(), theme.id.clone()));
        themes
    }

    fn icon_packs(&self) -> Vec<IconPack> {
        icons::packs(&self.folders)
    }

    fn theme(&self, id: &ThemeId) -> Result<SystemColors, ThemeError> {
        self.load(id).map(|(_, colors)| colors)
    }

    fn system_theme(&self, appearance: Appearance) -> Result<SystemColors, ThemeError> {
        self.desktop
            .colors(&self.folders, appearance)
            .ok_or(ThemeError::Unusable)
    }

    fn icons(&self, pack: &PackName) -> Result<PackIcons, ThemeError> {
        icons::find_all(&self.folders, pack.as_str())
    }

    fn system_icons(&self) -> Result<PackIcons, ThemeError> {
        let pack = self
            .desktop
            .icon_theme(&self.folders)
            .ok_or(ThemeError::NotFound)?;
        // The setting is text from a file, so it is parsed like any other name.
        self.icons(&pack.parse().map_err(|_| ThemeError::NotFound)?)
    }
}

/// Reads a small text file. Any failure means "no such theme file".
fn read(path: &Path) -> Option<String> {
    let mut text = String::new();
    let file = std::fs::File::open(path).ok()?;
    file.take(MAX_FILE_SIZE).read_to_string(&mut text).ok()?;
    Some(text)
}

/// The names in a folder that are text, or none if it cannot be read.
fn names(folder: &Path) -> Vec<String> {
    let entries = folder.read_dir().into_iter().flatten().flatten();
    entries
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}
