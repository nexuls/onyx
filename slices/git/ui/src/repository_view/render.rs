//! Draws the part that is on screen.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Role, Window, div};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{Part, RepositoryView};
use crate::actions::{Commit, REPOSITORY, ReadAgain, ShowBranches, ShowStashes};
use crate::folder::Whereabouts;

impl Render for RepositoryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
            (Whereabouts::Nowhere, _) => Some(message(
                "nowhere",
                "This folder is in no git repository.",
                cx,
            )),
            (Whereabouts::In(_), Part::Changes) => Some(self.changes(cx)),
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
    fn changes(&self, cx: &Context<Self>) -> AnyElement {
        let files = if self.files.read(cx).is_empty() {
            message("no-changes", "Nothing has changed.", cx)
        } else {
            self.files.clone().into_any_element()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().flex_1().min_h_0().child(files))
            .child(self.commit.clone())
            .into_any_element()
    }
}

fn message(id: &'static str, words: &'static str, cx: &Context<RepositoryView>) -> AnyElement {
    let message = div()
        .id(id)
        .role(Role::Status)
        .aria_label(words)
        .child(words);
    div()
        .p(space::MEDIUM)
        .text_sm()
        .text_center()
        .text_color(cx.strata().palette().muted.hsla())
        .child(message.test_support())
        .into_any_element()
}
