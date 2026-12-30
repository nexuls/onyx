//! [`Installed`]: how this copy came onto the computer, which decides how it can be replaced.

use std::env;
use std::path::{Path, PathBuf};

use onyx_core::AbsPath;

use crate::Version;

/// How this copy was installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Installed {
    /// It runs out of this file.
    AppImage(AbsPath),
    /// By our installer for Windows.
    Setup,
    /// Out of an archive, by a package manager, or built here. Whoever did that has to
    /// replace it.
    Otherwise,
}

impl Installed {
    /// Finds out about this program. Reads the disk.
    #[must_use]
    pub fn find() -> Self {
        let Ok(program) = env::current_exe() else {
            return Self::Otherwise;
        };
        if cfg!(windows) {
            // Inno Setup puts this beside what it installs.
            let is_there = program.with_file_name("unins000.exe").is_file();
            return if is_there {
                Self::Setup
            } else {
                Self::Otherwise
            };
        }
        let var = |name| env::var_os(name).map(PathBuf::from);
        Self::in_image(&program, var("APPDIR"), var("APPIMAGE"))
    }

    /// The variables are also there if another `AppImage` has started us, such as a terminal.
    /// Only for our own one does the program lie within its folder.
    fn in_image(program: &Path, folder: Option<PathBuf>, image: Option<PathBuf>) -> Self {
        let is_ours = folder
            .and_then(|folder| folder.canonicalize().ok())
            .is_some_and(|folder| program.starts_with(folder));
        let image = image.filter(|image| is_ours && image.is_file());
        image
            .and_then(|image| AbsPath::parse(image).ok())
            .map_or(Self::Otherwise, Self::AppImage)
    }

    /// The file of a release that replaces it.
    pub(crate) fn package(&self, version: Version) -> Option<String> {
        let system = match self {
            Self::AppImage(_) => format!("linux-{}.AppImage", env::consts::ARCH),
            Self::Setup => "windows-x86_64-setup.exe".into(),
            Self::Otherwise => return None,
        };
        Some(format!("onyx-{version}-{system}"))
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    use onyx_testkit::Tree;

    use super::*;

    // There are none elsewhere, and Windows writes a path that was looked up in another way.
    #[cfg(target_os = "linux")]
    #[test]
    fn only_our_own_image_counts() {
        let tree = Tree::new(&[
            "mount/usr/bin/onyx = 1",
            "usr/onyx = 1",
            "Onyx.AppImage = 1",
        ]);
        let (mount, image) = (Some(tree.at("mount")), Some(tree.at("Onyx.AppImage")));
        let ours =
            Installed::in_image(&tree.at("mount/usr/bin/onyx"), mount.clone(), image.clone());
        let place = AbsPath::parse(tree.at("Onyx.AppImage")).unwrap();
        assert_eq!(ours, Installed::AppImage(place));
        let started_by_another = Installed::in_image(&tree.at("usr/onyx"), mount.clone(), image);
        assert_eq!(started_by_another, Installed::Otherwise);
        let gone = Installed::in_image(&tree.at("mount/usr/bin/onyx"), mount, None);
        assert_eq!(gone, Installed::Otherwise);
    }

    #[test]
    fn packages_have_the_names_of_the_releases() {
        let version = "1.2.3-test.4".parse().unwrap();
        let setup = Installed::Setup.package(version);
        assert_eq!(
            setup.as_deref(),
            Some("onyx-1.2.3-test.4-windows-x86_64-setup.exe")
        );
        assert_eq!(Installed::Otherwise.package(version), None);
    }
}
