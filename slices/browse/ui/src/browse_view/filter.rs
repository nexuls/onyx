//! The filter field: narrows the folder to names that contain a text.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext as _, Context, Entity, Subscription, Window};
use onyx_browse::Filter;

use super::BrowseView;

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
}
