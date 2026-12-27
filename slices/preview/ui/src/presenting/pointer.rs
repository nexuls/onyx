//! Hides the pointer of the mouse.

use gpui_kit::{App, Keystroke, Modifiers, Window};

/// Until it moves again. GPUI hides it only when a key is pressed that writes something, so
/// this presses one that no keyboard has.
pub(super) fn hide_pointer(window: &Window, cx: &mut App) {
    // Not while a view is being changed, since it hears of the key.
    window.defer(cx, |window, cx| {
        let key = Keystroke {
            modifiers: Modifiers::default(),
            key: "onyx-hide-pointer".into(),
            key_char: Some(String::new()),
        };
        window.dispatch_keystroke(key, cx);
    });
}
