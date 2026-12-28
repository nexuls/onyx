//! The questions: what to do about a name that is taken, whether to delete for
//! good, and whether to stop the jobs and close.
//!
//! Enter takes the answer that loses nothing. Everything else needs one more
//! step.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::FocusTrapElement as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, FontWeight, Role, SharedString, Window, div, px};
use onyx_core::AbsPath;
use onyx_transfer::{Answer, Choice, Conflict, Side, TrashedItem};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{Palette, radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{QUESTION, TransferView};
use crate::TransferModel;
use crate::actions::{self, Dismiss};
use crate::model::Subject;
use crate::titles::{discarded, quoted, things, trashed};
use crate::words;

/// More names than this are counted, not listed.
const MOST: usize = 6;
const DELETE: &str = "Delete for good";

impl TransferView {
    /// The question that waits for an answer, over a shade.
    pub(super) fn question(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let palette = cx.strata().palette();
        let model = self.model.clone();
        let (title, body) = match &model.read(cx).asked()?.subject {
            Subject::Conflict { question, .. } => (
                conflict_title(&question.about),
                self.conflict(&question.about, &palette, cx),
            ),
            Subject::Trash(items) => (
                format!("Move {} to the trash?", things(items)),
                self.throw_away(names(items.count(), items.iter()), cx),
            ),
            Subject::Dropped { items, into } => (
                format!("Move or copy {} to {}?", things(items), quoted(into)),
                self.bring(cx),
            ),
            Subject::Delete(items) => (
                format!("Delete {} for good?", things(items)),
                self.delete(names(items.count(), items.iter()), DELETE, &palette, cx),
            ),
            Subject::Discard(discard) => (
                format!("Discard the changes of {} for good?", discarded(discard)),
                self.delete(
                    names(discard.paths().count(), discard.paths()),
                    "Discard for good",
                    &palette,
                    cx,
                ),
            ),
            Subject::Erase(items) => (
                format!("Delete {} from the trash for good?", trashed(items)),
                self.delete(
                    names(items.count(), items.iter().map(TrashedItem::original)),
                    DELETE,
                    &palette,
                    cx,
                ),
            ),
            Subject::Leave => ("Stop the running jobs?".into(), self.leave(&palette, cx)),
        };
        let title = SharedString::from(title);
        let strength = self.strength(QUESTION, window, cx);
        let card = div()
            .id("question")
            .role(Role::AlertDialog)
            .aria_label(title.clone())
            .key_context(actions::QUESTION)
            .on_action(cx.listener(|view, _: &Dismiss, _, cx| view.dismiss(cx)))
            .test_support()
            .relative()
            .top(px(12.0) * (1.0 - strength))
            .w(px(480.0))
            .max_w_full()
            .p(space::LARGE)
            .flex()
            .flex_col()
            .gap(space::MEDIUM)
            .rounded(radius::CARD)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(palette.sheet.hsla())
            .shadow_lg()
            .text_sm()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(body)
            // Nothing behind the question can be reached with Tab.
            .focus_trap("question-trap", &self.focus);
        let shade = Self::layer()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .p(space::LARGE)
            .bg(gpui_kit::black().opacity(0.4))
            .opacity(strength)
            .child(card);
        Some(shade)
    }

    fn dismiss(&self, cx: &mut Context<Self>) {
        self.model.update(cx, TransferModel::dismiss);
    }

    fn conflict(&self, conflict: &Conflict, palette: &Palette, cx: &Context<Self>) -> AnyElement {
        let hint = if conflict.can_merge() {
            "Merging puts the content of both together. If a file is in both, you are asked again."
        } else {
            "If you replace it, the old one goes to the trash."
        };
        let harmless = if conflict.can_merge() {
            Choice::Merge
        } else {
            Choice::KeepBoth
        };
        let answer = |id: &'static str, label: &'static str, choice: Choice| {
            let button = word_button(id, label, Room::Open);
            let button = if choice == harmless {
                button.primary().track_focus(&self.answer)
            } else {
                button
            };
            button.on_click(cx.listener(move |view, _, _, cx| {
                let for_all = view.for_all;
                view.model
                    .update(cx, |model, cx| model.answer(Answer { choice, for_all }, cx));
            }))
        };
        let others = if conflict.source.folder || conflict.target.folder {
            "Do the same for all other folders"
        } else {
            "Do the same for all other files"
        };
        let same = Checkbox::new("for-all")
            .label(others)
            .checked(self.for_all)
            .cursor_pointer()
            .on_click(cx.listener(|view, checked: &bool, _, cx| {
                view.for_all = *checked;
                cx.notify();
            }));
        let newer = conflict.source.modified > conflict.target.modified;
        let older = conflict.source.modified < conflict.target.modified;
        // Folders change with everything inside, so their dates say little.
        let files = !conflict.source.folder && !conflict.target.folder;
        let mark = |newer: bool| if newer && files { ", newer" } else { "" };
        body()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::SMALL)
                    .child(side("Arriving", &conflict.source, mark(newer), palette))
                    .child(side(
                        "Already there",
                        &conflict.target,
                        mark(older),
                        palette,
                    )),
            )
            .child(muted(hint, palette))
            .child(same)
            .child(
                buttons()
                    .child(Self::stop_button("Stop", cx))
                    .child(div().flex_1())
                    .child(answer("skip", "Skip", Choice::Skip))
                    .child(answer("keep-both", "Keep both", Choice::KeepBoth))
                    .child(answer("replace", "Replace", Choice::Replace))
                    .when(conflict.can_merge(), |buttons| {
                        buttons.child(answer("merge", "Merge", Choice::Merge))
                    }),
            )
            .into_any_element()
    }

    fn delete(
        &self,
        names: Vec<String>,
        yes: &'static str,
        palette: &Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        body()
            .children((!names.is_empty()).then(|| {
                let names = names.into_iter().map(|name| div().truncate().child(name));
                div().flex().flex_col().children(names)
            }))
            .child(muted(
                "Nobody can bring this back, not even with Undo.",
                palette,
            ))
            .child(
                buttons()
                    .child(div().flex_1())
                    .child(Self::stop_button("Cancel", cx).track_focus(&self.answer))
                    .child(Self::confirm_button(yes, cx)),
            )
            .into_any_element()
    }

    fn leave(&self, palette: &Palette, cx: &Context<Self>) -> AnyElement {
        let text = "What is finished stays. What is not finished stays where it was.";
        body()
            .child(muted(text, palette))
            .child(
                buttons()
                    .child(div().flex_1())
                    .child(Self::stop_button("Go on", cx).track_focus(&self.answer))
                    .child(Self::confirm_button("Stop and close", cx)),
            )
            .into_any_element()
    }

    /// Leaves the question, which for a job means to stop.
    pub(super) fn stop_button(label: &'static str, cx: &Context<Self>) -> Button {
        word_button("dismiss", label, Room::Open)
            .on_click(cx.listener(|view, _, _, cx| view.dismiss(cx)))
    }

    fn confirm_button(label: &'static str, cx: &Context<Self>) -> Button {
        word_button("confirm", label, Room::Open)
            .danger()
            .on_click(cx.listener(|view, _, _, cx| {
                view.model.update(cx, TransferModel::confirm);
            }))
    }
}

/// The names below the question, or none for a single one, which is named in the
/// title.
fn names<'a>(count: usize, items: impl Iterator<Item = &'a AbsPath>) -> Vec<String> {
    if count == 1 {
        return Vec::new();
    }
    let more = count.saturating_sub(MOST);
    let more = (more > 0).then(|| format!("and {more} more"));
    items.take(MOST).map(quoted).chain(more).collect()
}

fn conflict_title(conflict: &Conflict) -> String {
    let folder = conflict.target.path.parent();
    let folder = folder.as_ref().map_or_else(String::new, quoted);
    format!("{} is already in {folder}", quoted(&conflict.target.path))
}

/// One of the two files: where it is from, and what is known of it.
fn side(label: &'static str, side: &Side, mark: &str, palette: &Palette) -> Div {
    let folder = side.path.parent().unwrap_or_else(|| side.path.clone());
    div()
        .p(space::SMALL)
        .px(space::MEDIUM)
        .rounded(radius::PANEL)
        .bg(palette.raised.hsla())
        .child(muted(label, palette))
        .child(format!("{}{mark}", words::side(side)))
        .child(muted(format!("In {}", folder.as_path().display()), palette).truncate())
}

pub(super) fn body() -> Div {
    div().flex().flex_col().gap(space::MEDIUM)
}

pub(super) fn buttons() -> Div {
    div().flex().flex_wrap().items_center().gap(space::SMALL)
}

fn muted(text: impl Into<SharedString>, palette: &Palette) -> Div {
    div()
        .text_size(text::SMALL)
        .text_color(palette.muted.hsla())
        .child(text.into())
}
