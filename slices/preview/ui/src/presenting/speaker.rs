//! What the speaker sees: the slide, the next one, how long the talk goes on, and the time.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::TitleBar;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, MouseButton, Role, SharedString, Window, div, px, relative};
use jiff::ZonedDateTime;
use onyx_preview::{Scene, Shade, Show};
use onyx_ui::components::{Room, WindowControls, WindowEdge, icon_button, word_button};
use onyx_ui::tokens::{bar, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, time_of_day};

use super::Presentation;
use super::commands::{LeaveTalk, SwapScreens, TALK, ToggleFullScreen};
use super::grid_view::GridView;
use super::window::ShowWindow;

impl ShowWindow {
    pub(super) fn speaker(
        &mut self,
        grid: Option<Entity<GridView>>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let body = if let Some(grid) = grid {
            div().size_full().child(grid)
        } else {
            let slides = self.slides_beside(window, cx);
            self.with_strip(slides, cx)
        };
        let palette = cx.strata().palette();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.base.hsla())
            .text_color(palette.text.hsla())
            .child(self.title(cx))
            .child(div().flex_1().min_h_0().child(body))
            .child(self.desk(cx))
    }

    /// Above the slides, and to move the window with.
    fn title(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        TitleBar::new()
            .window_controls(false)
            .h(bar::HEADER)
            .border_color(palette.hairline.hsla())
            .bg(palette.base.hsla())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(space::SMALL)
                    .child(WindowControls::new(WindowEdge::Left))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(palette.muted.hsla())
                            .child(self.talk.read(cx).name.clone()),
                    )
                    .child(
                        div()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .pr(space::TIGHT)
                            .child(WindowControls::new(WindowEdge::Right)),
                    ),
            )
    }

    fn slides_beside(&self, window: &Window, cx: &Context<Self>) -> Div {
        let show = &self.talk.read(cx).show;
        // Side by side, or one above the other in a high window.
        let size = window.viewport_size();
        let is_wide = size.width > size.height;
        let state = match show.scene() {
            Scene::Empty(Shade::Black) => Some("The screen is black"),
            Scene::Empty(Shade::White) => Some("The screen is white"),
            Scene::Slide | Scene::Grid { .. } => None,
        };
        let place = place(show);
        let next = match show.next() {
            Some(_) => div().size_full().child(self.next.clone()),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(cx.strata().palette().muted.hsla())
                .child("This is the last slide"),
        };
        let current = part(place, state, cx)
            .flex_grow(2.0)
            .child(div().flex_1().min_h_0().child(self.current.clone()));
        let notes = self.notes(cx);
        // The next slide needs less room than what is to be read.
        let share = if notes.is_some() { 0.4 } else { 0.6 };
        let beside = part("Next".into(), None, cx)
            .flex_grow(1.0)
            .child(div().flex_1().min_h_0().max_h(relative(share)).child(next))
            .children(notes)
            .child(self.time(cx));
        div()
            .flex_1()
            .min_h_0()
            .p(space::MEDIUM)
            .flex()
            .when(!is_wide, Styled::flex_col)
            .gap(space::MEDIUM)
            .child(current)
            .child(beside)
    }

    /// How long it goes on, and what time it is.
    fn time(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let watch = self.talk.read(cx).watch;
        let now = cx.background_executor().now();
        let passed = SharedString::from(watch.words(now));
        let (icon, words) = if watch.is_running() {
            (IconName::Pause, "Stop the time")
        } else {
            (IconName::Play, "Let the time go on")
        };
        let change = |change: fn(&mut Presentation, std::time::Instant)| {
            cx.listener(move |view: &mut Self, _: &gpui_kit::ClickEvent, _, cx| {
                let now = cx.background_executor().now();
                view.talk.update(cx, |talk, cx| {
                    change(talk, now);
                    cx.notify();
                });
            })
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .child(
                div()
                    .id("passed")
                    .role(Role::Timer)
                    .aria_label(passed.clone())
                    .test_support()
                    .text_size(px(34.0))
                    .when(!watch.is_running(), |time| {
                        time.text_color(palette.muted.hsla())
                    })
                    .child(passed),
            )
            .child(
                icon_button("stop-time", icon, Room::Bar)
                    .accessibility_label(words)
                    .tooltip(words)
                    .on_click(change(|talk, now| talk.watch.toggle(now))),
            )
            .child(
                icon_button("reset-time", IconName::RotateCcw, Room::Bar)
                    .accessibility_label("Begin at 0:00")
                    .tooltip("Begin at 0:00")
                    .on_click(change(|talk, now| talk.watch.reset(now))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(20.0))
                    .text_color(palette.muted.hsla())
                    .child(time_of_day(&ZonedDateTime::now())),
            )
    }
}

impl ShowWindow {
    /// All tools, always in sight.
    fn desk(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let talk = self.talk.clone();
        let end = word_button("end", "End", Room::Bar)
            .danger()
            .accessibility_label("End the presentation")
            .tooltip_with_action("End the presentation", &LeaveTalk, Some(TALK))
            .on_click(move |_, _, cx| talk.update(cx, Presentation::end));
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space::TIGHT)
            .child(self.steps(cx))
            .child(Self::line(cx))
            .child(self.tools(cx))
            .child(Self::line(cx))
            .child(self.views(cx))
            .child(div().flex_1())
            .child(self.button(
                IconName::ArrowLeftRight,
                "Swap the two windows",
                &SwapScreens,
            ))
            .child(self.button(
                IconName::Maximize,
                "Full screen for this window",
                &ToggleFullScreen,
            ))
            .child(end);
        div()
            .id("talk-tools")
            .role(Role::Toolbar)
            .aria_label("Presentation tools")
            .test_support()
            .flex_none()
            .px(space::MEDIUM)
            .py(space::SMALL)
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .border_t_1()
            .border_color(cx.strata().palette().hairline.hsla())
            .children(self.options(cx))
            .child(row)
    }
}

/// A number that is being typed is told here, and not to the audience.
fn place(show: &Show) -> SharedString {
    match show.typed() {
        Some(typed) => format!("Go to {typed}, with Enter").into(),
        None => format!("{} / {}", show.slide() + 1, show.count()).into(),
    }
}

/// A slide with a line above it.
fn part(words: SharedString, state: Option<&'static str>, cx: &Context<ShowWindow>) -> Div {
    let palette = cx.strata().palette();
    div()
        .flex_basis(px(0.0))
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(space::SMALL)
        .child(
            div()
                .flex_none()
                .flex()
                .gap(space::MEDIUM)
                .text_size(text::SMALL)
                .text_color(palette.muted.hsla())
                .child(words)
                .children(state.map(|state| div().text_color(palette.accent.hsla()).child(state))),
        )
}
