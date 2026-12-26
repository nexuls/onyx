//! Draws the part that is on screen.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Focusable as _, Role, SharedString, Window, div};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{Part, RepositoryView};
use crate::actions::{Commit, REPOSITORY, ReadAgain, ShowBranches, ShowStashes};
use crate::folder::Whereabouts;
use crate::words;

impl Render for RepositoryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // An empty list is not drawn, and the keys that it had would do nothing.
        let files = self.files.read(cx);
        if files.is_empty() && files.focus_handle(cx).is_focused(window) {
            let focus = self.focus.clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        if self.part == Part::History {
            self.catch_up(cx);
        }
        let palette = cx.strata().palette();
        let whereabouts = self.model.read(cx).whereabouts();
        let (bar, unfinished) = match &whereabouts {
            Whereabouts::In(model) => (self.bar(model, cx), self.unfinished(model, cx)),
            Whereabouts::Unknown | Whereabouts::Nowhere => (None, None),
        };
        let content = match (whereabouts, self.part) {
            (Whereabouts::In(_), _) if let Some(over) = &self.over => {
                Some(over.view().into_any_element())
            }
            (Whereabouts::Unknown, _) => None,
            // Nothing else would tell why there is no branch, and no change either.
            (Whereabouts::In(model), part) if let Some(error) = model.read(cx).failure() => {
                let words = message("failure", words::failure(error), cx);
                Some(match part {
                    Part::Changes => self.changes(words),
                    Part::History => words,
                })
            }
            (Whereabouts::Nowhere, _) => Some(message(
                "nowhere",
                "This folder is in no git repository.",
                cx,
            )),
            (Whereabouts::In(_), Part::Changes) => {
                let files = if self.files.read(cx).is_empty() {
                    message("no-changes", "Nothing has changed.", cx)
                } else {
                    self.files.clone().into_any_element()
                };
                Some(self.changes(files))
            }
            (Whereabouts::In(_), Part::History) => Some(self.history.clone().into_any_element()),
        };
        div()
            .id("repository")
            .role(Role::Group)
            .aria_label("Repository")
            .test_support()
            .key_context(REPOSITORY)
            .track_focus(&self.focus)
            .on_action(cx.listener(|view, _: &ReadAgain, _, cx| view.refresh(cx)))
            .on_action(cx.listener(|view, _: &ShowBranches, window, cx| {
                view.toggle_branches(window, cx);
            }))
            .on_action(cx.listener(|view, _: &ShowStashes, window, cx| {
                view.toggle_stashes(window, cx);
            }))
            .on_action(cx.listener(|view, _: &Commit, _, cx| {
                view.commit.update(cx, |commit, cx| commit.commit(cx));
            }))
            .size_full()
            .overflow_hidden()
            .text_color(palette.text.hsla())
            .flex()
            .flex_col()
            .children(bar)
            .children(unfinished)
            .child(div().flex_1().min_h_0().children(content))
    }
}

impl RepositoryView {
    /// The files, with the next commit at the bottom.
    fn changes(&self, files: AnyElement) -> AnyElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().flex_1().min_h_0().child(files))
            .child(self.commit.clone())
            .into_any_element()
    }
}

fn message(
    id: &'static str,
    words: impl Into<SharedString>,
    cx: &Context<RepositoryView>,
) -> AnyElement {
    let words = words.into();
    let message = div()
        .id(id)
        .role(Role::Status)
        .aria_label(words.clone())
        .child(words);
    div()
        .p(space::MEDIUM)
        .text_sm()
        .text_center()
        .text_color(cx.strata().palette().muted.hsla())
        .child(message.test_support())
        .into_any_element()
}
