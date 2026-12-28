//! Gives keys and text to the shell.
//!
//! Keys that type a character do not come as keys but as text, since only the
//! system knows about layouts, accents and scripts with thousands of characters.

use std::ops::Range;

use gpui_kit::{Bounds, ClipboardItem, Context, EntityInputHandler, KeyDownEvent, Pixels};
use gpui_kit::{UTF16Selection, Window};
use onyx_terminal::{Held, Press};

use super::TerminalView;

impl TerminalView {
    pub(super) fn press(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.keep_cursor();
        let stroke = &event.keystroke;
        let held = stroke.modifiers;
        // Alt and Control together are how some keyboards reach a character, as
        // is Option on macOS.
        let reaches = held.alt && (held.control || cfg!(target_os = "macos"));
        let types = event.prefer_character_input || (reaches && stroke.key_char.is_some());
        if held.platform || types || self.composed.is_some() {
            return;
        }
        let press = Press {
            key: &stroke.key,
            held: Held {
                shift: held.shift,
                alt: held.alt,
                control: held.control,
            },
        };
        let known = self.typing().is_some_and(|terminal| terminal.press(press));
        if known {
            // Otherwise the key would type something as well.
            window.prevent_default();
            cx.stop_propagation();
            self.stale = true;
            cx.notify();
        }
    }

    pub(super) fn copy(&self, cx: &mut Context<Self>) {
        if let Some(text) = self.terminal().and_then(onyx_terminal::Terminal::selected) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    pub(super) fn paste_clipboard(&mut self, cx: &mut Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|item| item.text());
        if let Some(text) = text {
            self.paste_text(&text, cx);
        }
    }

    pub(super) fn paste_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(terminal) = self.typing() {
            terminal.paste(text);
        }
        self.stale = true;
        cx.notify();
    }
}

/// There is no text to edit here, only a place where new text goes.
impl EntityInputHandler for TerminalView {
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
        // Without one, macOS shows no window to choose characters from.
        Some(UTF16Selection {
            range: 0..0,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let composed = self.composed.as_ref()?;
        Some(0..composed.encode_utf16().count())
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.composed = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composed = None;
        if let Some(terminal) = self.typing().filter(|_| !text.is_empty()) {
            terminal.type_text(text);
        }
        self.stale = true;
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composed = (!text.is_empty()).then(|| text.to_owned().into());
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let cursor = self.screen.cursor.as_ref()?;
        let grid = self.grid.as_ref()?;
        Some(grid.cells(cursor.row, cursor.column, cursor.columns))
    }

    fn character_index_for_point(
        &mut self,
        _: gpui_kit::Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}
