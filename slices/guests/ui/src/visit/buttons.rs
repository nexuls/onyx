//! [`VisitButtons`]: what a guest can do about their visit, above the slides.

use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Subscription, Window, div};
use onyx_guests::talk::TalkState;
use onyx_ui::components::{Available as _, Room, word_button};
use onyx_ui::tokens::space;

use super::Visiting;

/// Stand in the line above the speaker view.
pub struct VisitButtons {
    visiting: Entity<Visiting>,
    _changed: Subscription,
}

impl VisitButtons {
    /// For this visit.
    pub fn new(visiting: Entity<Visiting>, cx: &mut Context<Self>) -> Self {
        Self {
            _changed: cx.observe(&visiting, |_, _, cx| cx.notify()),
            visiting,
        }
    }
}

impl Render for VisitButtons {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let visiting = self.visiting.read(cx);
        let seat = visiting.seat();
        let has_control = seat.is_some_and(|(seat, _)| seat.has_control());
        let asks = seat.is_some_and(|(seat, _)| {
            let mut guests = seat.state().into_iter().flat_map(TalkState::guests);
            guests.any(|it| it.id == seat.you() && it.asks)
        });
        let can_ask = seat.is_some_and(|(_, is_in)| is_in) && !asks;
        let (asking, leaving) = (self.visiting.clone(), self.visiting.clone());
        let ask = (!has_control).then(|| {
            let words = if asks {
                "Asked for control"
            } else {
                "Ask for control"
            };
            word_button("ask", words, Room::Bar)
                .primary()
                .available(can_ask)
                .tooltip("With control, you can change slides for everybody")
                .on_click(move |_, _, cx| asking.update(cx, Visiting::ask_for_control))
        });
        let leave = word_button("leave", "Leave", Room::Bar)
            .tooltip("Ends your visit. The presentation goes on.")
            .on_click(move |_, _, cx| leaving.update(cx, |it, cx| it.leave(cx).detach()));
        div().flex().gap(space::TIGHT).children(ask).child(leave)
    }
}
