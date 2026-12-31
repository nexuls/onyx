//! Finds things by a part of their name, in the folder on screen and all below it.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, SharedString, Subscription, Window};

use super::ArchiveView;
use super::choosing::Chosen;

pub(super) struct Find {
    pub(super) input: Entity<InputState>,
    /// What the rows show now.
    pub(super) words: SharedString,
    _events: Subscription,
}

impl ArchiveView {
    pub(super) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.locked.is_some() {
            return;
        }
        let find = self.find.get_or_insert_with(|| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder("Find by name"));
            let events = cx.subscribe_in(&input, window, |view, input, event, window, cx| {
                match event {
                    InputEvent::Change => {
                        let words = input.read(cx).value();
                        view.find_words(words, cx);
                    }
                    // On to what was found.
                    InputEvent::PressEnter { .. } => {
                        window.focus(&view.focus, cx);
                        if let Some(first) = view.rows.first() {
                            view.chosen.put_cursor(*first);
                        }
                        cx.notify();
                    }
                    InputEvent::Focus | InputEvent::Blur => {}
                }
            });
            Find {
                input,
                words: SharedString::default(),
                _events: events,
            }
        });
        find.input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    fn find_words(&mut self, words: SharedString, cx: &mut Context<Self>) {
        if let Some(find) = &mut self.find
            && find.words != words
        {
            find.words = words;
            self.chosen = Chosen::default();
            self.arrange();
            cx.notify();
        }
    }

    /// Closes the field on top.
    pub(super) fn leave_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.leave_password(window, cx) {
            return;
        }
        if self.find.take().is_some() {
            self.arrange();
            window.focus(&self.focus, cx);
            cx.notify();
        } else {
            // Whoever is around may do something with it.
            cx.propagate();
        }
    }
}
