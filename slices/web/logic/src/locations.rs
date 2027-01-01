//! [`Locations`]: where the browser keeps its things.

use onyx_core::{AbsPath, EntryName, StandardFolder};
use onyx_platform::browsing::Start;

use crate::Choice;

/// Folders of Onyx, and the one for what the user loads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locations {
    /// Cookies and the like, and the engine that was downloaded.
    pub(crate) data: AbsPath,
    /// What can be loaded again.
    pub(crate) cache: AbsPath,
    downloads: AbsPath,
}

impl Locations {
    /// Those of this user. `None` if the system does not say where they are. Blocks.
    #[must_use]
    pub fn of_user() -> Option<Self> {
        let folders = onyx_platform::user_folders();
        let mut folders = folders.into_iter();
        let downloads = folders.find(|(kind, _)| *kind == StandardFolder::Downloads);
        Some(Self {
            data: join(&onyx_platform::data_folder()?, "browser"),
            cache: join(&onyx_platform::cache_folder()?, "browser"),
            downloads: match downloads {
                Some((_, folder)) => folder,
                None => onyx_platform::home_folder()?,
            },
        })
    }

    /// All of them inside one folder, for tests.
    #[cfg(any(test, feature = "test-support"))]
    #[must_use]
    pub fn inside(folder: &AbsPath) -> Self {
        let ours = join(folder, "onyx");
        Self {
            data: join(&ours, "data"),
            cache: join(&ours, "cache"),
            downloads: folder.clone(),
        }
    }

    /// Engines do not share, since each has its own way to write things down.
    pub(crate) fn start(&self, engine: Choice) -> Start {
        Start {
            data: join(&self.data, engine.word()),
            cache: join(&self.cache, engine.word()),
            downloads: self.downloads.clone(),
        }
    }

    /// The engine that was downloaded.
    pub(crate) fn program(&self) -> AbsPath {
        join(&self.data, "program")
    }
}

/// `name` is one of ours, so it is fine.
pub(crate) fn join(folder: &AbsPath, name: &str) -> AbsPath {
    EntryName::parse(name).map_or_else(|_| folder.clone(), |name| folder.join(&name))
}
