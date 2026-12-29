//! How good the connection to the speaker is: in the status bar, and with all numbers below
//! the list of guests.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Entity, Role, SharedString, div};
use onyx_guests::{Grade, Quality};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::space;

use super::panel::held;
use super::{Phase, VisitPanel, Visiting};
use crate::StatusParts;
use crate::numbers::{
    Connection, capital, grade, in_short, latency, lost, milliseconds, speed, way,
};

impl Visiting {
    fn quality(&self) -> Option<Quality> {
        match &self.phase {
            Phase::On(visit) => visit.quality,
            Phase::Outside | Phase::Over(_) => None,
        }
    }

    /// Why there are no numbers.
    fn missing(&self) -> &'static str {
        if self.seat().is_some_and(|(_, is_in)| is_in) {
            "measuring the connection"
        } else {
            "not connected"
        }
    }
}

/// What the status bar of the pane tells a guest. `None` before they are in.
#[must_use]
pub fn visit_parts(visiting: &Entity<Visiting>, cx: &App) -> Option<StatusParts> {
    let state = visiting.read(cx);
    let (seat, _) = state.seat()?;
    let talk = seat.state()?;
    let guests = match talk.guests().len() {
        1 => "1 guest".to_owned(),
        count => format!("{count} guests"),
    };
    let held = held(talk, seat.you());
    let held = held
        .strip_prefix("You")
        .map_or(held.clone(), |rest| format!("you{rest}"));
    let words = SharedString::from(format!("{guests}, {held}"));
    let connection = state.quality();
    let connection = connection.map_or_else(|| state.missing().to_owned(), |it| in_short(&it));
    let ours = visiting.clone();
    let connection = word_button("connection", capital(&connection), Room::Row)
        .ghost()
        .tooltip("How good the connection to the speaker is")
        .on_click(move |_, _, cx| ours.update(cx, Visiting::toggle_numbers));
    let (loaded, count) = state.loaded;
    let slides = format!("Slides loaded {loaded} of {count}");
    let part = |id: &'static str, label: &'static str, words: SharedString| {
        div()
            .id(id)
            .role(Role::Status)
            .aria_label(label)
            .aria_value(words.clone())
            .test_support()
            .child(words)
            .into_any_element()
    };
    Some(StatusParts {
        people: part("talk-people", "Guests in this presentation", words),
        connection: connection.into_any_element(),
        slides: (loaded < count).then(|| part("talk-slides", "Slides loaded", slides.into())),
    })
}

impl VisitPanel {
    /// All numbers, once the guest wants to see them.
    pub(super) fn connection(&self, cx: &Context<Self>) -> Div {
        let visiting = self.visiting.read(cx);
        let shows = visiting.shows_numbers;
        let words = if shows {
            "Hide the connection"
        } else {
            "Show the connection"
        };
        let ours = self.visiting.clone();
        let button = word_button("show-connection", words, Room::Bar)
            .tooltip("How quick and how reliable the way to the speaker is")
            .on_click(move |_, _, cx| ours.update(cx, |it, cx| it.show_numbers(!shows, cx)));
        let quality = visiting.quality();
        let (loaded, count) = visiting.loaded;
        let numbers = shows.then(|| {
            let mut numbers: Vec<_> = quality.iter().flat_map(numbers).collect();
            numbers.push(("Slides here", format!("{loaded} of {count}")));
            let connection = Connection {
                number: 0,
                name: "Connection to the speaker".into(),
                state: quality.map_or_else(
                    || visiting.missing().to_owned(),
                    |it| format!("{}, {}", grade(it.grade()), way(it.way)),
                ),
                is_poor: quality.is_none_or(|it| it.grade() == Grade::Poor),
                numbers,
            };
            connection.draw(cx)
        });
        div()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .child(div().flex().child(button))
            .children(numbers)
    }
}

/// Each number with its name.
fn numbers(it: &Quality) -> Vec<(&'static str, String)> {
    let delay = it.delay;
    let delay = delay.map_or_else(|| "None by you yet".to_owned(), milliseconds);
    vec![
        ("Latency", latency(it)),
        ("Slide change", delay),
        ("Lost", lost(it)),
        ("Arrives", speed(it.to_guest)),
        ("Sent", speed(it.from_guest)),
    ]
}
