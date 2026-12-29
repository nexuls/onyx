//! The hand of a guest on the slide, and what all guests get to see of drawings (TLK-09).
//!
//! The rule is the same as for the slides. A guest only says what their hand does. The talk
//! draws with it, and what is on the slides after that goes to everybody, the guest included.

use std::time::Instant;

use onyx_talk::{Change, FromHost, GuestId, Mark, Touch};

use super::{Host, Order, Phase};
use crate::board::{Board, Dots};
use crate::room::Line;
use crate::visit::AGAIN;

/// What is drawn, and who draws.
#[derive(Debug, Default)]
pub(super) struct Drawing {
    board: Board,
    /// Whose hand is on the slide, or was there last. Nobody else has touched it since.
    hand: Option<GuestId>,
}

/// What the host remembers of a guest who sees drawings, and perhaps draws.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Sight {
    /// Of the last touch on this connection.
    touch: u32,
    /// Of the last change that they were told.
    change: u32,
    /// When they were told everything because they asked for it.
    asked: Option<Instant>,
}

impl Host {
    /// Everything on a slide is this now, for the audience as well.
    pub fn draw(&mut self, slide: u32, marks: Vec<Mark>) -> Vec<Order> {
        let changes = self.drawing.board.draw(slide, marks);
        self.tell_changes(&changes)
    }

    /// The lasers point there now.
    pub fn point(&mut self, dots: Dots) -> Vec<Order> {
        let change = self.drawing.board.point(dots);
        self.tell_changes(change.as_slice())
    }

    fn tell_changes(&mut self, changes: &[Change]) -> Vec<Order> {
        if changes.is_empty() {
            return Vec::new();
        }
        let inside = self.room.inside().filter(|it| it.line().is_some());
        let inside: Vec<_> = inside.map(super::Person::id).collect();
        let orders = inside.into_iter();
        orders
            .flat_map(|id| self.tell_drawn(id, changes.to_vec()))
            .collect()
    }

    /// Tells one guest. Each has their own numbers, since they do not begin at the same time.
    fn tell_drawn(&mut self, id: GuestId, changes: Vec<Change>) -> Vec<Order> {
        let Some(person) = self.room.guest(id) else {
            return Vec::new();
        };
        let Some(line) = person.line() else {
            return Vec::new();
        };
        let told = changes.into_iter().map(|change| {
            person.own.sight.change += 1;
            let number = person.own.sight.change;
            Order::Tell(line, FromHost::Drawn { number, change })
        });
        told.collect()
    }

    /// Somebody is in on a new connection, and knows nothing of what is drawn.
    pub(super) fn begin_drawing(&mut self, line: Line) -> Vec<Order> {
        let Some(person) = self.room.guest_on(line) else {
            return Vec::new();
        };
        // A page that was loaded again counts from the beginning.
        person.own.sight.touch = 0;
        let id = person.id();
        self.tell_drawn(id, self.drawing.board.whole())
    }

    /// A guest has missed something. Not too often, since all of it can be much.
    pub(super) fn draw_again(&mut self, line: Line, now: Instant) -> Vec<Order> {
        let rests = |at| now.saturating_duration_since(at) < AGAIN / 2;
        let Some(person) = self.room.guest_on(line) else {
            return Vec::new();
        };
        if person.own.sight.asked.is_some_and(rests) {
            return Vec::new();
        }
        person.own.sight.asked = Some(now);
        let id = person.id();
        self.tell_drawn(id, self.drawing.board.whole())
    }

    /// Has the talk do what a hand does, if it is that of the guest with control, and on the
    /// slide that the audience sees now.
    pub(super) fn touch(
        &mut self,
        line: Line,
        (number, seen): (u32, u32),
        touch: Touch,
    ) -> Vec<Order> {
        let Some(person) = self.room.guest_on(line) else {
            return Vec::new();
        };
        if number <= person.own.sight.touch {
            return Vec::new();
        }
        person.own.sight.touch = number;
        let id = person.id();
        let is_seen = matches!(self.phase, Phase::Still) && seen == self.shown.number;
        if self.control != Some(id) || !is_seen {
            return Vec::new();
        }
        self.drawing.hand = Some(id);
        vec![Order::Touch(touch)]
    }

    /// The hand of a guest does not stay on the slide without them, or without control.
    pub(super) fn rest_hand(&mut self) -> Option<Order> {
        let id = self.drawing.hand?;
        let is_there = self.room.guest(id).is_some_and(|it| it.line().is_some());
        if self.control == Some(id) && is_there {
            return None;
        }
        self.drawing.hand = None;
        Some(Order::Rest)
    }
}

#[cfg(test)]
mod tests;
