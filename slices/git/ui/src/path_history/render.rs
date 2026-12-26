//! Draws the name of what it is about, the commits, and the one that is chosen.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, Role, SharedString, Window, div};
use onyx_ui::tokens::{bar, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::PathHistory;
use crate::actions::ReadAgain;
use crate::beside::beside;
use crate::folder::Whereabouts;
use crate::words;

impl Render for PathHistory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.catch_up(cx);
        let problem = match self.folder.read(cx).whereabouts() {
            Whereabouts::Unknown => None,
            Whereabouts::Nowhere => Some("This is in no git repository.".into()),
            Whereabouts::In(model) => model
                .read(cx)
                .failure()
                .map(|error| words::failure(error).into()),
        };
        let list = match problem {
            Some(words) => message(words, cx).into_any_element(),
            None => self.history.clone().into_any_element(),
        };
        let shown = self.commit.as_ref();
        let shown = shown.map(|shown| shown.view.clone().into_any_element());
        beside(
            "path-history",
            self.title(cx),
            list,
            shown,
            &self.repositories,
            cx,
        )
        .on_action(cx.listener(|page, _: &ReadAgain, _, cx| page.refresh(cx)))
    }
}

impl PathHistory {
    /// The folder is cut first if there is no room, since the name says more.
    fn title(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let place = self.folder.read(cx).path_of(self.subject.path());
        let (folder, name) = place.map_or_else(
            || {
                let path = self.subject.path();
                let name = path.name().map(|name| name.display().to_string());
                (String::new(), name.unwrap_or_default())
            },
            |path| words::folder_and_name(&path),
        );
        let label: SharedString = format!("History of {folder}{name}").into();
        div()
            .id("subject")
            .role(Role::Heading)
            .aria_label(label)
            .test_support()
            .flex_none()
            .h(bar::HEADER)
            .mb(space::SMALL)
            .px(space::MEDIUM)
            .flex()
            .items_center()
            .overflow_hidden()
            .text_sm()
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .text_color(palette.muted.hsla())
            .child(div().min_w_0().truncate().child(folder))
            .child(
                div()
                    .flex_none()
                    .max_w_full()
                    .truncate()
                    .text_color(palette.text.hsla())
                    .font_weight(FontWeight::MEDIUM)
                    .child(name),
            )
    }
}

fn message(words: SharedString, cx: &Context<PathHistory>) -> impl IntoElement + use<> {
    let message = div()
        .id("message")
        .role(Role::Status)
        .aria_label(words.clone())
        .child(words);
    div()
        .p(space::MEDIUM)
        .text_sm()
        .text_center()
        .text_color(cx.strata().palette().muted.hsla())
        .child(message.test_support())
}
