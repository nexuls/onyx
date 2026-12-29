//! How good the connections are (TLK-06): in a few words for the status bar of the pane, and
//! with all numbers below the list of guests.

use std::time::Duration;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Div, Entity, Role, SharedString, div, px};
use onyx_core::ByteSize;
use onyx_guests::{Grade, Host, Person, Quality, Way};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::{GuestsPanel, Sharing};

/// What the status bar of the pane tells while the talk is shared.
pub struct StatusParts {
    /// How many guests there are, and who has control.
    pub people: AnyElement,
    /// The connection that matters most. A click shows all of them.
    /// Empty until something was measured.
    pub connection: AnyElement,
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

/// Such as "good connection".
pub(crate) const fn grade(grade: Grade) -> &'static str {
    match grade {
        Grade::Good => "good connection",
        Grade::Fair => "fair connection",
        Grade::Poor => "poor connection",
    }
}

const fn way(way: Way) -> &'static str {
    match way {
        Way::Direct => "direct",
        Way::Meeting => "through the meeting point",
    }
}

fn milliseconds(time: Duration) -> String {
    match time.as_millis() {
        0 => "under 1 ms".to_owned(),
        some => format!("{some} ms"),
    }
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
    let name = person.name();
    let Some(it) = quality else {
        return format!("{name}: {}", missing(person));
    };
    let (latency, way) = (milliseconds(it.latency), way(it.way));
    let lost = it.loss.filter(|it| it.lost > 0);
    let lost = lost.map_or_else(String::new, |it| format!(", {} % lost", it.percent()));
    format!("{name}: {}, {latency}, {way}{lost}", grade(it.grade()))
}

/// Each number with its name.
fn numbers(it: &Quality) -> [(&'static str, String); 5] {
    let speed = |bytes| format!("{} per second", ByteSize::new(bytes));
    let latency = milliseconds(it.latency);
    let jitter = milliseconds(it.jitter);
    let lost = match it.loss {
        Some(it) => format!("{} of {} answers", it.lost, it.of),
        None if it.way == Way::Meeting => "Not measured this way".to_owned(),
        None => "Not measured yet".to_owned(),
    };
    [
        ("Latency", format!("{latency}, varies by {jitter}")),
        (
            "Slide change",
            it.delay.map_or_else(|| "None yet".to_owned(), milliseconds),
        ),
        ("Lost", lost),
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

fn connection(person: &Person, quality: Option<Quality>, cx: &App) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let number = usize::try_from(person.id().0).unwrap_or_default();
    let state = quality.map_or_else(
        || missing(person).to_owned(),
        |it| format!("{}, {}", grade(it.grade()), way(it.way)),
    );
    let is_poor = quality.is_some_and(|it| it.grade() == Grade::Poor);
    let numbers: Vec<_> = quality.iter().flat_map(numbers).collect();
    // For those who cannot see the lines.
    let spoken = numbers
        .iter()
        .map(|(name, value)| format!("{name}: {value}"));
    let spoken = SharedString::from(spoken.collect::<Vec<_>>().join(". "));
    let numbers = numbers.into_iter().map(|(name, value)| {
        let name = div().w(px(92.0)).flex_none().child(name);
        let value = div().min_w_0().text_color(palette.text.hsla()).child(value);
        div().flex().child(name).child(value)
    });
    div()
        .id(("connection", number))
        .role(Role::ListItem)
        .aria_label(SharedString::from(format!("{}: {state}", person.name())))
        .aria_value(spoken)
        .test_support()
        .p(space::SMALL)
        .rounded(radius::CONTROL)
        .border_1()
        .border_color(palette.hairline.hsla())
        .bg(palette.raised.hsla())
        .text_size(text::SMALL)
        .text_color(palette.muted.hsla())
        .child(
            div()
                .truncate()
                .text_sm()
                .text_color(palette.text.hsla())
                .child(SharedString::from(person.name().to_string())),
        )
        .child(
            div()
                .when(is_poor, |it| it.text_color(palette.danger.hsla()))
                .child(capital(&state)),
        )
        .children(numbers)
}

/// The same words at the beginning of a line.
pub(crate) fn capital(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}
