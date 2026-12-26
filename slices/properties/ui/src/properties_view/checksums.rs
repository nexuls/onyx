//! The page with the checksums of one file, and a field for the one from its page.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::progress::Progress as Bar;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, Role, SharedString, Subscription, Task, Window, div, px,
};
use onyx_core::AbsPath;
use onyx_properties::{Comparison, Control, Event, Sum, SumProgress, Sums, compare, sums};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::general::copy_button;
use crate::words;

enum State {
    Reading(SumProgress),
    There(Sums),
    Failed(SharedString),
}

/// Ends its job when the dialog closes.
pub(super) struct Checksums {
    state: State,
    expected: Entity<InputState>,
    control: Control,
    _follow: Task<()>,
    _typing: Subscription,
}

impl Checksums {
    pub(super) fn new(file: AbsPath, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let expected = cx.new(|cx| InputState::new(window, cx).placeholder("Paste one to compare"));
        let typing = cx.subscribe(&expected, |_, _, _: &InputEvent, cx| cx.notify());
        let job = sums(file);
        let (progress, events) = (job.progress, job.events);
        let follow = cx.spawn(async move |view, cx| {
            // Ends when the job does.
            while let Ok(progress) = progress.recv().await {
                let told = view.update(cx, |view: &mut Self, cx| {
                    view.state = State::Reading(progress);
                    cx.notify();
                });
                if told.is_err() {
                    return;
                }
            }
            let state = match events.recv().await {
                Ok(Event::Finished(Ok(Some(sums)))) => State::There(sums),
                Ok(Event::Finished(Err(error))) => {
                    State::Failed(format!("The file could not be read: {error}.").into())
                }
                // Cancelled, so nobody looks any more.
                Ok(Event::Finished(Ok(None))) => return,
                Ok(Event::Asked(question)) => match question.about {},
                Err(_) => State::Failed("The file could not be read.".into()),
            };
            let _ = view.update(cx, |view, cx| {
                view.state = state;
                cx.notify();
            });
        });
        Self {
            state: State::Reading(SumProgress::default()),
            expected,
            control: job.control,
            _follow: follow,
            _typing: typing,
        }
    }

    #[cfg(test)]
    pub(super) const fn is_done(&self) -> bool {
        !matches!(self.state, State::Reading(_))
    }

    #[cfg(test)]
    pub(super) const fn field(&self) -> &Entity<InputState> {
        &self.expected
    }

    fn verdict(&self, sums: &Sums, cx: &App) -> Option<AnyElement> {
        let expected = self.expected.read(cx).value();
        if expected.trim().is_empty() {
            return None;
        }
        let palette = cx.strata().palette();
        let comparison = compare(&expected, sums);
        let (icon, color) = match comparison {
            Comparison::Same(_) => (IconName::CircleCheck, palette.accent),
            Comparison::Different => (IconName::CircleX, palette.danger),
            Comparison::Unknown => (IconName::Info, palette.muted),
        };
        let words = SharedString::from(words::comparison(comparison));
        let verdict = div()
            .id("verdict")
            .role(Role::Status)
            .aria_label(words.clone())
            .flex()
            .items_center()
            .gap(space::SMALL)
            .text_color(color.hsla())
            .child(Icon::new(icon).with_size(px(16.0)).flex_none())
            .child(words)
            .test_support();
        Some(verdict.into_any_element())
    }
}

impl Drop for Checksums {
    fn drop(&mut self) {
        self.control.cancel();
    }
}

impl Render for Checksums {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let page = div().flex().flex_col().gap(space::MEDIUM).text_sm();
        let sums = match &self.state {
            State::Reading(progress) => return page.child(reading(*progress, cx)),
            State::Failed(reason) => {
                let reason = div().child(reason.clone());
                return page.child(reason.text_color(palette.danger.hsla()));
            }
            State::There(sums) => sums,
        };
        let mono = cx.theme().mono_font_family.clone();
        let line = |sum: Sum| {
            let value = SharedString::from(sums.of(sum).to_owned());
            let label = SharedString::from(format!("Copy the {}", sum.title()));
            div()
                .flex()
                .items_start()
                .gap(space::SMALL)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(text::SMALL)
                                .text_color(palette.muted.hsla())
                                .child(sum.title()),
                        )
                        .child(div().font_family(mono.clone()).child(value.clone())),
                )
                .child(copy_button(label, value))
        };
        page.child(
            div()
                .flex()
                .flex_col()
                .gap(space::SMALL)
                .child(Input::new(&self.expected).aria_label("Checksum to compare with"))
                .children(self.verdict(sums, cx)),
        )
        .children(Sum::ALL.map(line))
        .child(
            div()
                .text_size(text::SMALL)
                .text_color(palette.muted.hsla())
                .child("MD5 finds damage, but no longer shows who made a file."),
        )
    }
}

fn reading(progress: SumProgress, cx: &App) -> impl IntoElement + use<> {
    // The file may have grown since.
    #[allow(clippy::cast_precision_loss, reason = "enough for a bar")]
    let part = (progress.done as f32 / progress.total.max(1) as f32).min(1.0);
    let palette = cx.strata().palette();
    div()
        .flex()
        .flex_col()
        .gap(space::SMALL)
        .text_color(palette.muted.hsla())
        .child("Reading the file…")
        .child(
            Bar::new("read")
                .xsmall()
                .color(palette.accent.hsla())
                .accessibility_label("Progress")
                .value(part * 100.0),
        )
}
