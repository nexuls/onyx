//! What a Linux desktop needs to know so that Onyx is its file manager, or shows the
//! dialogs in which other programs open and save files.
//!
//! Here are only the places and the texts. The `apps` slice writes them, and takes them away
//! again when the user changes their mind. Nothing outside of the user's own folders is
//! touched, so it needs no password.

use std::env;
use std::path::PathBuf;

use onyx_core::{AbsPath, EntryName};

use crate::folders::{below, config_folder, from_env, user_data};
use crate::{file_chooser, file_manager};

mod preferred;

pub use preferred::{Preferred, with_dialogs, without_dialogs};

/// The entry that opens folders and links. Programs list only the one that came with Onyx.
pub const ENTRY: &str = "onyx-open.desktop";

/// What [`ENTRY`] opens.
pub const KINDS: [&str; 2] = ["inode/directory", "x-scheme-handler/onyx"];

/// The first line of every file that Onyx makes for this. Others are never replaced.
pub const MARK: &str = "# Made by Onyx. Its settings remove this file again.";

/// The same for the icon. It is the last line there, since some programs know a picture by
/// how it begins.
pub const ICON_MARK: &str = "<!-- Made by Onyx. Its settings remove this file again. -->";

const ICON: &str = include_str!("../../../assets/brand/onyx/icon.svg");

/// What Onyx can be for the whole desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Opens folders, and shows where files are.
    FileManager,
    /// Asks which file to open, and where to save one.
    FileDialogs,
}

/// A file that belongs to Onyx as a whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnFile {
    /// Where the desktop looks for it.
    pub path: AbsPath,
    /// All of its content.
    pub text: String,
}

/// The desktop of this user.
#[derive(Clone, Debug)]
pub struct Desktop {
    /// How the desktop starts Onyx, in quotes.
    program: String,
    data: AbsPath,
    config: AbsPath,
    /// What the desktop is called, best first, in small letters.
    names: Vec<String>,
    /// Where the system and its desktops have their settings, best first.
    system: Vec<PathBuf>,
    /// Whether it is the one on screen, which hears of changes.
    listens: bool,
}

impl Desktop {
    /// The one that Onyx runs in. `None` if it does not say where its files are, or if the
    /// path of Onyx cannot be written into them.
    #[must_use]
    pub fn of_session() -> Option<Self> {
        let names = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let list = |name, usual: &str| {
            let list = env::var_os(name).filter(|list| !list.is_empty());
            let list = list.unwrap_or_else(|| usual.into());
            env::split_paths(&list).collect::<Vec<_>>()
        };
        let data = user_data()?;
        let mut system = list("XDG_CONFIG_DIRS", "/etc/xdg");
        system.extend(["/etc".into(), data.as_path().to_path_buf()]);
        system.extend(list("XDG_DATA_DIRS", "/usr/local/share:/usr/share"));
        system.push("/usr/share".into());
        let desktop = Self::new(&program()?, data, config_folder()?, &names, system)?;
        Some(Self {
            listens: true,
            ..desktop
        })
    }

    /// One with these folders, that nobody uses. `names` are between colons.
    #[must_use]
    pub fn new(
        program: &AbsPath,
        data: AbsPath,
        config: AbsPath,
        names: &str,
        system: Vec<PathBuf>,
    ) -> Option<Self> {
        let names = names.split(':').filter(|name| !name.is_empty());
        // They become names of files.
        let names = names.filter(|name| EntryName::parse(name).is_ok());
        Some(Self {
            program: quoted(program)?,
            data,
            config,
            names: names.map(str::to_lowercase).collect(),
            system,
            listens: false,
        })
    }

    /// Says that there are other services now. The desktop may find out by itself, but not
    /// if their folder is new. Blocks.
    pub fn tell(&self) {
        if self.listens {
            #[cfg(target_os = "linux")]
            if let Err(error) = zbus::block_on(reload()) {
                log::warn!("the desktop learns of it only after the next login: {error}");
            }
        }
    }

    /// The files that this role needs.
    #[must_use]
    pub fn files(&self, role: Role) -> Option<Vec<OwnFile>> {
        let program = &self.program;
        let service = |name: &str, argument: &str| {
            let text = format!("{MARK}\n[D-BUS Service]\nName={name}\nExec={program} {argument}\n");
            let file = format!("{name}.service");
            self.file(&["dbus-1", "services", &file], text)
        };
        let files = match role {
            Role::FileManager => {
                let program = in_entry(program);
                let kinds = KINDS.join(";");
                let entry = format!(
                    "{MARK}\n[Desktop Entry]\nType=Application\nName=Onyx\n\
                     GenericName=File Manager\nExec={program} %U\nIcon=onyx\nTerminal=false\n\
                     NoDisplay=true\nStartupWMClass=onyx\nMimeType={kinds};\n"
                );
                [
                    self.file(&["applications", ENTRY], entry),
                    service(file_manager::NAME, file_manager::ARGUMENT),
                ]
            }
            Role::FileDialogs => {
                let portal = format!(
                    "{MARK}\n[portal]\nDBusName={}\n\
                     Interfaces=org.freedesktop.impl.portal.FileChooser;\n",
                    file_chooser::NAME
                );
                [
                    self.file(&["xdg-desktop-portal", "portals", "onyx.portal"], portal),
                    service(file_chooser::NAME, file_chooser::ARGUMENT),
                ]
            }
        };
        files.into_iter().collect()
    }

    /// The icon that [`ENTRY`] names. An `AppImage` has its own only inside, where no desktop
    /// looks. Apart from [`Self::files`], since one that a package has put there is as good.
    #[must_use]
    pub fn icon(&self) -> Option<OwnFile> {
        let text = format!("{}\n{ICON_MARK}\n", ICON.trim_end());
        self.file(&["icons", "hicolor", "scalable", "apps", "onyx.svg"], text)
    }

    fn file(&self, names: &[&str], text: String) -> Option<OwnFile> {
        let path = below(&self.data, names)?;
        Some(OwnFile { path, text })
    }

    /// The list of the apps that open each type. It may not exist.
    #[must_use]
    pub fn choices(&self) -> Option<AbsPath> {
        below(&self.config, &["mimeapps.list"])
    }

    /// Which settings decide who shows the dialogs. Looks at the disk.
    #[must_use]
    pub fn preferred(&self) -> Option<Preferred> {
        preferred::find(&self.config, &self.names, &self.system)
    }

    /// Those that count if the user has none. Looks at the disk.
    #[must_use]
    pub fn systems_preferred(&self) -> Option<AbsPath> {
        preferred::of_system(&self.names, &self.system)
    }
}

#[cfg(target_os = "linux")]
async fn reload() -> zbus::Result<()> {
    let bus = zbus::Connection::session().await?;
    let services = zbus::fdo::DBusProxy::new(&bus).await?;
    Ok(services.reload_config().await?)
}

/// What to start. An `AppImage` lies somewhere else than the program that runs out of it.
fn program() -> Option<AbsPath> {
    let program = env::current_exe().ok()?;
    let folder = env::var_os("APPDIR").map(PathBuf::from);
    let folder = folder.and_then(|folder| folder.canonicalize().ok());
    // Another AppImage may have started us, and its name is not ours.
    let is_ours = folder.is_some_and(|folder| program.starts_with(folder));
    let image = from_env("APPIMAGE").filter(|_| is_ours);
    image.or_else(|| AbsPath::parse(program).ok())
}

/// The path in quotes. Programs disagree about how to write some letters, so a path with
/// these cannot be used.
fn quoted(program: &AbsPath) -> Option<String> {
    let path = program.as_path().to_str()?;
    let is_plain = |letter: char| !letter.is_control() && !"\"\\$`".contains(letter);
    path.chars().all(is_plain).then(|| format!("\"{path}\""))
}

/// The same for an entry, without quotes if it can do without. The tools `xdg-open` and
/// `xdg-mime` take them for a part of the name, find no such program, and use another app.
fn in_entry(quoted: &str) -> String {
    let bare = quoted.trim_matches('"');
    let is_safe = |letter: char| letter.is_alphanumeric() || "/._-+@:,%".contains(letter);
    let program = if bare.chars().all(is_safe) {
        bare
    } else {
        quoted
    };
    // A percent sign would stand for something else here.
    program.replace('%', "%%")
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    fn desktop(program: &str) -> Option<Desktop> {
        let path = |path| AbsPath::parse(path).unwrap();
        let (data, config) = (path("/home/me/data"), path("/home/me/config"));
        Desktop::new(&path(program), data, config, "niri:GNOME", Vec::new())
    }

    #[test]
    fn the_desktop_learns_how_to_start_onyx() {
        let files = desktop("/my apps/100%/Onyx").unwrap();
        let files = files.files(Role::FileManager).unwrap();
        let entry = "/home/me/data/applications/onyx-open.desktop";
        assert_eq!(files[0].path.as_path().to_str(), Some(entry));
        let starts = |file: &OwnFile, line: &str| file.text.lines().any(|it| it == line);
        assert!(starts(&files[0], "Exec=\"/my apps/100%%/Onyx\" %U"));
        assert!(starts(
            &files[1],
            "Exec=\"/my apps/100%/Onyx\" --file-manager"
        ));
        assert!(starts(&files[1], "Name=org.freedesktop.FileManager1"));
        assert!(files.iter().all(|file| file.text.starts_with(MARK)));
    }

    #[test]
    fn an_entry_has_quotes_only_if_it_needs_them() {
        for (program, line) in [
            (
                "/home/me/Onyx-1.0.AppImage",
                "Exec=/home/me/Onyx-1.0.AppImage %U",
            ),
            ("/home/me/Onyx (1)", "Exec=\"/home/me/Onyx (1)\" %U"),
            ("/home/me/it's/Onyx", "Exec=\"/home/me/it's/Onyx\" %U"),
        ] {
            let files = desktop(program).unwrap().files(Role::FileManager).unwrap();
            assert!(files[0].text.lines().any(|it| it == line), "{program}");
        }
    }

    #[test]
    fn a_path_that_could_be_misread_is_refused() {
        for path in ["/a\"b", "/a$b", "/a`b", "/a\\b", "/a\nb"] {
            assert!(desktop(path).is_none(), "{path:?}");
        }
    }
}
