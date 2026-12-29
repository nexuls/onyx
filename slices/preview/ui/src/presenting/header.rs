//! The line above the speaker view: what concerns the whole talk. How long it goes on, the
//! time of the day, and the ways to the slides and to the end.

use std::time::Instant;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{ClickEvent, Context, Div, Pixels, Role, SharedString, div, px};
use jiff::ZonedDateTime;
use onyx_ui::components::{Room, icon_button, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _, time_of_day};

use super::commands::{SwapScreens, ToggleFullScreen, ToggleSpeakerView};
use super::talk_view::TalkView;
use super::{Presentation, TalkNews};

/// In less room the time of the day is left out, so that the end stays.
const FOR_THE_CLOCK: Pixels = px(520.0);

impl TalkView {
    pub(super) fn header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let bar = div()
            .id("talk-header")
            .role(Role::Group)
            .aria_label("Talk")
            .flex_none()
            .h(px(44.0))
            .px(space::MEDIUM)
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .child(self.time(cx).flex_1().min_w_0().overflow_hidden());
        let added = self.talk.read(cx).shared.button.clone();
        if self.talk.read(cx).role.is_guest() {
            return bar.children(added);
        }
        let talk = self.talk.clone();
        // Escape does not end it from here, so no key is promised.
        let end = word_button("end", "End", Room::Bar)
            .danger()
            .accessibility_label("End the presentation")
            .tooltip("End the presentation")
            .on_click(move |_, _, cx| talk.update(cx, Presentation::end));
        let elsewhere = Presentation::has_choice(cx).then(|| {
            self.button(
                IconName::ArrowLeftRight,
                "Slides to another screen",
                &SwapScreens,
            )
        });
        bar.children(elsewhere)
            .child(self.button(
                IconName::Maximize,
                "Full screen for the slides",
                &ToggleFullScreen,
            ))
            .child(self.button(IconName::Projector, "Go to the slides", &ToggleSpeakerView))
            .children(added)
            .child(end)
    }

    /// How long it goes on, and what time it is.
    fn time(&self, cx: &Context<Self>) -> Div {
        let palette = cx.strata().palette();
        let watch = self.talk.read(cx).watch;
        let now = cx.background_executor().now();
        let passed = SharedString::from(watch.words(now));
        let (icon, words) = if watch.is_running() {
            (IconName::Pause, "Stop the time")
        } else {
            (IconName::Play, "Let the time go on")
        };
        let change = |change: fn(&mut Presentation, Instant)| {
            cx.listener(move |view: &mut Self, _: &ClickEvent, window, cx| {
                view.take_keys(window, cx);
                let now = cx.background_executor().now();
                view.talk.update(cx, |talk, cx| {
                    change(talk, now);
                    cx.emit(TalkNews::Time);
                    cx.notify();
                });
            })
        };
        let stop = icon_button("stop-time", icon, Room::Bar)
            .accessibility_label(words)
            .tooltip(words)
            .on_click(change(|talk, now| talk.watch.toggle(now)));
        let reset = icon_button("reset-time", IconName::RotateCcw, Room::Bar)
            .accessibility_label("Begin at 0:00")
            .tooltip("Begin at 0:00")
            .on_click(change(|talk, now| talk.watch.reset(now)));
        // It is the time of the speaker.
        let is_guest = self.talk.read(cx).role.is_guest();
        div()
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .child(
                div()
                    .id("passed")
                    .role(Role::Timer)
                    .aria_label(passed.clone())
                    .test_support()
                    // Read from some distance.
                    .text_size(px(24.0))
                    .when(!watch.is_running(), |time| {
                        time.text_color(palette.muted.hsla())
                    })
                    .child(passed),
            )
            .children((!is_guest).then_some(stop))
            .children((!is_guest).then_some(reset))
            .children((self.room.width >= FOR_THE_CLOCK).then(|| {
                div()
                    .pl(space::MEDIUM)
                    .text_size(px(18.0))
                    .text_color(palette.muted.hsla())
                    .child(time_of_day(&ZonedDateTime::now()))
            }))
    }
}
