//! Gives keys to the page.
//!
//! Those that Onyx needs itself never arrive here. Letters with accents and scripts with
//! thousands of characters come from the input method as text, and are written as such.

use std::ops::Range;

use gpui_kit::{
    Bounds, Context, EntityInputHandler, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Pixels,
    Point, UTF16Selection, Window,
};
use onyx_web::{Held, Key, Order};

use super::WebView;

pub(super) const fn held(modifiers: Modifiers) -> Held {
    Held {
        control: modifiers.control,
        shift: modifiers.shift,
        alt: modifiers.alt,
        meta: modifiers.platform,
    }
}

/// What the web calls a key. `None` for one that writes nothing and has no name there.
fn key_of(stroke: &Keystroke) -> Option<Key> {
    let name = match stroke.key.as_str() {
        "enter" => "Enter",
        "backspace" => "Backspace",
        "tab" => "Tab",
        "escape" => "Escape",
        "delete" => "Delete",
        "insert" => "Insert",
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        "shift" => "Shift",
        "control" => "Control",
        "alt" => "Alt",
        "space" => return Some(Key::Writes(' ')),
        key => {
            let number = key.strip_prefix('f').and_then(|it| it.parse::<u8>().ok());
            if let Some(number) = number.filter(|it| (1..=12).contains(it)) {
                return Some(Key::Named(format!("F{number}")));
            }
            let typed = stroke
                .key_char
                .as_deref()
                .filter(|_| !stroke.modifiers.control);
            let mut letters = typed.unwrap_or(key).chars();
            let letter = letters.next()?;
            return letters.next().is_none().then_some(Key::Writes(letter));
        }
    };
    Some(Key::Named(name.into()))
}

impl WebView {
    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.question.is_some() {
            return self.answer_by_key(event, window, cx);
        }
        if self.composed.is_some() {
            return;
        }
        let Some(key) = key_of(&event.keystroke) else {
            return;
        };
        let modifiers = event.keystroke.modifiers;
        if (modifiers.control || modifiers.platform) && event.keystroke.key == "v" {
            self.send_clipboard(cx);
        }
        self.key(key, true, held(modifiers), cx);
        // Otherwise it would come as text as well.
        window.prevent_default();
        cx.stop_propagation();
    }

    pub(super) fn key_up(&mut self, event: &KeyUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(key) = key_of(&event.keystroke) {
            self.key(key, false, held(event.keystroke.modifiers), cx);
        }
    }

    fn key(&self, key: Key, down: bool, held: Held, cx: &Context<Self>) {
        self.send(Order::Key { key, down, held }, cx);
    }

    /// The engine has no way to the clipboard, so it gets the text just before it is needed.
    pub(super) fn send_clipboard(&self, cx: &Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|item| item.text());
        self.send(Order::Clipboard(text.unwrap_or_default()), cx);
    }

    /// As if the user had pressed Ctrl and this.
    pub(super) fn press_with_control(&self, letter: char, cx: &Context<Self>) {
        let held = Held {
            control: true,
            ..Held::default()
        };
        for down in [true, false] {
            self.key(Key::Writes(letter), down, held, cx);
        }
    }
}

/// The text is in the page, so there is nothing to tell about it here.
impl EntityInputHandler for WebView {
    fn text_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: 0..0,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let composed = self.composed.as_ref()?;
        Some(0..composed.encode_utf16().count())
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.composed = None;
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composed = None;
        for letter in text.chars() {
            for down in [true, false] {
                self.key(Key::Writes(letter), down, Held::default(), cx);
            }
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        self.composed = (!text.is_empty()).then(|| text.to_owned());
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(bounds)
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_the_names_of_the_web() {
        let key = |text: &'static str| key_of(&Keystroke::parse(text).unwrap());
        let named = |name: &str| Some(Key::Named(name.into()));
        assert_eq!(key("enter"), named("Enter"));
        assert_eq!(key("shift-left"), named("ArrowLeft"));
        assert_eq!(key("f11"), named("F11"));
        assert_eq!(key("f"), Some(Key::Writes('f')));
        assert_eq!(key("ctrl-c"), Some(Key::Writes('c')));
        assert_eq!(key("space"), Some(Key::Writes(' ')));
        assert_eq!(key("volumeup"), None);
    }
}
