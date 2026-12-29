//! How good the connections are (TLK-06): in a few words for the status bar of the pane, and
//! with all numbers below the list of guests.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Div, Entity, Role, SharedString, div};
use onyx_guests::{Grade, Host, Person, Quality};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::space;

use crate::numbers::{Connection, grade, in_short, latency, lost, milliseconds, speed, way};
use crate::{GuestsPanel, Sharing};

/// What the status bar of the pane tells while the talk is shared.
pub struct StatusParts {
    /// How many guests there are, and who has control.
    pub people: AnyElement,
    /// The connection that matters most. A click shows all of them.
    /// Empty until something was measured.
    pub connection: AnyElement,
    /// How many slides a guest has already, until that is all of them.
    pub slides: Option<AnyElement>,
}

/// `None` while nobody was let in.
#[must_use]
pub fn status_parts(sharing: &Entity<Sharing>, cx: &App) -> Option<StatusParts> {
    let state = sharing.read(cx);
    let host = state.host()?;
    let count = host.people().iter().filter(|it| it.is_in()).count();
    let guests = match count {
        0 => return None,
        1 => "1 guest".to_owned(),
        _ => format!("{count} guests"),
    };
    let words = SharedString::from(format!("{guests}, {}", held(host)));
    let people = div()
        .id("talk-people")
        .role(Role::Status)
        .aria_label("Guests in this presentation")
        .aria_value(words.clone())
        .test_support()
        .child(words);
    let connection = state.weakest().map(|(person, quality)| {
        let sharing = sharing.clone();
        word_button("connection", brief(person, quality), Room::Row)
            .ghost()
            .tooltip("How good the connections to all guests are")
            .on_click(move |_, _, cx| sharing.update(cx, Sharing::toggle_connections))
    });
    Some(StatusParts {
        people: people.into_any_element(),
        connection: div().children(connection).into_any_element(),
        slides: None,
    })
}

/// Who has control.
pub(crate) fn held(host: &Host) -> String {
    let mut people = host.people().iter();
    let holder = people.find(|it| Some(it.id()) == host.control());
    holder.map_or_else(
        || "you have control".to_owned(),
        |guest| format!("{} has control", guest.name()),
    )
}

/// Why there are no numbers.
fn missing(person: &Person) -> &'static str {
    if person.line().is_some() {
        "measuring the connection"
    } else {
        "not connected"
    }
}

fn brief(person: &Person, quality: Option<Quality>) -> String {
    let words = quality.map_or_else(|| missing(person).to_owned(), |it| in_short(&it));
    format!("{}: {words}", person.name())
}

/// Each number with its name.
fn numbers(it: &Quality) -> Vec<(&'static str, String)> {
    let delay = it.delay.map_or_else(|| "None yet".to_owned(), milliseconds);
    vec![
        ("Latency", latency(it)),
        ("Slide change", delay),
        ("Lost", lost(it)),
        ("To them", speed(it.to_guest)),
        ("From them", speed(it.from_guest)),
    ]
}

impl GuestsPanel {
    /// All numbers for each guest, once the speaker wants to see them.
    pub(crate) fn connections(&self, cx: &Context<Self>) -> Option<Div> {
        let sharing = self.sharing.read(cx);
        let shows = sharing.shows_connections();
        let guests = sharing.host()?.people().iter().filter(|it| it.is_in());
        let words = if shows {
            "Hide connections"
        } else {
            "Show connections"
        };
        let ours = self.sharing.clone();
        let button = word_button("show-connections", words, Room::Bar)
            .tooltip("How quick and how reliable the way to each guest is")
            .on_click(move |_, _, cx| {
                ours.update(cx, |it, cx| it.show_connections(!shows, cx));
            });
        let all = div().flex().flex_col().gap(space::SMALL);
        let all = all.child(div().flex().child(button));
        if !shows {
            return Some(all);
        }
        let rows = guests.map(|it| connection(it, sharing.quality(it), cx));
        let list = div()
            .id("connections")
            .role(Role::List)
            .aria_label("Connections")
            .test_support()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .children(rows);
        Some(all.child(list))
    }
}

fn connection(person: &Person, quality: Option<Quality>, cx: &App) -> AnyElement {
    let state = quality.map_or_else(
        || missing(person).to_owned(),
        |it| format!("{}, {}", grade(it.grade()), way(it.way)),
    );
    let connection = Connection {
        number: usize::try_from(person.id().0).unwrap_or_default(),
        name: SharedString::from(person.name().to_string()),
        state,
        is_poor: quality.is_some_and(|it| it.grade() == Grade::Poor),
        numbers: quality.iter().flat_map(numbers).collect(),
    };
    connection.draw(cx)
}
