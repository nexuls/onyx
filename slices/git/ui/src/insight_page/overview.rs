//! The first part: the large numbers, when it happened, who did most, and in what.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, div, px};
use onyx_ui::tokens::space;

use super::pieces::{
    Share, bar, color, dot, figure, figures_row, heading, line_figures, quiet, row, sheet,
};
use super::{Data, InsightPage, InsightPart, words};
use crate::faces::{Somebody, face};
use onyx_ui::ActiveStrata as _;

/// So many people and languages are here. The others have a page of their own.
const TOP: usize = 6;

impl InsightPage {
    pub(super) fn overview(&self, data: &Data, cx: &mut Context<Self>) -> AnyElement {
        let totals = data.report.totals;
        let figures = figures_row()
            .child(figure(words::number(totals.commits as u64), "commits", cx))
            .child(figure(
                words::number(data.report.contributions.len() as u64),
                "contributors",
                cx,
            ))
            .children(line_figures(totals.lines, cx))
            .child(figure(
                words::number(totals.files as u64),
                "files changed",
                cx,
            ))
            .child(figure(words::number(totals.days as u64), "active days", cx));
        let both = div()
            .flex()
            .flex_wrap()
            .gap(px(32.0))
            .child(self.top_people(data, cx))
            .child(Self::top_languages(data, cx));
        let parts = vec![
            figures.into_any_element(),
            self.charts.commits.clone().into_any_element(),
            both.into_any_element(),
            Self::facts(data, cx).into_any_element(),
        ];
        sheet("overview", &self.scrolls[0], parts, cx)
    }

    fn top_people(&self, data: &Data, cx: &Context<Self>) -> impl IntoElement + use<> {
        let repository = self.repository(cx);
        let all = data.report.totals.commits as u64;
        let people = data.report.contributions.iter().take(TOP);
        let people = people.map(|one| {
            let person = &data.insight.people()[one.person];
            let commits = words::count(one.commits, "commit");
            let who = Somebody {
                name: &person.name,
                email: person.email(),
                commit: Some(&person.example),
            };
            let email = person.email().into();
            row(
                ("top-person", one.person),
                format!("{}, {commits}", person.name),
                cx,
            )
            .child(face(repository.as_ref(), who, px(24.0), cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(person.name.to_string()),
            )
            .child(quiet(
                format!("{commits}, {}", words::share(one.commits as u64, all)),
                cx,
            ))
            .on_click(cx.listener(move |page, _, _, cx| {
                page.choose(std::sync::Arc::clone(&email), cx);
                page.show(InsightPart::Contributors, cx);
            }))
            .test_support()
        });
        div()
            .flex_1()
            .min_w(px(300.0))
            .flex()
            .flex_col()
            .child(div().pb(space::SMALL).child(heading("Most commits")))
            .children(people.collect::<Vec<_>>())
    }

    fn top_languages(data: &Data, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let shares = shares(data, &palette);
        let all: u64 = shares.iter().map(|share| share.part).sum();
        let names = shares.iter().take(TOP).map(|share| {
            div()
                .py(px(5.0))
                .flex()
                .items_center()
                .gap(space::SMALL)
                .text_sm()
                .child(dot(share.color))
                .child(div().flex_1().min_w_0().truncate().child(share.name))
                .child(quiet(words::share(share.part, all), cx))
        });
        let names: Vec<_> = names.collect();
        let is_empty = names.is_empty();
        div()
            .flex_1()
            .min_w(px(300.0))
            .flex()
            .flex_col()
            .child(div().pb(space::MEDIUM).child(heading("Languages now")))
            .when(!is_empty, |part| part.child(bar("Share of lines", &shares)))
            .when(is_empty, |part| part.child(quiet("There is no code.", cx)))
            .child(div().pt(space::SMALL).children(names))
    }

    /// What can be said in a sentence.
    fn facts(data: &Data, cx: &Context<Self>) -> impl IntoElement + use<> {
        let report = &data.report;
        let totals = report.totals;
        let half = report.half();
        let half = match half {
            0 => None,
            1 if report.contributions.len() == 1 => None,
            1 => Some("One person made half of all commits.".to_owned()),
            half => Some(format!("{half} people made half of all commits.")),
        };
        let busiest = report.busiest().map(|(weekday, hour)| {
            format!("Most commits are made on {}.", words::hour(weekday, hour))
        });
        let streak =
            (totals.streak > 1).then(|| format!("The longest streak is {} days.", totals.streak));
        let merges = (totals.merges > 0).then(|| {
            let merges = words::count(totals.merges, "merge");
            format!("{merges} brought branches together, and are not counted above.")
        });
        let facts = [half, busiest, streak, merges].into_iter().flatten();
        div()
            .flex()
            .flex_col()
            .gap(space::TIGHT)
            .child(heading("Good to know"))
            .children(facts.map(|fact| quiet(fact, cx)).collect::<Vec<_>>())
    }
}

/// How much of the code is in each language now.
pub(super) fn shares(data: &Data, palette: &onyx_ui::tokens::Palette) -> Vec<Share> {
    let code = data.insight.languages().iter();
    let code = code.filter(|one| one.language.is_code());
    code.map(|one| Share {
        name: one.language.name,
        part: one.lines,
        color: color(&data.insight, one.language, palette),
    })
    .collect()
}
