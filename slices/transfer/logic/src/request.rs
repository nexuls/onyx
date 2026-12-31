//! [`Request`]: one thing the user wants done to files.

use onyx_core::{AbsPath, AccessEdit, NewName, NonEmpty};
use onyx_fs::{ConfirmedDelete, ConfirmedErase, TrashedItem};

use crate::{Discard, Journal, Make, Verb};

/// What the user wants. Paths are absolute, so it means the same whatever is on
/// screen when the work begins.
#[derive(Debug)]
pub enum Request {
    /// Puts copies into a folder. Into their own folder, they get a new name.
    Copy {
        /// What to copy.
        items: NonEmpty<AbsPath>,
        /// The folder for the copies.
        into: AbsPath,
    },
    /// Puts the items themselves into a folder.
    Move {
        /// What to move.
        items: NonEmpty<AbsPath>,
        /// Their new folder.
        into: AbsPath,
    },
    /// Makes links that lead to the items.
    Link {
        /// Where the links lead.
        items: NonEmpty<AbsPath>,
        /// The folder for the links.
        into: AbsPath,
    },
    /// Moves the items to the trash.
    Trash(NonEmpty<AbsPath>),
    /// Deletes for good.
    Delete(ConfirmedDelete),
    /// Has things made by somebody else, and puts them into folders.
    Make {
        /// What to make, one after the other.
        makes: NonEmpty<Make>,
        /// How to call that.
        verb: Verb,
    },
    /// Throws the changes of files away, and puts their originals back.
    Discard(Discard),
    /// Puts items of the trash back where they were.
    Restore(NonEmpty<TrashedItem>),
    /// Deletes items of the trash for good.
    Erase(ConfirmedErase),
    /// Changes who may do what with files, and whose they are.
    ChangeAccess {
        /// Whose permissions to change.
        items: NonEmpty<AbsPath>,
        /// What to change, and whether to go into folders.
        edit: AccessEdit,
    },
    /// Gives one item another name.
    Rename {
        /// What to rename.
        item: AbsPath,
        /// Its new name.
        name: NewName,
    },
    /// Makes an empty folder. A number is added to a name that is taken.
    CreateFolder {
        /// Where to make it.
        folder: AbsPath,
        /// Its name.
        name: NewName,
    },
    /// Makes an empty file, in the same way.
    CreateFile {
        /// Where to make it.
        folder: AbsPath,
        /// Its name.
        name: NewName,
    },
    /// Takes back what a job has done. Also used to do it again.
    Undo(Journal),
}
