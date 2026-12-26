//! The card beside a commit that the pointer rests on. It is as in VS Code: who wrote it
//! and when, the message, how much it changes, and its number.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, Pixels, Role, SharedString, Stateful, Window, anchored, canvas,
    deferred, div, point, px,
};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::HistoryView;
use super::flight::{Flight, Placed};
use super::summary::words_of;

pub(super) const WIDTH: Pixels = px(380.0);
/// Between the list and the card.
pub(super) const BESIDE: Pixels = px(12.0);

impl HistoryView {
    /// On the right of the list, level with its commit.
    pub(super) fn card(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (id, top) = self.card_in_sight(window, cx)?;
        let flight = &mut self.peeking.flight;
        let flight = flight.get_or_insert_with(|| Flight::new(id.clone(), window, cx));
        let placed = flight.step(&id, top, space::SMALL, window, cx);
        let measured = flight.measured.clone();
        // It is drawn once without being seen, to find out how high it is.
        let placed = placed.unwrap_or(Placed {
            top,
            height: px(1.0),
            seen: 0.0,
            words: 1.0,
        });
        if placed.words >= 1.0 {
            self.peeking.leaving = None;
        }
        let shown = self.peeking.shown.as_ref()?;
        let view = cx.weak_entity();
        let measure = canvas(
            move |bounds, window, cx| {
                if measured.replace(bounds.size.height) != bounds.size.height {
                    // Nothing can be drawn again before this frame is done.
                    window.defer(cx, move |_, cx| {
                        // Fails when the view is gone.
                        let _ = view.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, (), _, _| {},
        );
        let words = layer(shown.commit.id.as_str())
            .opacity(arriving(placed.words))
            .child(words_of(shown, cx))
            .child(measure.absolute().size_full());
        let leaving = self.peeking.leaving.as_ref().map(|left| {
            let words = layer(left.commit.id.as_str());
            words
                .opacity(arriving(1.0 - placed.words))
                .child(words_of(left, cx))
        });
        let palette = cx.strata().palette();
        let subject = &shown.commit.subject;
        let card = div()
            .id("commit-card")
            .role(Role::Tooltip)
            .aria_label(SharedString::from(format!("About the commit {subject}")))
            .test_support()
            .relative()
            .w(WIDTH)
            // With the line around it.
            .h(placed.height + px(2.0))
            .overflow_hidden()
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(palette.float.hsla())
            .shadow_md()
            .opacity(placed.seen)
            .text_size(text::SMALL)
            .text_color(palette.text.hsla())
            // Nothing below it hears the mouse.
            .occlude()
            .on_hover(cx.listener(|view, over: &bool, _, cx| view.point_at_card(*over, cx)))
            .children(leaving)
            .child(words);
        let left = self.scroll.0.borrow().base_handle.bounds().right() + BESIDE;
        let place = anchored().position(point(left, placed.top));
        let place = place.snap_to_window_with_margin(space::SMALL);
        Some(
            deferred(place.child(card))
                .with_priority(1)
                .into_any_element(),
        )
    }
}

/// As high as its words, however high the card is at the moment.
fn layer(id: &str) -> Stateful<Div> {
    let layer = div().id(SharedString::from(id.to_owned()));
    layer.absolute().top_0().left_0().w_full()
}

/// How much is seen of what comes. What leaves is gone by the middle, so that two texts
/// are never read through each other.
fn arriving(at: f32) -> f32 {
    ((at - 0.4) / 0.6).clamp(0.0, 1.0)
}
