//! What it is written in: how much of each language is there now, and who worked in it.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Div, Role, SharedString, div, px};
use onyx_git::{Spoken, Worked};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, figures};

use super::overview::shares;
use super::pieces::{bar, color, dot, heading, quiet, sheet};
use super::{Data, InsightPage, words};
use crate::faces::{Somebody, face};

/// So many faces are beside a language.
const FACES: usize = 5;

impl InsightPage {
    pub(super) fn languages(&self, data: &Data, cx: &Context<Self>) -> AnyElement {
        let all = data.insight.languages();
        if all.is_empty() {
            let nothing = quiet("There are no texts in the last commit.", cx);
            return sheet(
                "languages",
                &self.scrolls[2],
                vec![nothing.into_any_element()],
                cx,
            );
        }
        let mut parts = Vec::new();
        let shares = shares(data, &cx.strata().palette());
        for (title, about, is_code) in [
            ("Code", "in the last commit", true),
            ("Texts and data", "in the last commit", false),
        ] {
            let kind: Vec<_> = all
                .iter()
                .filter(|one| one.language.is_code() == is_code)
                .collect();
            if kind.is_empty() {
                continue;
            }
            let lines: u64 = kind.iter().map(|one| one.lines).sum();
            let files: usize = kind.iter().map(|one| one.files).sum();
            let (files, count) = (words::count(files, "file"), words::number(lines));
            let head = div()
                .flex()
                .items_baseline()
                .gap(space::SMALL)
                .child(heading(title))
                .child(quiet(format!("{count} lines in {files} {about}"), cx));
            let rows = kind.iter().map(|one| self.language(data, one, lines, cx));
            let part = div()
                .flex()
                .flex_col()
                .child(head)
                .when(is_code, |part| {
                    part.child(
                        div()
                            .py(space::MEDIUM)
                            .child(bar("Share of lines", &shares)),
                    )
                })
                .child(titles(cx))
                .children(rows.collect::<Vec<_>>());
            parts.push(part.into_any_element());
        }
        let note = "Lines changed and people belong to the time that is chosen above. Lock \
                    files and code of others are not counted.";
        parts.push(quiet(note, cx).into_any_element());
        sheet("languages", &self.scrolls[2], parts, cx)
    }

    fn language(
        &self,
        data: &Data,
        one: &Spoken,
        all: u64,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let mut worked = data.report.languages.iter();
        let worked = worked.find(|worked| worked.language == one.language);
        let changed = worked.map(|worked| worked.lines.added + worked.lines.removed);
        let percent = words::share(one.lines, all);
        let name = one.language.name;
        let files = words::count(one.files, "file");
        let lines = words::number(one.lines);
        columns(
            div()
                .flex()
                .items_center()
                .gap(space::SMALL)
                .child(dot(color(&data.insight, one.language, &palette)))
                .child(div().min_w_0().truncate().child(name)),
            [
                percent.clone(),
                lines.clone(),
                words::number(one.files as u64),
                words::number(changed.unwrap_or_default()),
            ],
            worked.map(|worked| self.writers(data, worked, cx)),
        )
        .id(name)
        .role(Role::Group)
        .aria_label(format!("{name}: {percent}, {lines} lines in {files}"))
        .test_support()
        .py(px(7.0))
        .border_t_1()
        .border_color(palette.hairline.hsla())
        .text_sm()
    }

    /// Who wrote most of the new lines.
    fn writers(&self, data: &Data, worked: &Worked, cx: &Context<Self>) -> AnyElement {
        let repository = self.repository(cx);
        let all: u64 = worked.people.iter().map(|(_, lines)| lines).sum();
        let faces = worked.people.iter().take(FACES).map(|(place, lines)| {
            let person = &data.insight.people()[*place];
            let who = Somebody {
                name: &person.name,
                email: person.email(),
                commit: Some(&person.example),
            };
            let percent = words::share(*lines, all);
            let tip = SharedString::from(format!("{}, {percent} of new lines", person.name));
            div()
                .id(("writer", *place))
                .child(face(repository.as_ref(), who, px(20.0), cx))
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        });
        let more = worked.people.len().saturating_sub(FACES);
        div()
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .children(faces.collect::<Vec<_>>())
            .children((more > 0).then(|| quiet(format!("+{more}"), cx)))
            .into_any_element()
    }
}

/// The name, then numbers that stand at the right, then who.
fn columns<T: IntoElement>(
    name: impl IntoElement,
    numbers: [T; 4],
    who: Option<AnyElement>,
) -> Div {
    let numbers = numbers.map(|number| {
        div()
            .w(px(84.0))
            .flex_none()
            .flex()
            .justify_end()
            .font_features(figures())
            .child(number)
    });
    div()
        .w_full()
        .flex()
        .items_center()
        .child(div().flex_1().min_w(px(110.0)).child(name))
        .children(numbers)
        .child(
            div()
                .w(px(172.0))
                .flex_none()
                .pl(space::LARGE)
                .children(who),
        )
}

fn titles(cx: &App) -> Div {
    let titles = ["Share", "Lines", "Files", "Changed"];
    let people = div().child("People").into_any_element();
    columns(div().child("Language"), titles, Some(people))
        .py(px(5.0))
        .text_size(text::SMALL)
        .text_color(cx.strata().palette().muted.hsla())
}
