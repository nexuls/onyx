//! How good one connection is, in words and in numbers. The speaker and the guests read the same.

use std::time::Duration;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Role, SharedString, div, px};
use onyx_core::ByteSize;
use onyx_guests::{Grade, Quality, Way};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

/// Such as "good connection".
pub(crate) const fn grade(grade: Grade) -> &'static str {
    match grade {
        Grade::Good => "good connection",
        Grade::Fair => "fair connection",
        Grade::Poor => "poor connection",
    }
}

pub(crate) const fn way(way: Way) -> &'static str {
    match way {
        Way::Direct => "direct",
        Way::Meeting => "through the meeting point",
    }
}

pub(crate) fn milliseconds(time: Duration) -> String {
    match time.as_millis() {
        0 => "under 1 ms".to_owned(),
        some => format!("{some} ms"),
    }
}

/// All that matters about a connection in one line.
pub(crate) fn in_short(it: &Quality) -> String {
    let (latency, way) = (milliseconds(it.latency), way(it.way));
    let lost = it.loss.filter(|it| it.lost > 0);
    let lost = lost.map_or_else(String::new, |it| format!(", {} % lost", it.percent()));
    format!("{}, {latency}, {way}{lost}", grade(it.grade()))
}

pub(crate) fn speed(bytes: u64) -> String {
    format!("{} per second", ByteSize::new(bytes))
}

pub(crate) fn latency(it: &Quality) -> String {
    let (latency, jitter) = (milliseconds(it.latency), milliseconds(it.jitter));
    format!("{latency}, varies by {jitter}")
}

pub(crate) fn lost(it: &Quality) -> String {
    match it.loss {
        Some(it) => format!("{} of {} answers", it.lost, it.of),
        None if it.way == Way::Meeting => "Not measured this way".to_owned(),
        None => "Not measured yet".to_owned(),
    }
}

/// The same words at the beginning of a line.
pub(crate) fn capital(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// One connection with all its numbers.
pub(crate) struct Connection {
    pub(crate) number: usize,
    /// Whom it leads to.
    pub(crate) name: SharedString,
    pub(crate) state: String,
    pub(crate) is_poor: bool,
    pub(crate) numbers: Vec<(&'static str, String)>,
}

impl Connection {
    pub(crate) fn draw(self, cx: &App) -> AnyElement {
        let palette = cx.strata().palette();
        let label = format!("{}: {}", self.name, self.state);
        // For those who cannot see the lines.
        let spoken = self.numbers.iter();
        let spoken = spoken.map(|(name, value)| format!("{name}: {value}"));
        let spoken = spoken.collect::<Vec<_>>().join(". ");
        let numbers = self.numbers.into_iter().map(|(name, value)| {
            let name = div().w(px(92.0)).flex_none().child(name);
            let value = div().min_w_0().text_color(palette.text.hsla()).child(value);
            div().flex().child(name).child(value)
        });
        let state = capital(&self.state);
        div()
            .id(("connection", self.number))
            .role(Role::ListItem)
            .aria_label(SharedString::from(label))
            .aria_value(SharedString::from(spoken))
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
                    .child(self.name),
            )
            .child(
                div()
                    .when(self.is_poor, |it| it.text_color(palette.danger.hsla()))
                    .child(state),
            )
            .children(numbers)
            .into_any_element()
    }
}
