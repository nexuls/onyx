//! Puts the places into the list, below their titles.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Axis, Context, Role, Window, div};
use onyx_places::Spot;
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, scroll_fade};

use super::keys::{
    CONTEXT, EjectDrive, FirstPlace, LastPlace, LeavePlaces, MovePinDown, MovePinUp, NextPlace,
    OpenPlace, OpenPlaceInNewTab, PreviousPlace, RemovePin,
};
use super::place::{Cursor, State, place};
use super::{PlaceEvent, PlacesView};

/// What is written above the first place of its kind.
pub(super) const fn title(spot: Spot<'_>) -> Option<&'static str> {
    match spot {
        Spot::Standard(..) | Spot::Trash => None,
        Spot::Pinned(_) => Some("Pinned"),
        Spot::Drive(_) | Spot::Dormant(_) => Some("Drives"),
    }
}

impl Render for PlacesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = div()
            .id("places")
            .role(Role::List)
            .aria_label("Places")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .track_scroll(&self.scroll)
            .on_action(cx.listener(|view, _: &PreviousPlace, _, cx| view.step(-1, cx)))
            .on_action(cx.listener(|view, _: &NextPlace, _, cx| view.step(1, cx)))
            .on_action(cx.listener(|view, _: &FirstPlace, _, cx| view.step(isize::MIN, cx)))
            .on_action(cx.listener(|view, _: &LastPlace, _, cx| view.step(isize::MAX, cx)))
            .on_action(cx.listener(|view, _: &OpenPlace, _, cx| {
                view.choose(PlaceEvent::Chosen, cx);
            }))
            .on_action(cx.listener(|view, _: &OpenPlaceInNewTab, _, cx| {
                view.choose(PlaceEvent::NewTabWanted, cx);
            }))
            .on_action(cx.listener(|view, _: &MovePinUp, _, cx| view.shift_pin(-1, cx)))
            .on_action(cx.listener(|view, _: &MovePinDown, _, cx| view.shift_pin(1, cx)))
            .on_action(cx.listener(|view, _: &RemovePin, _, cx| view.remove_pin(cx)))
            .on_action(cx.listener(|view, _: &EjectDrive, _, cx| view.release_at_cursor(cx)))
            .on_action(cx.listener(|_, _: &LeavePlaces, _, cx| cx.emit(PlaceEvent::Left)));
        let surface = cx.strata().palette().base.hsla();
        let list = list
            .test_support()
            .size_full()
            .overflow_y_scroll()
            // The gap beside the sidebar is all the space there is on the right.
            .pl(space::SMALL)
            .py(space::SMALL)
            .flex()
            .flex_col()
            .children(self.lines(window, cx));
        div().relative().size_full().child(list).child(scroll_fade(
            &self.scroll,
            Axis::Vertical,
            surface,
        ))
    }
}

impl PlacesView {
    fn lines(&self, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let muted = cx.strata().palette().muted.hsla();
        let current = self.board.around(&self.folder);
        // A mouse user knows where the pointer is and needs no second mark.
        let shows_cursor = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let cursor = self.cursor();
        let drives = |spot: &Spot<'_>| matches!(spot, Spot::Drive(_) | Spot::Dormant(_));
        let before_drives = self.board.spots().take_while(|spot| !drives(spot)).count();
        let mut lines = Vec::new();
        let mut above = None;
        for (position, spot) in self.board.spots().enumerate() {
            let title = title(spot);
            if title != above {
                let line = div().px(space::SMALL).pt(space::MEDIUM).pb(space::TIGHT);
                let line = line
                    .text_size(text::SMALL)
                    .text_color(muted)
                    .children(title);
                lines.push(line.into_any_element());
                above = title;
            }
            let state = State {
                current: current == Some(position),
                cursor: match cursor == position {
                    true if shows_cursor => Cursor::Outlined,
                    true => Cursor::Here,
                    false => Cursor::Elsewhere,
                },
                busy: self.is_busy(spot),
            };
            lines.push(place(
                spot,
                position.saturating_sub(before_drives),
                state,
                cx,
            ));
        }
        lines
    }
}
