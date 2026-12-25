//! The keys of the terminal, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, NoAction, actions};
use onyx_ui::{Shortcut, ShortcutGroup};

/// Set on the whole view. Keys that a shell needs must do nothing else here.
pub const CONTEXT: &str = "Terminal";

actions!(
    terminal,
    [
        /// Opens a terminal in a tab, in the folder on screen.
        OpenShell,
        /// Copies the chosen text.
        CopyText,
        /// Types what is on the clipboard.
        PasteText,
        /// Chooses all text, also what is above the screen.
        SelectEverything,
        /// Shows older lines.
        LookBack,
        /// Shows newer lines.
        LookForward
    ]
);

/// Binds the keys. Call once at the start.
pub fn init(cx: &mut App) {
    let terminal = Some(CONTEXT);
    let mac = cfg!(target_os = "macos");
    // Without Shift, these mean something to every shell. Command does not.
    let key = |mac_key, key| if mac { mac_key } else { key };
    cx.bind_keys([
        KeyBinding::new("f4", OpenShell, None),
        KeyBinding::new(key("cmd-c", "ctrl-shift-c"), CopyText, terminal),
        KeyBinding::new(key("cmd-v", "ctrl-shift-v"), PasteText, terminal),
        KeyBinding::new("shift-insert", PasteText, terminal),
        KeyBinding::new(key("cmd-a", "ctrl-shift-a"), SelectEverything, terminal),
        KeyBinding::new("shift-pageup", LookBack, terminal),
        KeyBinding::new("shift-pagedown", LookForward, terminal),
    ]);
    // Otherwise they would move the focus.
    cx.bind_keys(["tab", "shift-tab"].map(|key| KeyBinding::new(key, NoAction, terminal)));
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![ShortcutGroup {
        title: "Terminal",
        shortcuts: vec![
            Shortcut::new("Open a terminal here", OpenShell),
            Shortcut::new("Copy the chosen text", CopyText),
            Shortcut::new("Paste", PasteText),
            Shortcut::new("Select everything", SelectEverything),
            Shortcut::new("Look back or forward", LookBack).and(LookForward),
        ],
    }]
}
