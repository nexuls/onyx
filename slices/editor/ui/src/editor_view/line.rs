//! The field that asks for the number of a line.

use gpui_kit::component::input::{InputEvent, InputState, Position};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Focusable as _, Window};

use super::{EditorView, State};

impl EditorView {
    pub(super) fn ask_for_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.state, State::Open(_)) {
            return;
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Line"));
        window.focus(&input.focus_handle(cx), cx);
        let events = cx.subscribe_in(&input, window, |view, input, event, window, cx| {
            match event {
                InputEvent::PressEnter { .. } => {
                    let place = parse(&input.read(cx).value());
                    if let Some((line, column)) = place {
                        view.editor.update(cx, |editor, cx| {
                            editor.set_cursor_position(Position::new(line, column), window, cx);
                        });
                    }
                    view.close_line(window, cx);
                }
                // The user went on with something else.
                InputEvent::Blur => {
                    view.line = None;
                    cx.notify();
                }
                InputEvent::Change | InputEvent::Focus => {}
            }
        });
        self.line = Some((input, events));
        cx.notify();
    }

    pub(super) fn close_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.line = None;
        window.focus(&self.editor.focus_handle(cx), cx);
        cx.notify();
    }
}

/// Reads `12`, or `12:5` as compilers write it. People count from one.
fn parse(text: &str) -> Option<(u32, u32)> {
    let mut numbers = text.trim().splitn(2, ':').map(|number| {
        let number: u32 = number.trim().parse().ok()?;
        Some(number.saturating_sub(1))
    });
    let line = numbers.next()??;
    Some((line, numbers.next().flatten().unwrap_or(0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_counted_from_one() {
        for (text, place) in [
            ("12", Some((11, 0))),
            (" 3:5 ", Some((2, 4))),
            ("7:", Some((6, 0))),
            ("0", Some((0, 0))),
            ("", None),
            ("end", None),
        ] {
            assert_eq!(parse(text), place, "{text:?}");
        }
    }
}
