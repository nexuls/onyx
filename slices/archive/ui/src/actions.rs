//! The commands for archives, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

/// Set on the card with a question.
pub(crate) const ASK: &str = "ArchiveAsk";

/// Set on the card for a new archive.
pub(crate) const COMPRESS: &str = "Compress";

/// Set on the list of what is in an archive.
pub(crate) const INSIDE: &str = "InArchive";

/// Set around that and the fields above it.
pub(crate) const ARCHIVE: &str = "Archive";

actions!(
    archives,
    [
        /// Unpacks the chosen archives beside them.
        ExtractHere,
        /// The same, but always into a folder with the name of the archive.
        ExtractToFolder,
        /// Leaves a question without an answer.
        LeaveArchive,
        /// Asks how to pack the chosen files.
        Compress,
        /// Makes no archive after all.
        LeaveCompressing,
        /// Shows what is in a file that is an archive, whatever usually opens it.
        LookInside,
        /// Goes into the folder, or shows the file.
        OpenThing,
        /// Goes to the folder around this one.
        LeaveFolder,
        NextThing,
        PreviousThing,
        /// Chooses one more.
        AlsoNext,
        AlsoPrevious,
        NextPage,
        PreviousPage,
        FirstThing,
        LastThing,
        ChooseAll,
        /// Keeps what is chosen, to paste it into a folder.
        CopyThings,
        FindInArchive,
        /// Ends finding, or asking for the password.
        LeaveField,
        ReadAgain
    ]
);

/// Binds the keys. Call once at the start. `lists` are where files are chosen.
pub fn init(lists: &[&'static str], cx: &mut App) {
    for list in lists {
        cx.bind_keys([
            KeyBinding::new(main_key!("shift-e"), ExtractHere, Some(list)),
            KeyBinding::new(main_key!("alt-e"), ExtractToFolder, Some(list)),
            KeyBinding::new(main_key!("alt-c"), Compress, Some(list)),
            KeyBinding::new(main_key!("alt-i"), LookInside, Some(list)),
        ]);
    }
    let inside = Some(INSIDE);
    cx.bind_keys([
        KeyBinding::new("escape", LeaveArchive, Some(ASK)),
        KeyBinding::new("escape", LeaveCompressing, Some(COMPRESS)),
        KeyBinding::new("escape", LeaveField, Some(ARCHIVE)),
        KeyBinding::new(main_key!("f"), FindInArchive, Some(ARCHIVE)),
        KeyBinding::new(main_key!("shift-e"), ExtractHere, Some(ARCHIVE)),
        KeyBinding::new("f5", ReadAgain, Some(ARCHIVE)),
        KeyBinding::new("enter", OpenThing, inside),
        KeyBinding::new("backspace", LeaveFolder, inside),
        KeyBinding::new("alt-up", LeaveFolder, inside),
        KeyBinding::new("down", NextThing, inside),
        KeyBinding::new("up", PreviousThing, inside),
        KeyBinding::new("shift-down", AlsoNext, inside),
        KeyBinding::new("shift-up", AlsoPrevious, inside),
        KeyBinding::new("pagedown", NextPage, inside),
        KeyBinding::new("pageup", PreviousPage, inside),
        KeyBinding::new("home", FirstThing, inside),
        KeyBinding::new("end", LastThing, inside),
        KeyBinding::new(main_key!("a"), ChooseAll, inside),
        KeyBinding::new(main_key!("c"), CopyThings, inside),
    ]);
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![
        ShortcutGroup {
            title: "Archives",
            shortcuts: vec![
                Shortcut::new("Extract here", ExtractHere),
                Shortcut::new("Extract to a new folder", ExtractToFolder),
                Shortcut::new("Compress", Compress),
                Shortcut::new("Look inside", LookInside),
                Shortcut::new("Make no archive after all", LeaveCompressing),
                Shortcut::new("Leave the question of an archive", LeaveArchive),
            ],
        },
        ShortcutGroup {
            title: "Inside an archive",
            shortcuts: vec![
                Shortcut::new("Open the folder or file", OpenThing),
                Shortcut::new("Go to the folder around", LeaveFolder),
                Shortcut::new("Next and previous", NextThing).and(PreviousThing),
                Shortcut::new("Choose more", AlsoNext).and(AlsoPrevious),
                Shortcut::new("A page on and back", NextPage).and(PreviousPage),
                Shortcut::new("First and last", FirstThing).and(LastThing),
                Shortcut::new("Choose all", ChooseAll),
                Shortcut::new("Copy, to paste into a folder", CopyThings),
                Shortcut::new("Find by name", FindInArchive),
                Shortcut::new("Leave the field", LeaveField),
                Shortcut::new("Read the archive again", ReadAgain),
            ],
        },
    ]
}
