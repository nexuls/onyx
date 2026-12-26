//! The question before a repository runs programs of its own.
//!
//! Hooks and some settings of a repository are programs, and git starts them when it
//! changes something. Whoever made the repository chose them, so the user sees the list
//! first. Enter takes the answer that runs nothing.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::FocusTrapElement as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, EventEmitter, FocusHandle, FontWeight, KeyBinding, Role, SharedString, Window,
    actions, div, px,
};
use onyx_git::Programs;
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, Shortcut, ShortcutGroup, ToHsla as _};

const CONTEXT: &str = "TrustQuestion";

actions!(
    trust,
    [
        /// Runs nothing, and leaves the repository as it is.
        RunNothing
    ]
);

/// Binds the key. Call once at the start.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", RunNothing, Some(CONTEXT))]);
}

/// The command in words.
pub(crate) fn shortcuts() -> ShortcutGroup {
    ShortcutGroup {
        title: "When a repository brings programs",
        shortcuts: vec![Shortcut::new("Run nothing", RunNothing)],
    }
}

/// What the user wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrustAnswer {
    Refuse,
    Allow,
}

/// Asks, and tells the answer.
pub(crate) struct TrustView {
    /// The repository.
    name: SharedString,
    programs: Vec<SharedString>,
    focus: FocusHandle,
    harmless: FocusHandle,
}

impl EventEmitter<TrustAnswer> for TrustView {}

impl TrustView {
    pub(crate) fn new(name: SharedString, programs: &Programs, cx: &Context<Self>) -> Self {
        let programs = programs.words().map(|word| word.to_owned().into());
        Self {
            name,
            programs: programs.collect(),
            focus: cx.focus_handle(),
            harmless: cx.focus_handle(),
        }
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.harmless, cx);
    }
}

impl Render for TrustView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let title = SharedString::from(format!("Let “{}” run its programs?", self.name));
        let answer = |id, label, answer| {
            word_button(id, label, Room::Open)
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(answer)))
        };
        let refuse = answer("refuse", "Cancel", TrustAnswer::Refuse).track_focus(&self.harmless);
        let allow = answer("allow", "Allow and go on", TrustAnswer::Allow).danger();
        let programs = div()
            .id("programs")
            .role(Role::List)
            .aria_label(self.programs.join(", "))
            .test_support()
            .max_h(px(220.0))
            .overflow_y_scrollbar()
            .p(space::SMALL)
            .rounded(radius::CONTROL)
            .bg(palette.raised.hsla())
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(text::SMALL)
            // Each may hide something at its end, so nothing is cut.
            .children(self.programs.iter().map(|line| div().child(line.clone())));
        let hint = "This repository sets up programs that git starts when it changes something. \
                    They can do whatever you can, so allow them only if you know where they come \
                    from. Onyx asks again if there is a new one.";
        div()
            .id("trust-question")
            .role(Role::AlertDialog)
            .aria_label(title.clone())
            .key_context(CONTEXT)
            .on_action(cx.listener(|_, _: &RunNothing, _, cx| cx.emit(TrustAnswer::Refuse)))
            .test_support()
            .p(space::LARGE)
            .flex()
            .flex_col()
            .gap(space::MEDIUM)
            .text_sm()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(div().text_color(palette.muted.hsla()).child(hint))
            .child(programs)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(space::SMALL)
                    .child(refuse)
                    .child(allow),
            )
            .focus_trap("trust-trap", &self.focus)
    }
}
