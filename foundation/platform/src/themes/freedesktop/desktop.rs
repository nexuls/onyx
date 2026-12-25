//! What the running desktop is set to: its theme and icon pack.
//!
//! GTK settings are asked from `gsettings`, which GNOME and most compositors
//! keep current. Systems without it fall back to `settings.ini`. The answers
//! are read again on each call, since people change themes while Onyx runs.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use onyx_theme::{Appearance, SystemColors, gtk, kde};

use super::{Folders, read, style_sheet};
use crate::folders::{below, config_folder, from_env};

/// The app waits for these answers before it opens its window.
const PATIENCE: Duration = Duration::from_secs(1);

/// How to find out what the desktop uses.
pub(super) struct Desktop {
    /// Plasma has its own settings, others follow GTK.
    pub(super) plasma: bool,
    /// Looks up a key of `org.gnome.desktop.interface`. Replaced in tests.
    pub(super) gsettings: fn(&str) -> Option<String>,
}

impl Folders {
    pub(crate) fn from_env() -> Self {
        let path = |folder: onyx_core::AbsPath| folder.as_path().to_path_buf();
        let home = from_env("HOME");
        let own = from_env("XDG_DATA_HOME")
            .or_else(|| below(home.as_ref()?, &[".local", "share"]))
            .map(path);
        let system = std::env::var_os("XDG_DATA_DIRS")
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let system = std::env::split_paths(&system).filter(|folder| folder.is_absolute());
        Self {
            config: config_folder().map(path),
            home: home.map(path),
            data: own.into_iter().chain(system).collect::<Vec<PathBuf>>(),
        }
    }
}

impl Desktop {
    pub(super) fn from_env() -> Self {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        Self {
            plasma: desktop.split(':').any(|name| name == "KDE"),
            gsettings,
        }
    }

    pub(super) fn colors(&self, folders: &Folders, appearance: Appearance) -> Option<SystemColors> {
        if self.plasma
            && let Some(colors) = plasma_colors(folders)
        {
            return Some(colors);
        }
        self.gtk_colors(folders, appearance)
    }

    /// Adwaita, then the chosen theme, then the user's own sheet. Each replaces
    /// colours of the one before, which is also how GTK combines them.
    fn gtk_colors(&self, folders: &Folders, appearance: Appearance) -> Option<SystemColors> {
        let accent = (self.gsettings)("accent-color");
        let mut css = gtk::adwaita(appearance, accent.as_deref());
        if let Some(name) = self.gtk_setting(folders, "gtk-theme", "gtk-theme-name") {
            css.push_str(&gtk_theme(folders, &name, appearance).unwrap_or_default());
        }
        if let Some(config) = &folders.config {
            let own = ["gtk-4.0", "gtk-3.0"].map(|version| config.join(version).join("gtk.css"));
            let own = own
                .iter()
                .filter_map(|file| style_sheet::load(file))
                .find(|c| !c.is_empty());
            css.push_str(&own.unwrap_or_default());
        }
        gtk::parse(&css)
    }

    pub(super) fn icon_theme(&self, folders: &Folders) -> Option<String> {
        let plasma = || {
            let globals = folders.config_file("kdeglobals")?;
            kde::icon_theme(&globals).map(ToOwned::to_owned)
        };
        let gtk = || self.gtk_setting(folders, "icon-theme", "gtk-icon-theme-name");
        if self.plasma {
            plasma().or_else(gtk)
        } else {
            gtk().or_else(plasma)
        }
    }

    fn gtk_setting(&self, folders: &Folders, key: &str, ini_key: &str) -> Option<String> {
        (self.gsettings)(key).or_else(|| {
            ["gtk-4.0", "gtk-3.0"].iter().find_map(|version| {
                let text = folders.config_file(&format!("{version}/settings.ini"))?;
                gtk::setting(&text, ini_key).map(ToOwned::to_owned)
            })
        })
    }
}

/// Plasma writes the colours into `kdeglobals`, but some tools write only the
/// name of the scheme.
fn plasma_colors(folders: &Folders) -> Option<SystemColors> {
    let globals = folders.config_file("kdeglobals")?;
    kde::parse(&globals).or_else(|| {
        let file = format!("color-schemes/{}.colors", kde::applied_scheme(&globals)?);
        folders
            .data
            .iter()
            .find_map(|data| kde::parse(&read(&data.join(&file))?))
    })
}

/// The sheet of the named theme. When the desktop prefers dark, a theme's
/// separate `-dark` sibling is the better match.
fn gtk_theme(folders: &Folders, name: &str, appearance: Appearance) -> Option<String> {
    let dark = (appearance == Appearance::Dark).then(|| format!("{name}-dark"));
    dark.iter()
        .map(String::as_str)
        .chain([name])
        .find_map(|name| {
            let folder = folders
                .shared("themes")
                .map(|f| f.join(name))
                .find(|f| f.is_dir())?;
            let sheets = style_sheet::of_theme(&folder, Some(appearance));
            sheets.into_iter().find(|css| gtk::parse(css).is_some())
        })
}

/// Asks the `gsettings` program, and gives up if it does not answer in time.
fn gsettings(key: &str) -> Option<String> {
    let mut child = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", key])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    // The answer is one short line, so the pipe cannot fill up and block it.
    while child.try_wait().ok()?.is_none() {
        if start.elapsed() > PATIENCE {
            log::warn!("gsettings did not answer about {key}");
            // Both can only fail if it ended by itself just now.
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let output = child.wait_with_output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let value = text.trim().trim_matches('\'');
    (output.status.success() && !value.is_empty()).then(|| value.to_owned())
}
