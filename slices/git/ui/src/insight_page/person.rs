//! All about one person: who they are on the web, and what they did here.

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, FontWeight, Role, SharedString, div, px};
use onyx_git::{About, Account, Person, Report, Site};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::pieces::{
    Share, bar, color, dot, figure, figures_row, heading, line_figures, quiet, sheet,
};
use super::{Data, InsightPage, words};
use crate::faces::{Somebody, about, face, known};

/// So many languages and files are told.
const TOP: usize = 8;

impl InsightPage {
    /// `None` if there is no such person.
    pub(super) fn person(
        &self,
        data: &Data,
        report: &Arc<Report>,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let place = report.scope.person?;
        let person = data.insight.people().get(place)?;
        let mut parts = vec![self.who(person, cx).into_any_element()];
        let Some(own) = report.contributions.first() else {
            parts.push(quiet("No commits in this time.", cx).into_any_element());
            return Some(sheet("person", &self.scrolls[1], parts, cx));
        };
        let totals = report.totals;
        let all = data.report.totals.commits as u64;
        let share = words::share(totals.commits as u64, all);
        let figures = figures_row()
            .child(figure(words::number(totals.commits as u64), "commits", cx))
            .children(line_figures(totals.lines, cx))
            .child(figure(words::number(totals.days as u64), "active days", cx))
            .when(own.pull_requests > 0, |row| {
                let requests = words::number(own.pull_requests as u64);
                row.child(figure(requests, "pull requests merged", cx))
            });
        let (first, last) = own.time;
        let time = format!(
            "Made {share} of all commits, from {} to {}.",
            words::day(first),
            words::day(last)
        );
        let figures = div()
            .flex()
            .flex_col()
            .gap(space::MEDIUM)
            .child(figures)
            .child(quiet(time, cx));
        parts.push(figures.into_any_element());
        parts.push(self.charts.own_commits.clone().into_any_element());
        parts.push(self.charts.own_days.clone().into_any_element());
        if !report.languages.is_empty() {
            parts.push(Self::worked_in(data, report, cx).into_any_element());
        }
        if !report.hotspots.is_empty() {
            let files = self.files("Files changed most often", &report.hotspots, TOP, cx);
            parts.push(files.into_any_element());
        }
        Some(sheet("person", &self.scrolls[1], parts, cx))
    }

    /// The picture, the name, and what they tell about themselves.
    fn who(&self, person: &Person, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let repository = self.repository(cx);
        let somebody = Somebody {
            name: &person.name,
            email: person.email(),
            commit: Some(&person.example),
        };
        let account = repository
            .as_ref()
            .and_then(|repository| known(repository, somebody, cx)?.account);
        let about = repository
            .as_ref()
            .zip(account.as_ref())
            .and_then(|(repository, account)| about(repository, account, cx))
            .unwrap_or_default();
        let name = div()
            .id("person-name")
            .role(Role::Heading)
            .aria_label(person.name.to_string())
            .test_support()
            .text_lg()
            .font_weight(FontWeight::MEDIUM)
            .child(person.name.to_string());
        let bio = about.bio.clone().map(|bio| div().text_sm().child(bio));
        let emails = person.emails.iter().take(4).map(ToString::to_string);
        let emails = emails.collect::<Vec<_>>().join(", ");
        let program = person.is_bot.then(|| quiet("This is a program.", cx));
        div()
            .flex()
            .items_start()
            .gap(space::MEDIUM)
            .child(face(repository.as_ref(), somebody, px(64.0), cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(space::TIGHT)
                    .child(name)
                    .children(bio)
                    .child(quiet(emails, cx).truncate())
                    .children(program)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_x(space::MEDIUM)
                            .gap_y(space::TIGHT)
                            .text_color(palette.muted.hsla())
                            .children(told(&about, cx)),
                    ),
            )
            .children(account.map(account_button))
    }

    fn worked_in(data: &Data, report: &Report, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let shares: Vec<_> = report
            .languages
            .iter()
            .map(|worked| Share {
                name: worked.language.name,
                part: worked.lines.added + worked.lines.removed,
                color: color(&data.insight, worked.language, &palette),
            })
            .filter(|share| share.part > 0)
            .collect();
        let all: u64 = shares.iter().map(|share| share.part).sum();
        let names = shares.iter().take(TOP).map(|share| {
            let percent = words::share(share.part, all);
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(dot(share.color))
                .child(quiet(format!("{} {percent}", share.name), cx))
        });
        div()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .child(heading("Languages of the changed lines"))
            .child(bar("Share of changed lines", &shares))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(space::MEDIUM)
                    .gap_y(space::TIGHT)
                    .children(names.collect::<Vec<_>>()),
            )
    }
}

fn told(about: &About, cx: &Context<InsightPage>) -> Vec<AnyElement> {
    let followers = about.followers.map(|followers| {
        let followers = usize::try_from(followers).unwrap_or(usize::MAX);
        words::count(followers, "follower")
    });
    let facts = [
        (IconName::Building2, about.company.clone()),
        (IconName::MapPin, about.place.clone()),
        (IconName::Users, followers),
    ];
    let facts = facts
        .into_iter()
        .filter_map(|(icon, words)| Some((icon, words?)));
    let facts = facts.map(|(icon, words)| {
        div()
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .child(Icon::new(icon).with_size(px(13.0)))
            .child(quiet(words, cx))
            .into_any_element()
    });
    facts.collect()
}

fn account_button(account: Account) -> impl IntoElement {
    let icon = match account.site {
        Site::GitHub => IconName::Github,
        Site::GitLab => IconName::Globe,
    };
    let words = SharedString::from(account.login().to_owned());
    let tip = format!("Open {words} on {}", account.site.name());
    word_button("open-account", words, Room::Bar)
        .icon(icon)
        .accessibility_label(tip.clone())
        .tooltip(tip)
        .on_click(move |_, _, cx| cx.open_url(&account.page()))
}
