//! Draws the view and connects its commands.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Role, SharedString, Window, div};
use onyx_ui::components::Loader;
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::choosing::{How, Step};
use super::{ArchiveView, Around, State};
use crate::actions::{self, ARCHIVE};

impl Render for ArchiveView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = div()
            .id("archive")
            .key_context(ARCHIVE)
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.strata().palette().sheet.hsla());
        with_commands(view, cx)
            .child(self.bar(cx))
            .children(self.find_row(cx))
            .child(self.body(window, cx))
            .children((!self.has_failed()).then(|| self.foot(cx)))
    }
}

impl ArchiveView {
    fn body(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        if let Some(locked) = &self.locked {
            return Self::password_field(locked, cx).into_any_element();
        }
        match &self.state {
            State::Reading { .. } if self.about.is_none() => div()
                .flex_1()
                .min_h_0()
                .child(Loader::new("archive-loader").words("Reading the archive"))
                .into_any_element(),
            State::Failed(words) => message(words.clone(), Role::Alert, cx).into_any_element(),
            State::Ready(_) | State::Locked if self.rows.is_empty() => {
                let is_finding = self.find.is_some();
                let words = if is_finding {
                    "Nothing here has such a name."
                } else {
                    "Nothing is in here."
                };
                message(words.into(), Role::Status, cx).into_any_element()
            }
            State::Reading { .. } | State::Ready(_) | State::Locked => self.list(window, cx),
        }
    }
}

fn message(words: SharedString, role: Role, cx: &Context<ArchiveView>) -> Div {
    let muted = cx.strata().palette().muted.hsla();
    let line = div()
        .id("archive-message")
        .role(role)
        .aria_label(words.clone())
        .test_support()
        .text_center()
        .text_sm()
        .text_color(muted)
        .child(words);
    div()
        .flex_1()
        .min_h_0()
        .p(space::MEDIUM)
        .flex()
        .items_center()
        .justify_center()
        .child(line)
}

fn with_commands<E: InteractiveElement>(element: E, cx: &Context<ArchiveView>) -> E {
    /// Commands that move the cursor.
    macro_rules! steps {
        ($element:expr, $($action:ident => $step:expr, $how:ident;)*) => {
            $element$(.on_action(cx.listener(|view, _: &actions::$action, _, cx| {
                view.step($step, How::$how, cx);
            })))*
        };
    }
    steps!(element,
        NextThing => Step::By(1), Only;
        PreviousThing => Step::By(-1), Only;
        AlsoNext => Step::By(1), Range;
        AlsoPrevious => Step::By(-1), Range;
        NextPage => Step::Page(1), Only;
        PreviousPage => Step::Page(-1), Only;
        FirstThing => Step::First, Only;
        LastThing => Step::Last, Only;
    )
    .on_action(cx.listener(|view, _: &actions::OpenThing, window, cx| view.open(window, cx)))
    .on_action(cx.listener(|view, _: &actions::LeaveFolder, _, cx| view.leave_folder(cx)))
    .on_action(cx.listener(|view, _: &actions::ChooseAll, _, cx| view.choose_all(cx)))
    .on_action(cx.listener(|view, _: &actions::CopyThings, _, cx| view.copy(cx)))
    .on_action(cx.listener(|view, _: &actions::ExtractHere, _, cx| {
        if view.around == Around::Files {
            // The files around it extract the whole archive.
            cx.propagate();
        }
        view.extract(cx);
    }))
    .on_action(cx.listener(|view, _: &actions::ReadAgain, window, cx| {
        view.read_again(window, cx);
    }))
    .on_action(cx.listener(|view, _: &actions::FindInArchive, window, cx| {
        view.open_find(window, cx);
    }))
    .on_action(cx.listener(|view, _: &actions::LeaveField, window, cx| {
        view.leave_field(window, cx);
    }))
}
