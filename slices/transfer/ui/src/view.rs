//! [`TransferView`]: lies over a window, and is empty most of the time.
//!
//! Jobs and notices are cards in a corner, where they cover little and the work
//! goes on. A question covers everything, because a job waits for the answer.

use std::collections::HashMap;

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window};
use gpui_kit::{Div, div};
use onyx_ui::Glide;
use onyx_ui::tokens::motion;

use crate::TransferModel;

mod cards;
mod question;
#[cfg(test)]
mod tests;

/// No question is left, so the keys can go back to where they were.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settled;

/// Shows what a [`TransferModel`] does and asks.
pub struct TransferView {
    model: Entity<TransferModel>,
    focus: FocusHandle,
    /// The button that Enter presses.
    answer: FocusHandle,
    /// The question on screen.
    asked: Option<u64>,
    /// Whether the answer is meant for all further questions of its kind.
    for_all: bool,
    /// How far each card, and the question, has appeared.
    appearing: HashMap<u64, Glide<f32>>,
    _changes: Subscription,
}

/// The question has a place among the cards that appear, below every number.
const QUESTION: u64 = 0;

impl EventEmitter<Settled> for TransferView {}

impl Focusable for TransferView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.answer.clone()
    }
}

impl TransferView {
    /// A view of these jobs.
    pub fn new(model: Entity<TransferModel>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            _changes: cx.observe_in(&model, window, |view, _, window, cx| {
                view.follow(window, cx);
            }),
            model,
            focus: cx.focus_handle(),
            answer: cx.focus_handle(),
            asked: None,
            for_all: false,
            appearing: HashMap::new(),
        }
    }

    /// Whether a question covers the window.
    #[must_use]
    pub const fn asks(&self) -> bool {
        self.asked.is_some()
    }

    /// Gives the keys to a new question, and gives them back after the last.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = self.model.read(cx).asked().map(|ask| ask.id);
        if asked != self.asked {
            self.asked = asked;
            self.for_all = false;
            if asked.is_some() {
                window.focus(&self.answer, cx);
            } else {
                self.appearing.remove(&QUESTION);
                cx.emit(Settled);
            }
        }
        cx.notify();
    }

    /// How far something has appeared, from 0 to 1.
    fn strength(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) -> f32 {
        let glide = self
            .appearing
            .entry(id)
            .or_insert_with(|| Glide::from(0.0, window, cx));
        glide.clone().to(1.0, motion::normal(), window, cx)
    }

    /// An area over the whole window that lets the mouse through.
    fn layer() -> Div {
        div().absolute().inset_0()
    }
}

impl Render for TransferView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cards = self.cards(window, cx);
        let question = self.question(window, cx);
        Self::layer().child(cards).children(question)
    }
}
