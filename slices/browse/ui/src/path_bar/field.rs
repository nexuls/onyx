//! The path as text to edit, with suggestions below it.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Entity, Subscription, Window, div};
use onyx_browse::parse_path_input;
use onyx_ui::tokens::button;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::suggestions::Suggestions;
use super::{PathBar, PathBarEvent};
use crate::actions::{NextSuggestion, PATH_FIELD, PreviousSuggestion, TakeSuggestion};

/// The text field that takes the place of the steps.
pub(super) struct Field {
    pub(super) input: Entity<InputState>,
    /// The text cannot be a path.
    refused: bool,
    pub(super) suggestions: Suggestions,
    _events: Subscription,
}

impl PathBar {
    /// Turns the steps into a text field.
    pub(crate) fn edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.folder.as_path().display().to_string();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text));
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        let events = cx.subscribe(&input, |bar, input, event, cx| match event {
            InputEvent::PressEnter { .. } => bar.accept(&input.read(cx).value(), cx),
            InputEvent::Blur => bar.close(cx),
            InputEvent::Change => {
                if let Some(field) = &mut bar.field {
                    field.refused = false;
                }
                bar.suggest(cx);
            }
            InputEvent::Focus => {}
        });
        self.field = Some(Field {
            input,
            refused: false,
            suggestions: Suggestions::default(),
            _events: events,
        });
        cx.notify();
    }

    fn accept(&mut self, text: &str, cx: &mut Context<Self>) {
        let marked = self.field.as_ref();
        let marked = marked.and_then(|field| field.suggestions.marked_folder());
        let typed = || parse_path_input(text, &self.folder, self.home.as_ref()).ok();
        match marked.or_else(typed) {
            Some(folder) => {
                self.field = None;
                cx.emit(PathBarEvent::Chosen(folder));
            }
            None => {
                if let Some(field) = &mut self.field {
                    field.refused = true;
                }
            }
        }
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        if self.field.take().is_some() {
            cx.emit(PathBarEvent::Closed);
            cx.notify();
        }
    }

    pub(super) fn draw_field(field: &Field, cx: &mut Context<Self>) -> AnyElement {
        let palette = cx.strata().palette();
        let input = Input::new(&field.input)
            .small()
            .min_h(button::BAR)
            .aria_label("Path")
            .when(field.refused, |input| {
                input.border_color(palette.danger.hsla())
            });
        div()
            .key_context(PATH_FIELD)
            .relative()
            .on_action(cx.listener(|bar, _: &PreviousSuggestion, _, cx| bar.mark(-1, cx)))
            .on_action(cx.listener(|bar, _: &NextSuggestion, _, cx| bar.mark(1, cx)))
            .on_action(cx.listener(|bar, _: &TakeSuggestion, window, cx| bar.take(window, cx)))
            .child(input)
            .children(Self::draw_suggestions(&field.suggestions, cx))
            .into_any_element()
    }
}
