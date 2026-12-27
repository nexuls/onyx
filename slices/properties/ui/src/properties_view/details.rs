//! The page with what a file says about its content, and how the drive knows it.

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, FontWeight, Task, Window, div};
use jiff::ZonedDateTime;
use onyx_core::{AbsPath, EntryKind};
use onyx_properties::{Content, Control, Detail, Event, Facts, metadata};
use onyx_ui::tokens::{Palette, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::line::{line, value};
use super::{Form, PropertiesView};
use crate::detail_words;

/// Most files answer before anyone could read a word about waiting.
const PATIENCE: Duration = Duration::from_millis(150);

enum State {
    Asked,
    /// Still nothing, so it is said.
    Slow,
    There(Vec<Detail>),
    /// The reason in words.
    Failed(String),
}

/// What is said about the content. It is read when the page is opened.
pub(super) struct ContentDetails {
    form: Form,
    content: Content,
    state: State,
    control: Control,
    _follow: Task<()>,
    _waiting: Task<()>,
}

impl ContentDetails {
    pub(super) fn new(file: AbsPath, content: Content, form: Form, cx: &mut Context<Self>) -> Self {
        let job = metadata(file, content);
        let (control, events) = (job.control, job.events);
        let follow = cx.spawn(async move |view, cx| {
            let state = match events.recv().await {
                Ok(Event::Finished(Ok(details))) => State::There(details),
                Ok(Event::Finished(Err(error))) => {
                    log::debug!("no details: {error}");
                    State::Failed(format!("Nothing is known: {error}."))
                }
                Ok(Event::Asked(question)) => match question.about {},
                Err(_) => State::Failed("The file could not be understood.".into()),
            };
            // Fails when the dialog was closed.
            let _ = view.update(cx, |view: &mut Self, cx| {
                view.state = state;
                cx.notify();
            });
        });
        let waiting = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(PATIENCE).await;
            let _ = view.update(cx, |view: &mut Self, cx| {
                if matches!(view.state, State::Asked) {
                    view.state = State::Slow;
                    cx.notify();
                }
            });
        });
        Self {
            form,
            content,
            state: State::Asked,
            control,
            _follow: follow,
            _waiting: waiting,
        }
    }

    /// Whether everything is read.
    pub(super) const fn is_done(&self) -> bool {
        match self.state {
            State::There(_) | State::Failed(_) => true,
            State::Asked | State::Slow => false,
        }
    }
}

impl Drop for ContentDetails {
    fn drop(&mut self) {
        self.control.cancel();
    }
}

impl Render for ContentDetails {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let quiet = |words: String| {
            let words = div()
                .text_sm()
                .text_color(palette.muted.hsla())
                .child(words);
            vec![words]
        };
        let lines = match &self.state {
            State::Asked => Vec::new(),
            State::Slow => quiet("Reading the file…".into()),
            State::Failed(reason) => quiet(reason.clone()),
            State::There(details) if details.is_empty() => {
                quiet("The file says nothing about its content.".into())
            }
            State::There(details) => {
                let now = ZonedDateTime::now();
                let lines = details.iter().map(|detail| {
                    let (label, words) = detail_words::detail(detail, &now);
                    line(label, self.form, &palette).child(value(words))
                });
                lines.collect()
            }
        };
        section(detail_words::content(self.content), lines)
    }
}

fn section(title: &'static str, lines: Vec<Div>) -> Div {
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .pb(space::TIGHT)
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(lines)
}

impl PropertiesView {
    pub(super) fn details_page(&self, facts: &Facts, cx: &App) -> Div {
        let palette = cx.strata().palette();
        div()
            .flex()
            .flex_col()
            .gap(space::MEDIUM)
            .children(self.details.clone())
            .child(section(
                "On the drive",
                on_drive(facts, self.form, &palette),
            ))
    }
}

fn on_drive(facts: &Facts, form: Form, palette: &Palette) -> Vec<Div> {
    let Some(item) = facts.single() else {
        return Vec::new();
    };
    let row = |label, words| line(label, form, palette).child(value(words));
    let kind = facts.kind.as_ref();
    let inode = item.inode;
    // Every folder has several, one for each folder in it.
    let names = inode.filter(|_| item.entry.kind != EntryKind::Folder);
    let ending = item.path.as_path().extension();
    let ending = ending.filter(|_| item.entry.kind != EntryKind::Folder);
    [
        kind.map(|kind| row("MIME type", kind.name.clone())),
        ending.map(|ending| row("Extension", ending.to_string_lossy().into_owned())),
        inode.map(|inode| row("Inode", inode.number.to_string())),
        names.map(|inode| row("Hard links", detail_words::grouped(inode.names))),
    ]
    .into_iter()
    .flatten()
    .collect()
}
