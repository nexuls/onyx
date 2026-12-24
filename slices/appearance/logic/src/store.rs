//! [`Store`]: keeps the settings in a file.

use std::io::{self, ErrorKind};
use std::path::PathBuf;

use onyx_core::{AbsPath, EntryName};
use onyx_fs::own_file;

use crate::Settings;

const FILE_NAME: &str = "appearance.json";

/// The settings file of this slice.
#[derive(Debug)]
pub struct Store {
    file: AbsPath,
    /// The file holds something we could not read. It must be copied before it
    /// is replaced, since it may be a typing mistake in careful work, or come
    /// from a newer Onyx.
    keep_copy: bool,
}

/// Why the settings on disk are not, or not all, in use.
#[derive(Debug, thiserror::Error)]
pub enum SettingsProblem {
    /// The file could not be read.
    #[error("The appearance settings could not be read: {0}")]
    Unreadable(#[from] io::Error),
    /// Part of the file makes no sense to this version.
    #[error(
        "Some appearance settings in {0:?} were not understood. \
         The file is kept as a copy when you choose something else."
    )]
    NotUnderstood(PathBuf),
}

impl Store {
    /// Reads the settings of this slice from the settings folder of Onyx.
    #[must_use]
    #[allow(clippy::missing_panics_doc, reason = "the constant is a valid name")]
    pub fn open_in(folder: &AbsPath) -> (Self, Settings, Option<SettingsProblem>) {
        let name = EntryName::parse(FILE_NAME).expect("a constant, used in the tests");
        Self::open(folder.join(&name))
    }

    /// Reads the settings. A missing file is the normal first start.
    fn open(file: AbsPath) -> (Self, Settings, Option<SettingsProblem>) {
        let (settings, problem) = match std::fs::read_to_string(file.as_path()) {
            Ok(text) => {
                let (settings, understood) = Settings::parse(&text);
                let problem = (!understood)
                    .then(|| SettingsProblem::NotUnderstood(file.as_path().to_path_buf()));
                (settings, problem)
            }
            Err(error) if error.kind() == ErrorKind::NotFound => (Settings::default(), None),
            Err(error) => (Settings::default(), Some(error.into())),
        };
        let keep_copy = problem.is_some();
        (Self { file, keep_copy }, settings, problem)
    }

    /// Writes the settings.
    ///
    /// # Errors
    ///
    /// Returns the error of the operating system. The old file is then intact.
    pub fn save(&mut self, settings: &Settings) -> io::Result<()> {
        if self.keep_copy {
            own_file::keep_copy(&self.file)?;
            self.keep_copy = false;
        }
        own_file::save(&self.file, settings.to_json().as_bytes())
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::disallowed_methods,
        reason = "writes only below a temporary folder"
    )]

    use super::*;
    use crate::IconChoice;

    fn settings_folder(folder: &tempfile::TempDir) -> AbsPath {
        AbsPath::parse(folder.path().join("onyx")).unwrap()
    }

    #[test]
    fn a_choice_is_there_at_the_next_start() {
        let folder = tempfile::tempdir().unwrap();
        let (mut store, mut settings, problem) = Store::open_in(&settings_folder(&folder));
        assert_eq!(settings, Settings::default());
        assert!(problem.is_none());

        settings.icons = IconChoice::BuiltIn;
        store.save(&settings).unwrap();
        assert_eq!(Store::open_in(&settings_folder(&folder)).1, settings);
    }

    #[test]
    fn a_file_we_do_not_understand_is_copied_once() {
        let folder = tempfile::tempdir().unwrap();
        let path = settings_folder(&folder);
        std::fs::create_dir_all(path.as_path()).unwrap();
        std::fs::write(path.as_path().join(FILE_NAME), "{ my notes").unwrap();

        let (mut store, settings, problem) = Store::open_in(&path);
        assert!(matches!(problem, Some(SettingsProblem::NotUnderstood(_))));
        store.save(&settings).unwrap();
        store.save(&settings).unwrap();

        let copy = folder.path().join("onyx/appearance.json.old-1");
        assert_eq!(std::fs::read_to_string(copy).unwrap(), "{ my notes");
        assert_eq!(
            folder.path().join("onyx").read_dir().unwrap().count(),
            2,
            "the file and one copy"
        );
    }
}
