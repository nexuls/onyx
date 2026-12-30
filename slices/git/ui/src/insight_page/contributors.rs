//! Everybody who wrote something, beside all about the one who is chosen.

use std::ops::Range;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Axis, Context, Pixels, Role, ScrollStrategy, Window, div, px, uniform_list,
};
use onyx_git::{Contribution, Person};
use onyx_ui::components::Segments;
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _, scroll_fade};

use super::pieces::{quiet, quiet_counts};
use super::{Data, InsightPage, Order, words};
use crate::actions::{FirstEntry, LastEntry, NextEntry, PEOPLE, PreviousEntry};
use crate::beside::beside;
use crate::faces::{Somebody, face};

const ROW: Pixels = px(48.0);

impl InsightPage {
    /// Somebody else is chosen.
    pub(super) fn choose(&mut self, email: Arc<str>, cx: &mut Context<Self>) {
        if self.chosen.as_ref() != Some(&email) {
            self.chosen = Some(email);
            self.scrolls[1].set_offset(gpui_kit::Point::default());
            self.count_again(cx);
        }
    }

    /// Who is in the list, in the order that is chosen: places among the contributions.
    fn listed(&self, data: &Data, cx: &App) -> Vec<usize> {
        let typed = self.search.read(cx).value().to_lowercase();
        let fits = |person: &Person| {
            let mut texts = vec![person.name.to_lowercase()];
            texts.extend(person.emails.iter().map(|email| email.to_lowercase()));
            typed
                .split_whitespace()
                .all(|word| texts.iter().any(|text| text.contains(word)))
        };
        let all = &data.report.contributions;
        let mut listed: Vec<_> = (0..all.len())
            .filter(|place| fits(&data.insight.people()[all[*place].person]))
            .collect();
        match self.order {
            // They come like that.
            Order::Commits => {}
            Order::Lines => listed.sort_by_key(|place| {
                let lines = all[*place].lines;
                std::cmp::Reverse(lines.added + lines.removed)
            }),
            Order::Latest => listed.sort_by_key(|place| std::cmp::Reverse(all[*place].time.1)),
        }
        listed
    }

    /// Goes on in the list by so many people.
    pub(super) fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(data) = &self.data else {
            return;
        };
        let listed = self.listed(data, cx);
        let Some(last) = listed.len().checked_sub(1) else {
            return;
        };
        let person = |place: &usize| data.report.contributions[*place].person;
        let shown = data.person.as_ref().and_then(|report| report.scope.person);
        let now = listed.iter().position(|place| Some(person(place)) == shown);
        let next = now.map_or(0, |now| now.saturating_add_signed(by).min(last));
        let email = data.insight.people()[person(&listed[next])].email().into();
        self.people.scroll_to_item(next, ScrollStrategy::Top);
        self.choose(email, cx);
    }

    pub(super) fn contributors(
        &self,
        data: &Data,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let list = self.people(data, window, cx);
        let shown = data.person.as_ref();
        let shown = shown.and_then(|report| self.person(data, report, cx));
        beside("contributors", self.above_people(cx), list, shown, cx).into_any_element()
    }

    fn above_people(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let muted = cx.strata().palette().muted.hsla();
        let icon = Icon::new(IconName::Search).with_size(px(14.0));
        let search = Input::new(&self.search)
            .prefix(icon.text_color(muted))
            .cleanable(true)
            .text_sm()
            .aria_label("Search contributors");
        let options = [
            (Order::Commits, "Commits"),
            (Order::Lines, "Lines"),
            (Order::Latest, "Latest"),
        ];
        let page = cx.weak_entity();
        let order = Segments::new("Order", self.order, options, move |order, _, cx| {
            // Fails when the page is gone.
            let _ = page.update(cx, |page, cx| {
                page.order = order;
                page.people.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            });
        });
        div()
            .flex_none()
            .p(space::SMALL)
            .flex()
            .flex_col()
            .items_start()
            .gap(space::SMALL)
            .child(div().w_full().child(search))
            .child(order.small())
    }

    fn people(
        &self,
        data: &Data,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let listed = self.listed(data, cx);
        let focused = self.list_focus.is_focused(window);
        let surface = cx.strata().palette().sheet.hsla();
        let scroll = self.people.0.borrow().base_handle.clone();
        let count = listed.len();
        let draw = cx.processor(move |page: &mut Self, range: Range<usize>, _, cx| {
            let Some(data) = &page.data else {
                return Vec::new();
            };
            // The numbers can be others since the list was measured.
            let places = listed.get(range.clone()).unwrap_or_default();
            let people = places.iter().zip(range).filter_map(|(place, position)| {
                let one = data.report.contributions.get(*place)?;
                Some(page.person_row(data, one, position, focused, cx))
            });
            people.collect::<Vec<_>>()
        });
        let rows = uniform_list("people", count, draw).track_scroll(&self.people);
        let nobody = (count == 0).then(|| {
            let words = quiet("Nobody matches the search.", cx);
            words.p(space::MEDIUM).text_center()
        });
        div()
            .id("people-list")
            .role(Role::ListBox)
            .aria_label("Contributors")
            .aria_size_of_set(count)
            .key_context(PEOPLE)
            .track_focus(&self.list_focus)
            .test_support()
            .on_action(cx.listener(|page, _: &PreviousEntry, _, cx| page.step(-1, cx)))
            .on_action(cx.listener(|page, _: &NextEntry, _, cx| page.step(1, cx)))
            .on_action(cx.listener(|page, _: &FirstEntry, _, cx| page.step(isize::MIN, cx)))
            .on_action(cx.listener(|page, _: &LastEntry, _, cx| page.step(isize::MAX, cx)))
            .relative()
            .size_full()
            .px(space::SMALL)
            .children(nobody)
            .child(rows.size_full())
            .child(scroll_fade(&scroll, Axis::Vertical, surface))
            .vertical_scrollbar(&scroll)
    }

    fn person_row(
        &self,
        data: &Data,
        one: &Contribution,
        position: usize,
        focused: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let palette = cx.strata().palette();
        let person = &data.insight.people()[one.person];
        let shown = data.person.as_ref().and_then(|report| report.scope.person);
        let is_chosen = shown == Some(one.person);
        let commits = words::count(one.commits, "commit");
        let about = match self.order {
            Order::Commits | Order::Lines => format!("{commits}, {}", words::lines(one.lines)),
            Order::Latest => format!("{commits}, last on {}", words::day(one.time.1)),
        };
        let who = Somebody {
            name: &person.name,
            email: person.email(),
            commit: Some(&person.example),
        };
        let email: Arc<str> = person.email().into();
        let hover = palette.hover.hsla();
        let ground = if is_chosen {
            palette.selection
        } else {
            palette.sheet
        };
        let edge = if is_chosen && focused {
            palette.accent.hsla()
        } else {
            gpui_kit::transparent_black()
        };
        div()
            .id(("person", position))
            .role(Role::ListBoxOption)
            .aria_label(format!("{}, {about}", person.name))
            .aria_selected(is_chosen)
            .aria_position_in_set(position + 1)
            .test_support()
            .w_full()
            .h(ROW)
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(px(10.0))
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(edge)
            .cursor_pointer()
            .map(|row| {
                if is_chosen {
                    row.bg(palette.selection.hsla())
                } else {
                    row.hover(|row| row.bg(hover))
                }
            })
            .on_click(cx.listener(move |page, _, window, cx| {
                window.focus(&page.list_focus, cx);
                page.choose(Arc::clone(&email), cx);
            }))
            .child(face(self.repository(cx).as_ref(), who, px(28.0), cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().truncate().child(person.name.to_string()))
                    .child(quiet_counts(about, ground, cx).truncate()),
            )
            .into_any_element()
    }
}
