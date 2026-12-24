//! [`SettingsFile`]: remembers the choices of one slice between starts.
//!
//! Each slice has a file of its own and decides what is in it. Shared is what is
//! easy to get wrong: a missing file is no problem, a broken one never stops
//! Onyx, and nothing that a person wrote is thrown away.

use std::io::{self, ErrorKind};
use std::marker::PhantomData;
use std::path::PathBuf;

use onyx_core::{AbsPath, EntryName};

use crate::own_file;

/// Settings that can be kept in a file. The default is used at the first start.
pub trait Stored: Default {
    /// The name of the file, such as `appearance.json`.
    const FILE_NAME: &'static str;
    /// What the user calls these settings, for a sentence that starts with it.
    const TITLE: &'static str;

    /// Reads the text of the file. The second value tells whether all of it was
    /// understood. What was not gets its default, so one bad value does not lose
    /// the others.
    fn parse(text: &str) -> (Self, bool);

    /// The text to write.
    fn to_text(&self) -> String;
}

/// The settings file of one slice.
#[derive(Debug)]
pub struct SettingsFile<S> {
    file: AbsPath,
    /// The file holds something we could not read. It must be copied before it
    /// is replaced, since it may be a typing mistake in careful work, or come
    /// from a newer Onyx.
    keep_copy: bool,
    settings: PhantomData<fn(S)>,
}

/// Why the settings on disk are not, or not all, in use.
#[derive(Debug, thiserror::Error)]
pub enum SettingsProblem {
    /// The file could not be read.
    #[error("{title} could not be read: {error}")]
    Unreadable {
        /// Which settings.
        title: &'static str,
        /// The error of the operating system.
        #[source]
        error: io::Error,
    },
    /// Part of the file makes no sense to this version.
    #[error(
        "{title} in {file:?} were not all understood. \
         The file is kept as a copy when you choose something else."
    )]
    NotUnderstood {
        /// Which settings.
        title: &'static str,
        /// Where they are.
        file: PathBuf,
    },
}

impl<S: Stored> SettingsFile<S> {
    /// Reads the settings from the settings folder of Onyx. A missing file is
    /// the normal first start.
    #[must_use]
    #[allow(clippy::missing_panics_doc, reason = "the constants are valid names")]
    pub fn open_in(folder: &AbsPath) -> (Self, S, Option<SettingsProblem>) {
        let name = EntryName::parse(S::FILE_NAME).expect("a constant, used in the tests");
        let file = folder.join(&name);
        let title = S::TITLE;
        let (settings, problem) = match std::fs::read_to_string(file.as_path()) {
            Ok(text) => {
                let (settings, understood) = S::parse(&text);
                let problem = (!understood).then(|| SettingsProblem::NotUnderstood {
                    title,
                    file: file.as_path().to_path_buf(),
                });
                (settings, problem)
            }
            Err(error) if error.kind() == ErrorKind::NotFound => (S::default(), None),
            Err(error) => {
                let problem = SettingsProblem::Unreadable { title, error };
                (S::default(), Some(problem))
            }
        };
        let store = Self {
            file,
            keep_copy: problem.is_some(),
            settings: PhantomData,
        };
        (store, settings, problem)
    }

    /// Writes the settings.
    ///
    /// # Errors
    ///
    /// Returns the error of the operating system. The old file is then intact.
    pub fn save(&mut self, settings: &S) -> io::Result<()> {
        if self.keep_copy {
            own_file::keep_copy(&self.file)?;
            self.keep_copy = false;
        }
        own_file::save(&self.file, settings.to_text().as_bytes())
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::disallowed_methods,
        reason = "writes only below a temporary folder"
    )]

    use super::*;

    #[derive(Debug, Default, PartialEq)]
    struct Number(u8);

    impl Stored for Number {
        const FILE_NAME: &'static str = "number.json";
        const TITLE: &'static str = "The numbers";

        fn parse(text: &str) -> (Self, bool) {
            let number = text.parse();
            (Self(number.clone().unwrap_or_default()), number.is_ok())
        }

        fn to_text(&self) -> String {
            self.0.to_string()
        }
    }

    fn settings_folder(folder: &tempfile::TempDir) -> AbsPath {
        AbsPath::parse(folder.path().join("onyx")).unwrap()
    }

    #[test]
    fn a_choice_is_there_at_the_next_start() {
        let folder = tempfile::tempdir().unwrap();
        let (mut file, number, problem) = SettingsFile::open_in(&settings_folder(&folder));
        assert_eq!(number, Number(0));
        assert!(problem.is_none());
        file.save(&Number(7)).unwrap();
        let (_, number, problem) = SettingsFile::<Number>::open_in(&settings_folder(&folder));
        assert_eq!(number, Number(7));
        assert!(problem.is_none());
    }

    #[test]
    fn a_file_we_do_not_understand_is_copied_once() {
        let folder = tempfile::tempdir().unwrap();
        let path = settings_folder(&folder);
        std::fs::create_dir_all(path.as_path()).unwrap();
        std::fs::write(path.as_path().join(Number::FILE_NAME), "my notes").unwrap();

        let (mut file, number, problem) = SettingsFile::<Number>::open_in(&path);
        assert!(matches!(
            problem,
            Some(SettingsProblem::NotUnderstood { .. })
        ));
        file.save(&number).unwrap();
        file.save(&number).unwrap();

        let copy = path.as_path().join("number.json.old-1");
        assert_eq!(std::fs::read_to_string(copy).unwrap(), "my notes");
        let files = path.as_path().read_dir().unwrap().count();
        assert_eq!(files, 2, "the file and one copy");
    }
}
