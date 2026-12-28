//! The filter field, which narrows the folder to names that contain a text, and finding a
//! name by typing its first letters.

use std::time::Instant;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext as _, Context, Entity, KeyDownEvent, ScrollStrategy, Subscription, Window,
};
use onyx_browse::{Click, Filter};

use super::BrowseView;
use crate::typing::Find;
use crate::{BrowseEvent, Means};

pub(super) struct FilterField {
    pub(super) input: Entity<InputState>,
    _events: Subscription,
}

impl BrowseView {
    pub(super) fn open_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.filter.get_or_insert_with(|| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder("Filter this folder"));
            let events = cx.subscribe_in(&input, window, |view, input, event, window, cx| {
                match event {
                    InputEvent::Change => {
                        view.options.filter = Filter::new(&input.read(cx).value());
                        view.feed.set_options(view.options.clone());
                    }
                    // On to the results.
                    InputEvent::PressEnter { .. } => window.focus(&view.focus, cx),
                    InputEvent::Focus | InputEvent::Blur => {}
                }
            });
            FilterField {
                input,
                _events: events,
            }
        });
        field.input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub(super) fn close_filter(&mut self, cx: &mut Context<Self>) {
        if self.filter.take().is_some() {
            self.options.filter = Filter::default();
            self.feed.set_options(self.options.clone());
            cx.notify();
        }
    }

    /// A letter jumps to the next name that starts with it.
    pub(super) fn type_to_find(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The header lies in the list, but its keys are its own.
        if !self.focus.is_focused(window) {
            return;
        }
        let Self {
            typing,
            screen,
            selection,
            ..
        } = self;
        let super::Screen::Showing(snapshot) = screen else {
            return;
        };
        let Some(rows) = snapshot.listing.rows() else {
            return;
        };
        let Some(find) = typing.press(&event.keystroke, Instant::now()) else {
            return;
        };
        let cursor = selection.cursor().and_then(|row| rows.locate(row).ok());
        let found = match find {
            Find::Here(text) => rows.find(text, cursor.unwrap_or(0)),
            Find::Next(text) => rows.find(text, cursor.map_or(0, |cursor| cursor + 1)),
        };
        if let Some(position) = found {
            selection.click(rows, position, Click::Only);
            self.reveal(position, ScrollStrategy::Center);
            self.update_status();
            cx.emit(BrowseEvent::Chosen(Means::Keys));
            cx.notify();
        }
        cx.stop_propagation();
    }
}
