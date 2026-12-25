//! What a browse view tells the rest of the app.

use onyx_core::{AbsPath, NewName};
use onyx_ui::FileDrop;

/// Something happened that the view does not handle itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowseEvent {
    /// The view shows another folder now.
    FolderChanged,
    /// The user asked to look again. The view has done so for the files.
    Refreshed,
    /// The user changed how folders are shown.
    SettingsChanged,
    /// The user opened a file.
    FileOpened(AbsPath),
    /// The user pressed the name of the branch.
    BranchPressed,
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
