//! Has the rules of [`Sharing`] do something, and passes on what they order.

use std::time::Instant;

use gpui_kit::Context;
use onyx_guests::{Host, Order, Wire};

use super::{Sharing, SharingEvent};

impl Sharing {
    /// Has the rules do something, and passes on what follows from it.
    pub(super) fn act(
        &mut self,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut Host, Instant) -> Vec<Order>,
    ) {
        let mut is_new = false;
        self.run(cx, |host, now| {
            let orders = act(host, now);
            is_new = !orders.is_empty();
            orders
        });
        if is_new {
            cx.notify();
        }
    }

    /// The same for what changes nothing here.
    pub(super) fn run(
        &mut self,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut Host, Instant) -> Vec<Order>,
    ) {
        if let Some(shared) = &mut self.shared {
            let orders = act(&mut shared.host, cx.background_executor().now());
            for event in send(&shared.wire, orders) {
                cx.emit(event);
            }
        }
    }
}

/// Passes on what is to be said, and gives what is to be done outside.
pub(super) fn send(wire: &Wire, orders: Vec<Order>) -> Vec<SharingEvent> {
    let mut events = Vec::new();
    for order in orders {
        match order {
            Order::Tell(line, words) => wire.tell(line, words),
            Order::Close(line) => wire.close(line),
            Order::Show(view) => events.push(SharingEvent::Wanted(view)),
            Order::Touch(touch) => events.push(SharingEvent::Touched(touch)),
            Order::Rest => events.push(SharingEvent::Rested),
        }
    }
    events
}
