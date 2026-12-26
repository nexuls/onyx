//! Puts the areas of the window next to each other.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Role, SharedString, Window, div};
use onyx_ui::tokens::{Palette, motion, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::Shell;

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let shown = self.sidebar_width(window, cx);
        let problem = self.appearance.read(cx).problems().next();
        let problem = problem.map(|problem| SharedString::from(problem.to_owned()));
        let arrived = self.arrival.to(1.0, motion::normal(), window, cx);
        let content = div()
            .id("content")
            .role(Role::Main)
            .aria_label("Content")
            .test_support()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .gap(space::GAP)
            .pt(space::GAP)
            .pr(space::GAP)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .opacity(arrived)
                    .child(self.files.read(cx).workspace().clone()),
            )
            .children(problem.map(|problem| notice(problem, &palette)));
        let frame = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.base.hsla())
            .text_color(palette.text.hsla());
        let frame = Self::with_commands(frame, cx);
        let frame = Self::with_transfers(frame, cx);
        let frame = Self::with_geode(frame, cx);
        Self::follow_edge(frame, cx)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.sidebar(shown, window, cx))
                    .child(Self::sidebar_edge(cx))
                    .child(content),
            )
            .child(self.bar.clone())
            .children(self.dialog(window, cx))
            .child(self.questions.clone())
    }
}

/// Something about the settings that the user should know. Rare, so it has no
/// room of its own.
fn notice(problem: SharedString, palette: &Palette) -> impl IntoElement {
    div()
        .id("notice")
        .role(Role::Alert)
        .aria_label(problem.clone())
        .test_support()
        .flex_none()
        .px(space::MEDIUM)
        .text_size(text::SMALL)
        .text_color(palette.muted.hsla())
        .child(problem)
}
