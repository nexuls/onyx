//! The field that asks for the number of a page.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, FocusHandle, Focusable as _, Subscription, Window};

use super::DocumentView;

pub(super) struct Going {
    pub(super) input: Entity<InputState>,
    _events: Subscription,
}

impl Going {
    pub(super) fn focus(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl DocumentView {
    pub(super) fn ask_for_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Page"));
        window.focus(&input.focus_handle(cx), cx);
        let events = cx.subscribe_in(&input, window, |view, input, event, window, cx| {
            match event {
                InputEvent::PressEnter { .. } => {
                    let page = parse(&input.read(cx).value());
                    if let Some(page) = page {
                        view.go_to_page(page, cx);
                    }
                    view.close_field(window, cx);
                }
                // The user went on with something else.
                InputEvent::Blur => {
                    view.going = None;
                    cx.notify();
                }
                InputEvent::Change | InputEvent::Focus => {}
            }
        });
        self.going = Some(Going {
            input,
            _events: events,
        });
        cx.notify();
    }

    /// Puts away the field that has the keys.
    pub(super) fn close_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.going.take().is_none() {
            self.find = None;
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }
}

/// People count from one.
fn parse(text: &str) -> Option<usize> {
    let number: usize = text.trim().parse().ok()?;
    Some(number.saturating_sub(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_counted_from_one() {
        for (text, page) in [(" 12 ", Some(11)), ("0", Some(0)), ("", None), ("iv", None)] {
            assert_eq!(parse(text), page, "{text:?}");
        }
    }
}
