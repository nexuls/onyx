//! [`Habits`]: how files are named, opened and counted in every folder.
//!
//! Unlike the [`ViewSettings`](crate::ViewSettings) they never differ between folders.

/// What opens a file or folder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Opening {
    /// Two clicks. One only chooses.
    #[default]
    DoubleClick,
    /// One click, as on a page in a web browser.
    SingleClick,
}

onyx_fs::words!(Opening {
    Opening::DoubleClick => "double click",
    Opening::SingleClick => "single click",
});

onyx_fs::stored! {
    /// The choices of the user that hold in all folders.
    pub struct Habits in "folders.json", "The settings of folders" {
        /// Whether names of files are shown with what they end in.
        extensions: bool = true, "extensions";
        /// What opens a file or folder.
        opening: Opening = Opening::DoubleClick, "open with";
        /// Whether folders say how many entries they have.
        counts: bool = true, "item counts";
        /// Whether each folder keeps the way it was shown.
        remembers: bool = false, "remember views";
    }
}
