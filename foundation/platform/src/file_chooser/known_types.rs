//! [`KnownTypes`]: of which types a file is, for the filters that name types.

#[cfg(target_os = "linux")]
use crate::file_types::{Relations, TypeNames};

/// What the system knows about types. Empty where it keeps no such list.
pub struct KnownTypes {
    #[cfg(target_os = "linux")]
    names: TypeNames,
    #[cfg(target_os = "linux")]
    relations: Relations,
}

impl KnownTypes {
    /// Reads the database of the system. Blocks for some milliseconds.
    #[must_use]
    pub fn read() -> Self {
        #[cfg(target_os = "linux")]
        {
            let data = crate::themes::freedesktop::Folders::from_env().data;
            Self {
                names: TypeNames::read(&data),
                relations: Relations::read(&data),
            }
        }
        #[cfg(not(target_os = "linux"))]
        Self {}
    }

    /// The types of a file with this name, and everything they are besides. None if the
    /// name does not tell.
    #[must_use]
    pub fn of(&self, name: &str) -> Vec<String> {
        #[cfg(target_os = "linux")]
        {
            let kinds: Vec<_> = self
                .names
                .of_files
                .of(name)
                .map(ToOwned::to_owned)
                .collect();
            self.relations.with_parents(&kinds)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = name;
            Vec::new()
        }
    }

    /// The usual name of a type that has several.
    #[must_use]
    pub fn plain<'a>(&'a self, kind: &'a str) -> &'a str {
        #[cfg(target_os = "linux")]
        return self.relations.plain(kind);
        #[cfg(not(target_os = "linux"))]
        kind
    }
}
