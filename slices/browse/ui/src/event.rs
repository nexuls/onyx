//! What a browse view tells the rest of the app.

use onyx_core::{AbsPath, NewName};
use onyx_ui::FileDrop;

/// How something was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Means {
    /// By a click, and a second one on the same place may follow.
    Mouse,
    /// By keys, or by a command.
    Keys,
}

/// Something happened that the view does not handle itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowseEvent {
    /// The view shows another folder now.
    FolderChanged,
    /// Other files are chosen, or the same again.
    Chosen(Means),
    /// The files in the folder have changed, and with them perhaps what is chosen.
    FilesChanged,
    /// The files and what is beside them have more or less room than before.
    Resized,
    /// The user asked to look again. The view has done so for the files.
    Refreshed,
    /// The user changed how folders are shown.
    SettingsChanged,
    /// The user opened a file.
    FileOpened(AbsPath),
    /// The user wants a file in a new tab, but stays here.
    FileOpenedBehind(AbsPath),
    /// The user wants to see a file or folder for a moment.
    LookWanted,
    /// The user wants a folder in a new tab.
    NewTabWanted(AbsPath),
    /// The user dropped files on a folder.
    FilesDropped {
        /// What was dropped.
        files: FileDrop,
        /// The folder that takes them.
        into: AbsPath,
    },
    /// The user typed a new name.
    RenameWanted {
        /// What to rename.
        item: AbsPath,
        /// Its new name.
        name: NewName,
    },
}
