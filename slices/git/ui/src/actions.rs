//! The keys of git, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

/// Set on all of a history.
pub(crate) const HISTORY: &str = "GitHistory";
/// Set on a list of changed files. The app adds keys of other slices here.
pub const FILES: &str = "GitFiles";
/// Set on a page about a change, with its list and its diff.
pub(crate) const CHANGES: &str = "GitChanges";
/// Set on the message of the next commit.
pub(crate) const MESSAGE: &str = "GitMessage";
/// Set on all of a repository.
pub const REPOSITORY: &str = "GitRepository";
/// Set on the list of branches, with its field.
pub(crate) const BRANCHES: &str = "GitBranches";
/// Set on what was put aside, with its field.
pub(crate) const STASHES: &str = "GitStashes";
/// Set on the insight of a repository.
pub(crate) const INSIGHT: &str = "GitInsight";
/// Set on its list of people.
pub(crate) const PEOPLE: &str = "GitPeople";
/// Set on a diff.
pub(crate) const DIFF: &str = "GitDiff";
/// Set on its commits, but not on the search.
pub(crate) const COMMITS: &str = "GitCommits";

actions!(
    git,
    [
        /// Shows the changes and the history of the repository around here.
        OpenRepository,
        /// Shows who wrote the repository around here, in what and when.
        OpenInsight,
        /// Shows the commits that changed what is chosen.
        ShowHistory,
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
        LeaveSearch,
        LineUp,
        LineDown,
        ToStart,
        ToEnd,
        LookLeft,
        LookRight,
        PreviousFile,
        NextFile,
        PreviousChange,
        NextChange,
        /// Hides the lines of a file, or shows them again.
        FoldFile,
        /// Opens a changed file to work with it.
        OpenFile,
        /// Chooses one more line, or one less.
        ChooseUp,
        ChooseDown,
        CopyLines,
        /// Puts the chosen lines, or else the change at hand, into the next commit.
        StageLines,
        /// Takes them out again.
        UnstageLines,
        /// Forgets which lines were chosen.
        Unchoose,
        PreviousEntry,
        NextEntry,
        FirstEntry,
        LastEntry,
        OpenEntry,
        /// Puts the change of a file into the next commit, or takes it out again.
        StageEntry,
        /// Throws the change of a file away, into the trash.
        DiscardEntry,
        /// Commits what is staged.
        Commit,
        /// Shows the branches, or goes back from there.
        ShowBranches,
        /// Shows what was put aside, or goes back from there.
        ShowStashes,
        /// Gives a branch another name.
        RenameEntry,
        /// Leaves a name, a search or the list, one after the other.
        GoBack,
        /// Reads everything from git again.
        ReadAgain
    ]
);

/// Binds the keys. Call once at the start.
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(main_key!("alt-g"), OpenRepository, None),
        KeyBinding::new(main_key!("shift-h"), ShowHistory, None),
        KeyBinding::new(main_key!("alt-i"), OpenInsight, None),
    ]);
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
    let diff = Some(DIFF);
    cx.bind_keys([
        KeyBinding::new("up", LineUp, diff),
        KeyBinding::new("down", LineDown, diff),
        KeyBinding::new("pageup", PageUp, diff),
        KeyBinding::new("pagedown", PageDown, diff),
        KeyBinding::new("home", ToStart, diff),
        KeyBinding::new("end", ToEnd, diff),
        KeyBinding::new("left", LookLeft, diff),
        KeyBinding::new("right", LookRight, diff),
        KeyBinding::new("alt-up", PreviousFile, diff),
        KeyBinding::new("alt-down", NextFile, diff),
        KeyBinding::new("shift-f7", PreviousChange, diff),
        KeyBinding::new("f7", NextChange, diff),
        KeyBinding::new("space", FoldFile, diff),
        KeyBinding::new("enter", OpenFile, diff),
        KeyBinding::new("shift-up", ChooseUp, diff),
        KeyBinding::new("shift-down", ChooseDown, diff),
        KeyBinding::new(main_key!("c"), CopyLines, diff),
        KeyBinding::new("s", StageLines, diff),
        KeyBinding::new("u", UnstageLines, diff),
        KeyBinding::new("escape", Unchoose, diff),
    ]);
    // Also while the list beside a diff has the keys.
    let changes = Some(CHANGES);
    cx.bind_keys([
        KeyBinding::new("alt-up", PreviousFile, changes),
        KeyBinding::new("alt-down", NextFile, changes),
        KeyBinding::new("shift-f7", PreviousChange, changes),
        KeyBinding::new("f7", NextChange, changes),
        KeyBinding::new("s", StageLines, changes),
        KeyBinding::new("u", UnstageLines, changes),
        KeyBinding::new("f5", ReadAgain, changes),
        KeyBinding::new("f5", ReadAgain, Some(REPOSITORY)),
        KeyBinding::new("f5", ReadAgain, Some(HISTORY)),
    ]);
    let files = Some(FILES);
    // As for moving files to the trash.
    let discard = if cfg!(target_os = "macos") {
        "cmd-backspace"
    } else {
        "delete"
    };
    cx.bind_keys([
        KeyBinding::new("up", PreviousEntry, files),
        KeyBinding::new("down", NextEntry, files),
        KeyBinding::new("pageup", PageUp, files),
        KeyBinding::new("pagedown", PageDown, files),
        KeyBinding::new("home", FirstEntry, files),
        KeyBinding::new("end", LastEntry, files),
        KeyBinding::new("enter", OpenEntry, files),
        KeyBinding::new("space", StageEntry, files),
        KeyBinding::new(discard, DiscardEntry, files),
    ]);
    bind_insight(cx);
    let repository = Some(REPOSITORY);
    cx.bind_keys([
        KeyBinding::new(main_key!("alt-b"), ShowBranches, repository),
        KeyBinding::new(main_key!("alt-s"), ShowStashes, repository),
    ]);
    // The field has the keys, but only one line for them.
    let branches = Some("GitBranches > Input");
    cx.bind_keys([
        KeyBinding::new("up", PreviousEntry, branches),
        KeyBinding::new("down", NextEntry, branches),
        KeyBinding::new("f2", RenameEntry, branches),
        KeyBinding::new("escape", GoBack, branches),
    ]);
    let stashes = Some(STASHES);
    cx.bind_keys([
        KeyBinding::new("up", PreviousEntry, stashes),
        KeyBinding::new("down", NextEntry, stashes),
        KeyBinding::new("enter", OpenEntry, stashes),
        KeyBinding::new("escape", GoBack, stashes),
        KeyBinding::new("down", NextEntry, Some("GitStashes > Input")),
        KeyBinding::new("escape", GoBack, Some("GitStashes > Input")),
    ]);
    // The field would start a new line.
    let message = Some("GitMessage > Input");
    cx.bind_keys([
        KeyBinding::new(main_key!("enter"), Commit, message),
        KeyBinding::new(main_key!("enter"), Commit, files),
    ]);
}

fn bind_insight(cx: &mut App) {
    let people = Some(PEOPLE);
    cx.bind_keys([
        KeyBinding::new("up", PreviousEntry, people),
        KeyBinding::new("down", NextEntry, people),
        KeyBinding::new("home", FirstEntry, people),
        KeyBinding::new("end", LastEntry, people),
        KeyBinding::new("f5", ReadAgain, Some(INSIGHT)),
    ]);
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![
        ShortcutGroup {
            title: "Git",
            shortcuts: vec![
                Shortcut::new("Show the changes and the history", OpenRepository),
                Shortcut::new("Show who wrote it, in what and when", OpenInsight),
                Shortcut::new("Show the history of the chosen file or folder", ShowHistory),
                Shortcut::new("Read everything again", ReadAgain),
                Shortcut::new("Previous or next changed file or person", PreviousEntry)
                    .and(NextEntry),
                Shortcut::new("First or last changed file or person", FirstEntry).and(LastEntry),
                Shortcut::new("Show what changed in the file", OpenEntry),
                Shortcut::new("Stage the file, or take it back", StageEntry),
                Shortcut::new("Discard the changes of the file", DiscardEntry),
                Shortcut::new("Commit what is staged", Commit),
                Shortcut::new("Show the branches, or go back", ShowBranches),
                Shortcut::new("Put changes aside, or go back", ShowStashes),
                Shortcut::new("Rename the chosen branch", RenameEntry),
                Shortcut::new("Leave the branches, or what was put aside", GoBack),
            ],
        },
        ShortcutGroup {
            title: "Changed files",
            shortcuts: vec![
                Shortcut::new("Up or down", LineUp).and(LineDown),
                Shortcut::new("Start or end", ToStart).and(ToEnd),
                Shortcut::new("Left or right in long lines", LookLeft).and(LookRight),
                Shortcut::new("Previous or next file", PreviousFile).and(NextFile),
                Shortcut::new("Previous or next change", PreviousChange).and(NextChange),
                Shortcut::new("Fold or unfold the file", FoldFile),
                Shortcut::new("Open the file", OpenFile),
                Shortcut::new("Choose lines upwards or downwards", ChooseUp).and(ChooseDown),
                Shortcut::new("Copy the chosen lines", CopyLines),
                Shortcut::new("Choose no lines", Unchoose),
                Shortcut::new("Stage the chosen lines or the change", StageLines),
                Shortcut::new("Take them back", UnstageLines),
            ],
        },
        ShortcutGroup {
            title: "The history of a repository",
            shortcuts: vec![
                Shortcut::new("Previous or next commit", PreviousCommit).and(NextCommit),
                Shortcut::new("A page up or down", PageUp).and(PageDown),
                Shortcut::new("First or last commit", FirstCommit).and(LastCommit),
                Shortcut::new("Show what a commit changed", OpenCommit),
                Shortcut::new("Search the commits", SearchCommits),
                Shortcut::new("Back to all commits", LeaveSearch),
            ],
        },
    ]
}
