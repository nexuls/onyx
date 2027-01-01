//! The commands of a browser tab, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, NoAction, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

/// Set on the whole tab.
pub const BROWSER: &str = "Browser";

/// Set on the page itself. All keys that mean nothing to Onyx go to the page.
pub(crate) const PAGE: &str = "BrowserPage";

actions!(
    browser,
    [
        /// Goes to the page before.
        GoBack,
        /// Goes to the page after.
        GoForward,
        /// Loads the page again.
        LoadAgain,
        /// Puts the cursor into the address field.
        EditAddress,
        FindOnPage,
        /// Ends finding, or lets go of the address field.
        LeaveField,
        Enlarge,
        Reduce,
        /// Shows the page in its usual size.
        UsualSize,
        /// Hands the page to the browser that the system uses.
        OpenOutside,
        /// Shows the text that the page is made of.
        EditSource
    ]
);

/// Binds the keys. Call once at the start.
pub fn init(cx: &mut App) {
    let browser = Some(BROWSER);
    cx.bind_keys([
        KeyBinding::new("alt-left", GoBack, browser),
        KeyBinding::new("alt-right", GoForward, browser),
        KeyBinding::new("f5", LoadAgain, browser),
        KeyBinding::new(main_key!("r"), LoadAgain, browser),
        KeyBinding::new(main_key!("l"), EditAddress, browser),
        KeyBinding::new(main_key!("f"), FindOnPage, browser),
        KeyBinding::new("escape", LeaveField, Some("Browser > Input")),
        KeyBinding::new(main_key!("="), Enlarge, browser),
        KeyBinding::new(main_key!("+"), Enlarge, browser),
        KeyBinding::new(main_key!("-"), Reduce, browser),
        KeyBinding::new(main_key!("0"), UsualSize, browser),
        KeyBinding::new(main_key!("shift-o"), OpenOutside, browser),
        KeyBinding::new(main_key!("e"), EditSource, browser),
    ]);
    // Otherwise they would move the focus out of the page.
    cx.bind_keys(["tab", "shift-tab"].map(|key| KeyBinding::new(key, NoAction, Some(PAGE))));
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![ShortcutGroup {
        title: "Browser",
        shortcuts: vec![
            Shortcut::new("Page before and after", GoBack).and(GoForward),
            Shortcut::new("Load the page again", LoadAgain),
            Shortcut::new("Write an address", EditAddress),
            Shortcut::new("Find on the page", FindOnPage),
            Shortcut::new("Leave the field", LeaveField),
            Shortcut::new("Larger and smaller", Enlarge).and(Reduce),
            Shortcut::new("Usual size", UsualSize),
            Shortcut::new("Open in the default browser", OpenOutside),
            Shortcut::new("Edit the source of the page", EditSource),
        ],
    }]
}
