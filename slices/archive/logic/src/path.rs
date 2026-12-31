//! [`ArchivePath`]: where something lies in an archive.
//!
//! An archive can hold any bytes as a name, also `../../.bashrc`. This is the only place
//! where such bytes become a path. What comes out cannot lead anywhere but down.

use std::ffi::OsStr;
use std::fmt::{self, Write as _};

use onyx_core::{AbsPath, EntryName};

/// The longest name that is taken. No system can hold more.
const LONGEST: usize = 32 << 10;

/// Names of folders and at last of the thing itself, from the top of the archive.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ArchivePath(Box<[EntryName]>);

/// Why a name in an archive was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NameError {
    /// It means the archive itself, as `./` in many a tar.
    #[error("it has no name")]
    Empty,
    /// It begins at the root of the drive.
    #[error("its path begins at the root of the drive")]
    Absolute,
    /// It goes up with `..`, perhaps out of the folder.
    #[error("its path goes up to other folders")]
    Outside,
    /// This system cannot have such a name.
    #[error("its name is not possible here")]
    Strange,
    /// No system could.
    #[error("its path is too long")]
    TooLong,
}

/// Something in an archive that is not used, so that the user can be told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    /// What it is called, only for the screen.
    pub name: String,
    /// What is wrong with that.
    pub why: NameError,
}

impl ArchivePath {
    /// Reads a name with `/` between folders. Whether it ends with one does not matter.
    ///
    /// # Errors
    ///
    /// Fails for everything that is not a way down from the top of the archive.
    pub fn parse(name: &[u8]) -> Result<Self, NameError> {
        if name.len() > LONGEST {
            return Err(NameError::TooLong);
        }
        if name.starts_with(b"/") {
            return Err(NameError::Absolute);
        }
        let parts = name.split(|byte| *byte == b'/');
        let parts = parts.filter(|part| !matches!(*part, b"" | b"."));
        let names = parts.map(|part| {
            if part == b".." {
                return Err(NameError::Outside);
            }
            let name = from_bytes(part).ok_or(NameError::Strange)?;
            let name = EntryName::parse(name).map_err(|_| NameError::Strange)?;
            // `CON` or `a.` would lead to something else than a file with that name.
            #[cfg(windows)]
            onyx_core::NewName::parse(&part_text(&name), onyx_core::NameRules::Windows)
                .map_err(|_| NameError::Strange)?;
            Ok(name)
        });
        let names: Box<[_]> = names.collect::<Result<_, _>>()?;
        if names.is_empty() {
            return Err(NameError::Empty);
        }
        Ok(Self(names))
    }

    /// `None` without any names, as that is the archive itself.
    pub(crate) fn from_names(names: Vec<EntryName>) -> Option<Self> {
        (!names.is_empty()).then(|| Self(names.into()))
    }

    /// The folders from the top, and at last the name. There is at least one.
    #[must_use]
    pub const fn names(&self) -> &[EntryName] {
        &self.0
    }

    /// Where it would lie if the archive were this folder.
    #[must_use]
    pub fn below(&self, folder: &AbsPath) -> AbsPath {
        let names = self.0.iter();
        names.fold(folder.clone(), |folder, name| folder.join(name))
    }
}

/// For the screen only.
impl fmt::Display for ArchivePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (place, name) in self.0.iter().enumerate() {
            if place > 0 {
                f.write_char('/')?;
            }
            write!(f, "{}", name.display())?;
        }
        Ok(())
    }
}

/// A name that was not taken, without what could mislead.
pub(crate) fn shown(name: &[u8]) -> String {
    let name = &name[..name.len().min(LONGEST)];
    let parts = name.split(|byte| *byte == b'/').map(|part| {
        let text = String::from_utf8_lossy(part);
        EntryName::parse(&*text).map_or_else(
            |_| text.replace(char::is_control, "\u{FFFD}"),
            |name| name.display().to_string(),
        )
    });
    parts.collect::<Vec<_>>().join("/")
}

#[cfg(unix)]
#[allow(clippy::unnecessary_wraps, reason = "elsewhere it can fail")]
fn from_bytes(name: &[u8]) -> Option<&OsStr> {
    use std::os::unix::ffi::OsStrExt as _;
    Some(OsStr::from_bytes(name))
}

#[cfg(windows)]
fn part_text(name: &EntryName) -> String {
    name.as_os_str().to_string_lossy().into_owned()
}

#[cfg(not(unix))]
fn from_bytes(name: &[u8]) -> Option<&OsStr> {
    str::from_utf8(name).ok().map(OsStr::new)
}

#[cfg(test)]
mod tests {
    use std::path::Component;

    use proptest::prelude::*;

    use super::*;

    #[test]
    fn ordinary_names_are_taken() {
        for (name, wanted) in [
            ("a", "a"),
            ("a/b.txt", "a/b.txt"),
            ("./a//b/", "a/b"),
            ("...", "..."),
            ("a/..b", "a/..b"),
        ] {
            // Windows has no names that end with a dot.
            if cfg!(windows) && name == "..." {
                continue;
            }
            let path = ArchivePath::parse(name.as_bytes()).unwrap();
            assert_eq!(path.to_string(), wanted);
        }
    }

    #[test]
    fn everything_else_is_refused() {
        let long = "a/".repeat(LONGEST);
        for (name, why) in [
            ("", NameError::Empty),
            ("./", NameError::Empty),
            ("/etc/passwd", NameError::Absolute),
            ("//server/a", NameError::Absolute),
            ("../a", NameError::Outside),
            ("a/../b", NameError::Outside),
            ("a/..", NameError::Outside),
            ("a\0b", NameError::Strange),
            (&*long, NameError::TooLong),
        ] {
            assert_eq!(ArchivePath::parse(name.as_bytes()), Err(why), "{name:.20}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_has_more_ways_out() {
        for name in ["C:/a", "a\\..\\b", "\\a", "C:a", "CON", "a/nul.txt", "a."] {
            let path = ArchivePath::parse(name.as_bytes());
            assert_eq!(path, Err(NameError::Strange), "{name}");
        }
    }

    #[test]
    fn a_refused_name_cannot_mislead() {
        assert_eq!(shown(b"../a\nb/\xff"), "../a\u{FFFD}b/\u{FFFD}");
    }

    /// Bytes that are likely to make trouble.
    fn name() -> impl Strategy<Value = Vec<u8>> {
        let part = prop_oneof![
            Just(b"..".to_vec()),
            Just(b".".to_vec()),
            Just(b"/".to_vec()),
            Just(b"\\".to_vec()),
            Just(b"C:".to_vec()),
            Just(b"\0".to_vec()),
            prop::collection::vec(any::<u8>(), 0..4),
        ];
        prop::collection::vec(part, 0..8).prop_map(|parts| parts.concat())
    }

    proptest! {
        #[test]
        fn no_name_leads_out(name in name()) {
            if let Ok(path) = ArchivePath::parse(&name) {
                let root = AbsPath::parse(std::env::temp_dir()).unwrap();
                let inside = path.below(&root);
                let rest = inside.as_path().strip_prefix(root.as_path()).unwrap();
                let parts: Vec<_> = rest.components().collect();
                prop_assert_eq!(parts.len(), path.names().len());
                prop_assert!(parts.iter().all(|part| matches!(part, Component::Normal(_))));
            }
        }
    }
}
