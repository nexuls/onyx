//! Puts the name, the choice of time, the tabs and the part in front together.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, FontWeight, Role, SharedString, Window, div, px};
use onyx_git::{Head, Site};
use onyx_ui::components::{Loader, PageTab, PageTabs, Room, Segments, icon_button};
use onyx_ui::tokens::{bar, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, with_key};

use super::{InsightPage, InsightPart, Period, Progress, words};
use crate::actions::{INSIGHT, ReadAgain};
use crate::folder::Whereabouts;
use crate::words as said;

impl Render for InsightPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.catch_up(cx);
        let palette = cx.strata().palette();
        let body = self.body(window, cx);
        let tabs = self.data.is_some().then(|| self.tabs(cx));
        div()
            .id("insight")
            .key_context(INSIGHT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|page, _: &ReadAgain, _, cx| page.refresh(cx)))
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .text_color(palette.text.hsla())
            .child(self.header(cx))
            .children(tabs)
            .child(div().flex_1().min_h_0().child(body))
    }
}

impl InsightPage {
    fn header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let root = self.root(cx).unwrap_or(&self.path);
        let name = root.name().map(|name| name.display().to_string());
        let name = SharedString::from(name.unwrap_or_default());
        let branch = match self.folder.read(cx).whereabouts() {
            Whereabouts::In(model) => {
                let state = model.read(cx).state();
                state.map(|state| match &state.status.head {
                    Head::Branch { name, .. } => name.to_string(),
                    Head::Detached(id) => id.short().to_owned(),
                })
            }
            Whereabouts::Unknown | Whereabouts::Nowhere => None,
        };
        let title = div()
            .id("title")
            .role(Role::Heading)
            .aria_label(format!("Insight of {name}"))
            .test_support()
            .flex_none()
            .max_w_1_2()
            .truncate()
            .font_weight(FontWeight::MEDIUM)
            .child(name);
        let branch = branch.map(|branch| {
            let words = div().min_w_0().truncate().child(branch);
            words.text_color(palette.muted.hsla())
        });
        let progress = match self.progress {
            Progress::Reading(read, of) if self.data.is_some() => Some(reading(read, of)),
            Progress::Reading(..)
            | Progress::Quietly
            | Progress::Done
            | Progress::Empty
            | Progress::Failed(_) => None,
        };
        let progress = progress.map(|words| {
            let words = div().flex_none().child(words).text_size(text::SMALL);
            words.text_color(palette.muted.hsla())
        });
        div()
            .flex_none()
            .h(bar::HEADER)
            .px(space::MEDIUM)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .text_sm()
            .child(title)
            .children(branch)
            .child(div().flex_1())
            .children(progress)
            .children(self.project_button())
            .children(self.data.is_some().then(|| self.periods(cx)))
    }

    /// The way to its page on the web.
    fn project_button(&self) -> Option<impl IntoElement + use<>> {
        let project = self.project.clone()?;
        let words = format!("Open {} on {}", project.path(), project.site.name());
        let icon = match project.site {
            Site::GitHub => IconName::Github,
            Site::GitLab => IconName::Globe,
        };
        let button = icon_button("open-project", icon, Room::Bar)
            .accessibility_label(words.clone())
            .tooltip(words)
            .on_click(move |_, _, cx| cx.open_url(&project.address()));
        Some(button)
    }

    fn periods(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let options = [
            (Period::All, "All"),
            (Period::Year, "Year"),
            (Period::Quarter, "90 days"),
            (Period::Month, "30 days"),
        ];
        let page = cx.weak_entity();
        Segments::new("Time", self.period, options, move |period, _, cx| {
            // Fails when the page is gone.
            let _ = page.update(cx, |page, cx| page.set_period(period, cx));
        })
        .small()
    }

    fn tabs(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let tab = |page, title, icon| PageTab { page, title, icon };
        let tabs = vec![
            tab(
                InsightPart::Overview,
                "Overview",
                IconName::ChartNoAxesCombined,
            ),
            tab(InsightPart::Contributors, "Contributors", IconName::Users),
            tab(InsightPart::Languages, "Languages", IconName::CodeXml),
            tab(InsightPart::Activity, "Activity", IconName::CalendarDays),
        ];
        let page = cx.weak_entity();
        PageTabs::new(
            ("insight-tabs", cx.entity_id()),
            self.part,
            tabs,
            move |part, _, cx| {
                // Fails when the page is gone.
                let _ = page.update(cx, |page, cx| page.show(part, cx));
            },
        )
    }

    fn body(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let problem: Option<SharedString> = match self.folder.read(cx).whereabouts() {
            Whereabouts::Unknown => None,
            Whereabouts::Nowhere => Some("This is in no git repository.".into()),
            Whereabouts::In(model) => {
                let failure = model.read(cx).failure();
                failure.map(|error| said::failure(error).into())
            }
        };
        if let Some(words) = problem {
            return message(words, cx);
        }
        match &self.progress {
            Progress::Empty => return message("There are no commits yet.".into(), cx),
            Progress::Failed(words) => return Self::failed(words.clone(), cx),
            Progress::Quietly | Progress::Reading(..) | Progress::Done => {}
        }
        if let Some(data) = &self.data {
            if data.report.contributions.is_empty() {
                return message("There are no commits in this time.".into(), cx);
            }
            return match self.part {
                InsightPart::Overview => self.overview(data, cx),
                InsightPart::Contributors => self.contributors(data, window, cx),
                InsightPart::Languages => self.languages(data, cx),
                InsightPart::Activity => self.activity(data, cx),
            };
        }
        match self.progress {
            Progress::Reading(read, of) => Loader::new("insight-loader")
                .words(reading(read, of))
                .into_any_element(),
            Progress::Quietly | Progress::Done | Progress::Empty | Progress::Failed(_) => {
                div().into_any_element()
            }
        }
    }

    fn failed(words: SharedString, cx: &Context<Self>) -> AnyElement {
        let again = icon_button("read-again", IconName::RefreshCw, Room::Bar)
            .accessibility_label("Read everything again")
            .tooltip(with_key("Read everything again", &ReadAgain, cx))
            .on_click(cx.listener(|page, _, _, cx| page.refresh(cx)));
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .child(message(words, cx))
            .child(again)
            .into_any_element()
    }
}

fn reading(read: usize, of: usize) -> SharedString {
    let (read, of) = (words::number(read as u64), words::number(of as u64));
    format!("Reading commits: {read} of {of}").into()
}

fn message(words: SharedString, cx: &Context<InsightPage>) -> AnyElement {
    let message = div()
        .id("message")
        .role(Role::Status)
        .aria_label(words.clone())
        .max_w(px(480.0))
        .child(words)
        .test_support();
    div()
        .w_full()
        .p(space::LARGE)
        .flex()
        .justify_center()
        .text_center()
        .text_sm()
        .text_color(cx.strata().palette().muted.hsla())
        .child(message)
        .into_any_element()
}
