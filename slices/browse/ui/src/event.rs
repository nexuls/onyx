//! What a browse view tells the rest of the app.

use onyx_core::{AbsPath, NewName};

/// Something happened that the view does not handle itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowseEvent {
    /// The view shows another folder now.
    FolderChanged,
    /// The user changed how folders are shown.
    SettingsChanged,
    /// The user opened a file.
    FileOpened(AbsPath),
    /// The user wants a folder in a new tab.
    NewTabWanted(AbsPath),
    /// The user typed a new name.
    RenameWanted {
        /// What to rename.
        item: AbsPath,
        /// Its new name.
        name: NewName,
    },
}
