//! [`Copies`]: files of an archive that somebody looks at, without unpacking the rest.
//!
//! They lie in a folder for temporary files that only the user can open, and are protected
//! from writing: changes would not reach the archive, and be gone with the copy.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use onyx_core::{AbsPath, EntryName};
use onyx_fs::{ChangeError, Staging, create_folder, own_file};

use crate::extract::extract_with;
use crate::watcher::{UnpackError, Watcher};
use crate::{Choice, ReadError, Room, Source, Take, Trouble, helper};

/// The folders of [`Staging`] begin so. Nobody has an archive open for longer than this
/// without opening anything in it.
const PREFIX: &str = ".onyx-";
const FORGOTTEN: Duration = Duration::from_hours(7 * 24);

/// Copies that are gone when this is dropped.
#[derive(Debug)]
pub struct Copies {
    folder: Staging,
    count: AtomicU32,
}

/// Whether this is such a copy, which will be gone.
#[must_use]
pub fn is_copy(file: &AbsPath) -> bool {
    let rest = file.as_path().strip_prefix(std::env::temp_dir());
    let first = rest.ok().and_then(|rest| rest.components().next());
    first.is_some_and(|it| it.as_os_str().to_string_lossy().starts_with(PREFIX))
}

impl Copies {
    /// Makes room for them. Blocks. Also clears away what a crash has left.
    ///
    /// # Errors
    ///
    /// Fails when the system has no room for temporary files.
    pub fn new() -> Result<Self, ChangeError> {
        let temporary = std::env::temp_dir();
        own_file::sweep_temporary(&temporary, PREFIX, FORGOTTEN);
        let temporary = AbsPath::parse(temporary).map_err(|_| ChangeError::Missing)?;
        Ok(Self {
            folder: Staging::inside(&temporary)?,
            count: AtomicU32::new(0),
        })
    }

    /// Takes one file out of an archive. Blocks.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be read, is damaged, or has no room.
    pub fn take(
        &self,
        source: Source<'_>,
        file: &Choice,
        watcher: &mut dyn Watcher,
    ) -> Result<AbsPath, UnpackError> {
        let program = helper::program().map_err(ReadError::NoHelper)?;
        self.take_with(&program, source, file, watcher)
    }

    pub(crate) fn take_with(
        &self,
        program: &onyx_platform::confined::Program,
        source: Source<'_>,
        file: &Choice,
        watcher: &mut dyn Watcher,
    ) -> Result<AbsPath, UnpackError> {
        let number = self.count.fetch_add(1, Ordering::Relaxed);
        // Each has a folder of its own, since many files in an archive have the same name.
        let folder = |name: String| {
            let name = EntryName::parse(name).map_err(|_| ReadError::Harmful)?;
            let folder = self.folder.path().join(&name);
            create_folder(&folder)?;
            Ok::<_, UnpackError>(folder)
        };
        let (finished, workshop) = (folder(format!("{number}"))?, folder(format!("{number}w"))?);
        let room = Room {
            finished: &finished,
            workshop: &workshop,
        };
        extract_with(program, source, Take::Only(file), room, watcher)?;
        let names = file.chosen().first().names();
        let copy = names.last().map(|name| finished.join(name));
        let copy = copy.ok_or(ReadError::Harmful)?;
        // Fails if there is none, since it was damaged.
        own_file::protect(&copy).map_err(|_| ReadError::Archive(Trouble::Broken))?;
        Ok(copy)
    }
}
