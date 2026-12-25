//! The keys of git, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

/// Set on all of a history.
pub(crate) const HISTORY: &str = "GitHistory";
/// Set on its commits, but not on the search.
pub(crate) const COMMITS: &str = "GitCommits";

actions!(
    git,
    [
        PreviousCommit,
        NextCommit,
        PageUp,
        PageDown,
        FirstCommit,
        LastCommit,
        /// Shows what the chosen commit changed.
        OpenCommit,
        /// Moves the focus to the search field.
        SearchCommits,
        /// Goes back to the commits, all of them.
        LeaveSearch
    ]
);

/// Binds the keys. Call once at the start.
pub fn init(cx: &mut App) {
    let commits = Some(COMMITS);
    // The field would take this one for itself.
    let search = Some("GitHistory > Input");
    cx.bind_keys([
        KeyBinding::new("up", PreviousCommit, commits),
        KeyBinding::new("down", NextCommit, commits),
        KeyBinding::new("pageup", PageUp, commits),
        KeyBinding::new("pagedown", PageDown, commits),
        KeyBinding::new("home", FirstCommit, commits),
        KeyBinding::new("end", LastCommit, commits),
        KeyBinding::new("enter", OpenCommit, commits),
        KeyBinding::new(main_key!("f"), SearchCommits, Some(HISTORY)),
        KeyBinding::new("escape", LeaveSearch, search),
    ]);
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![ShortcutGroup {
        title: "The history of a repository",
        shortcuts: vec![
            Shortcut::new("Previous or next commit", PreviousCommit).and(NextCommit),
            Shortcut::new("A page up or down", PageUp).and(PageDown),
            Shortcut::new("First or last commit", FirstCommit).and(LastCommit),
            Shortcut::new("Show what a commit changed", OpenCommit),
            Shortcut::new("Search the commits", SearchCommits),
            Shortcut::new("Back to all commits", LeaveSearch),
        ],
    }]
}
