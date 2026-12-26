//! The question before something is lost with a tab, with the window, or because git
//! changes the file.
//!
//! Enter takes the answer that loses nothing: it saves, or stays.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{FocusTrapElement as _, Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, EventEmitter, FocusHandle, KeyBinding};
use gpui_kit::{SharedString, Window, actions, div};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, Shortcut, ShortcutGroup, ToHsla as _};

use crate::question;

const CONTEXT: &str = "ClosingQuestion";
/// More names than this are counted, not listed.
const MOST: usize = 6;

actions!(
    closing,
    [
        /// Keeps everything open.
        StayOpen
    ]
);

/// Binds the key. Call once at the start.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", StayOpen, Some(CONTEXT))]);
}

/// The command in words.
pub(crate) fn shortcuts() -> ShortcutGroup {
    ShortcutGroup {
        title: "When closing would lose something",
        shortcuts: vec![Shortcut::new("Keep it open", StayOpen)],
    }
}

/// What the question is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Occasion {
    /// Something closes, and takes its text along.
    Closing,
    /// Git changes files. The editors stay open.
    Rewriting,
}

/// What would be lost.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Losses {
    /// The names of files with changes that are not saved.
    pub(crate) unsaved: Vec<SharedString>,
    /// The titles of terminals in which something runs.
    pub(crate) running: Vec<SharedString>,
}

impl Losses {
    pub(crate) const fn is_empty(&self) -> bool {
        self.unsaved.is_empty() && self.running.is_empty()
    }

    fn title(&self) -> String {
        match (&*self.unsaved, &*self.running) {
            ([one], _) => format!("Save the changes to “{one}”?"),
            ([], [one]) => format!("Close “{one}” while it is running?"),
            ([], many) => format!("Close {} terminals that are running?", many.len()),
            (many, _) => format!("Save the changes to {} files?", many.len()),
        }
    }

    fn hint(&self, occasion: Occasion) -> &'static str {
        if occasion == Occasion::Rewriting {
            return "Git is about to change files here. What you do not save stays open, but \
                    the file behind it may change.";
        }
        match (self.unsaved.is_empty(), self.running.is_empty()) {
            (false, true) => "Without saving, they are lost.",
            (false, false) => {
                "Without saving, they are lost. What runs in a terminal ends in either case."
            }
            (true, _) => "What runs in there ends.",
        }
    }

    /// The names below the title, unless it says everything.
    fn names(&self) -> Vec<(IconName, SharedString)> {
        let unsaved = self.unsaved.iter().map(|name| (IconName::FileText, name));
        let running = self.running.iter();
        let running = running.map(|name| (IconName::SquareTerminal, name));
        let all: Vec<_> = unsaved.chain(running).collect();
        if all.len() == 1 {
            return Vec::new();
        }
        all.into_iter()
            .map(|(icon, name)| (icon, name.clone()))
            .collect()
    }
}

/// What the user wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClosingAnswer {
    /// Nothing is closed.
    Stay,
    /// Everything is saved first.
    Save,
    /// It may be lost.
    Lose,
}

/// Asks, and tells the answer.
pub(crate) struct ClosingView {
    losses: Losses,
    occasion: Occasion,
    focus: FocusHandle,
    /// The button that loses nothing.
    harmless: FocusHandle,
}

impl EventEmitter<ClosingAnswer> for ClosingView {}

impl ClosingView {
    pub(crate) fn new(losses: Losses, occasion: Occasion, cx: &Context<Self>) -> Self {
        Self {
            losses,
            occasion,
            focus: cx.focus_handle(),
            harmless: cx.focus_handle(),
        }
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.harmless, cx);
    }

    fn button(
        id: &'static str,
        label: &'static str,
        answer: ClosingAnswer,
        cx: &Context<Self>,
    ) -> Button {
        word_button(id, label, Room::Open).on_click(cx.listener(move |_, _, _, cx| cx.emit(answer)))
    }
}

impl Render for ClosingView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let title = SharedString::from(self.losses.title());
        let names = self.losses.names();
        let more = names.len().saturating_sub(MOST);
        let line = |(icon, name): (IconName, SharedString)| {
            div()
                .flex()
                .items_center()
                .gap(space::SMALL)
                .child(Icon::new(icon).small().text_color(palette.muted.hsla()))
                .child(div().min_w_0().truncate().child(name))
        };
        let saves = !self.losses.unsaved.is_empty();
        let stay = Self::button("stay", "Cancel", ClosingAnswer::Stay, cx);
        let lose = Self::button(
            "lose",
            if saves {
                "Don’t save"
            } else {
                "Close anyway"
            },
            ClosingAnswer::Lose,
            cx,
        );
        let buttons = question::answers();
        let buttons = if saves {
            let save = Self::button("save", "Save", ClosingAnswer::Save, cx);
            let save = save.primary().track_focus(&self.harmless);
            buttons.child(stay).child(lose).child(save)
        } else {
            let stay = stay.track_focus(&self.harmless);
            buttons.child(stay).child(lose.danger())
        };
        question::card("closing-question", title)
            .test_support()
            .key_context(CONTEXT)
            .on_action(cx.listener(|_, _: &StayOpen, _, cx| cx.emit(ClosingAnswer::Stay)))
            .when(!names.is_empty(), |card| {
                let names = names.into_iter().take(MOST).map(line);
                let more = (more > 0).then(|| div().child(format!("and {more} more")));
                let list = div().flex().flex_col().gap(space::TIGHT);
                card.child(list.children(names).children(more))
            })
            .child(
                div()
                    .text_size(text::SMALL)
                    .text_color(palette.muted.hsla())
                    .child(self.losses.hint(self.occasion)),
            )
            .child(buttons)
            .focus_trap("closing-trap", &self.focus)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_names_what_would_be_lost() {
        let names = |names: &[&'static str]| names.iter().map(|name| (*name).into()).collect();
        for (unsaved, running, title, listed) in [
            (&["a"][..], &[][..], "Save the changes to “a”?", 0),
            (&["a", "b"], &[], "Save the changes to 2 files?", 2),
            (&["a"], &["top"], "Save the changes to “a”?", 2),
            (&[], &["top"], "Close “top” while it is running?", 0),
            (&[], &["a", "b"], "Close 2 terminals that are running?", 2),
        ] {
            let losses = Losses {
                unsaved: names(unsaved),
                running: names(running),
            };
            assert_eq!(losses.title(), title);
            assert_eq!(losses.names().len(), listed, "{title}");
        }
    }
}
