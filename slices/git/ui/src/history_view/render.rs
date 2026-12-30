//! Puts the search, the commits and a line about them together.

use std::ops::Range;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Axis, ClickEvent, Context, RenderImage, Role, SharedString, Window, div, px,
    uniform_list,
};
use jiff::ZonedDateTime;
use onyx_git::HistoryOf;
use onyx_ui::components::{Loader, Segments};
use onyx_ui::tokens::{button, radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, date_in_words, scroll_fade};

use super::row::Row;
use super::{HistoryEvent, HistoryView, Progress, words};
use crate::actions::{
    COMMITS, FirstCommit, HISTORY, LastCommit, LeaveSearch, NextCommit, OpenCommit, PageDown,
    PageUp, PreviousCommit, SearchCommits,
};
use crate::faces::{Somebody, known};
use crate::{Choice, Ground};

impl Render for HistoryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        div()
            .id("history")
            .key_context(HISTORY)
            .on_action(cx.listener(|view, _: &SearchCommits, window, cx| {
                view.search
                    .update(cx, |search, cx| search.focus(window, cx));
            }))
            .on_action(cx.listener(|view, _: &LeaveSearch, window, cx| {
                view.leave_search(window, cx);
            }))
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .text_color(palette.text.hsla())
            .child(self.header(cx))
            .children(self.failure(cx))
            .child(self.body(window, cx))
            .children(self.card(window, cx))
    }
}

impl HistoryView {
    fn header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let icon = Icon::new(IconName::Search).with_size(px(14.0));
        let compact = self.ground == Ground::Base;
        let search = Input::new(&self.search)
            // As high as the choice beside it. `h` is only for fields of many lines.
            .when(compact, |field| field.small().min_h(button::BAR + px(2.0)))
            .map(|field| self.ground.text(field))
            .prefix(icon.text_color(cx.strata().palette().muted.hsla()))
            .cleanable(true)
            .aria_label("Search commits");
        let branches = match self.of() {
            Some(of @ (HistoryOf::AllBranches | HistoryOf::CurrentBranch)) => Some(of.clone()),
            Some(HistoryOf::Folder(_) | HistoryOf::File(_)) | None => None,
        };
        let view = cx.weak_entity();
        let branches = branches.map(|of| {
            let options = [(true, "All"), (false, "Current")];
            let segments = Segments::new(
                "Branches",
                of == HistoryOf::AllBranches,
                options,
                move |all, _, cx| {
                    let of = if all {
                        HistoryOf::AllBranches
                    } else {
                        HistoryOf::CurrentBranch
                    };
                    // Fails when the view is gone.
                    let _ = view.update(cx, |view, cx| view.set_of(of, cx));
                },
            );
            if compact { segments.small() } else { segments }
        });
        div()
            .flex_none()
            .px(space::SMALL)
            .pb(space::SMALL)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .child(div().flex_1().min_w_0().child(search))
            .children(branches)
    }

    fn body(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let place = div().flex_1().min_h_0();
        if self.count() > 0 {
            return place.child(self.list(window, cx)).into_any_element();
        }
        if matches!(self.progress, Progress::Quietly | Progress::Long) && self.finding.is_none() {
            let loader = Loader::new("history-loader").words("Reading the history…");
            return place
                .track_focus(&self.focus)
                .child(loader)
                .into_any_element();
        }
        let words: Option<SharedString> = match (&self.progress, &self.finding) {
            (Progress::Failed(words), _) => Some(words.clone()),
            (Progress::Quietly, _) => None,
            (Progress::Long | Progress::Done, Some(finding)) if !finding.is_done() => None,
            (Progress::Long, _) => Some("Reading the history…".into()),
            (Progress::Done, Some(_)) if self.commits.count() > 0 => {
                Some("No commit matches the search.".into())
            }
            (Progress::Done, _) => Some(words::nothing(self.of()).into()),
        };
        let words = words.map(|words| {
            // Words of git can be longer than a line.
            let message = div().min_w_0().text_center().id("message");
            let message = message.role(Role::Status);
            let message = message.aria_label(words.clone()).child(words);
            message.test_support()
        });
        let muted = cx.strata().palette().muted.hsla();
        place
            .p(space::LARGE)
            .flex()
            .justify_center()
            .text_sm()
            .text_color(muted)
            // The keys work here too, for example to go back to the search.
            .track_focus(&self.focus)
            .children(words)
            .into_any_element()
    }

    fn list(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let focused = self.focus.is_focused(window);
        let surface = self.ground.color(&cx.strata().palette()).hsla();
        let scroll = self.scroll.0.borrow().base_handle.clone();
        let draw = cx.processor(move |view, range, _, cx| view.rows(range, focused, cx));
        let rows = uniform_list("commits", self.count(), draw).track_scroll(&self.scroll);
        let list = div()
            .id("commit-list")
            .role(Role::ListBox)
            .aria_label("Commits")
            .aria_size_of_set(self.count())
            .key_context(COMMITS)
            .track_focus(&self.focus)
            .test_support()
            .relative()
            .size_full()
            .px(space::SMALL)
            .on_scroll(cx.listener(|view, _, _, cx| view.stop_peeking(cx)));
        with_commands(list, cx)
            .child(rows.size_full())
            .child(scroll_fade(&scroll, Axis::Vertical, surface))
            .vertical_scrollbar(&scroll)
    }

    fn rows(&self, range: Range<usize>, focused: bool, cx: &Context<Self>) -> Vec<AnyElement> {
        let now = ZonedDateTime::now();
        if self.finding.is_none() {
            let rows = self.commits.rows(range).into_iter();
            let rows = rows.map(|(position, commit, graph)| {
                let date = date_in_words(commit.time, &now).into();
                let row = Row::new(commit, date, graph);
                (position, commit, row.with_picture(self.picture(commit, cx)))
            });
            return rows
                .map(|(position, commit, row)| self.draw_row(position, commit, row, focused, cx))
                .collect();
        }
        // The graph would have gaps between commits that are not next to each other. The
        // list may also have changed since it was measured.
        let rows = range.filter_map(|position| Some((position, self.commit(position)?)));
        rows.map(|(position, commit)| {
            let date = date_in_words(commit.time, &now).into();
            let row = Row::new(commit, date, None);
            let row = row.with_picture(self.picture(commit, cx));
            self.draw_row(position, commit, row, focused, cx)
        })
        .collect()
    }

    /// Of the author. Not in the sidebar, where a commit has one narrow line.
    fn picture(&self, commit: &onyx_git::Commit, cx: &App) -> Option<Arc<RenderImage>> {
        let (repository, _) = self.about.as_ref()?;
        let who = Somebody {
            name: &commit.author,
            email: &commit.email,
            commit: Some(&commit.id),
        };
        let is_wide = self.ground == Ground::Sheet;
        is_wide.then(|| known(repository, who, cx))??.picture
    }

    fn draw_row(
        &self,
        position: usize,
        commit: &onyx_git::Commit,
        row: Row,
        focused: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let strata = cx.strata();
        let palette = strata.palette();
        let chosen = self.chosen.as_ref() == Some(&commit.id);
        let (id, below) = (commit.id.clone(), commit.id.clone());
        let hover = self.ground.hover(&palette);
        let outline = (chosen && focused).then(|| {
            let outline = div().absolute().inset_0().rounded(radius::CONTROL);
            outline.border_1().border_color(palette.accent.hsla())
        });
        div()
            .id(("commit", position))
            .role(Role::ListBoxOption)
            .aria_label(words::row(commit, &row.date))
            .aria_selected(chosen)
            .aria_position_in_set(position + 1)
            .test_support()
            .relative()
            .h(self.ground.commit(cx))
            .w_full()
            .rounded(radius::CONTROL)
            .cursor_pointer()
            .map(|row| self.ground.text(row))
            .map(|row| {
                if chosen {
                    row.bg(palette.selection.hsla())
                } else {
                    row.hover(|row| row.bg(hover))
                }
            })
            .on_hover(cx.listener(move |view, over: &bool, _, cx| {
                view.point_at(&below, *over, cx);
            }))
            .on_click(cx.listener(move |view, click: &ClickEvent, window, cx| {
                window.focus(&view.focus, cx);
                // It would lie on what opens now.
                view.stop_peeking(cx);
                view.chosen = Some(id.clone());
                let choice = Choice::of(click);
                cx.emit(HistoryEvent(id.clone(), choice));
                cx.notify();
            }))
            .child(row.draw(self.ground))
            .children(outline)
            .into_any_element()
    }

    /// Why commits are missing below those that are there.
    fn failure(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let words = match &self.progress {
            Progress::Failed(words) if self.count() > 0 => words.clone(),
            Progress::Failed(_) | Progress::Quietly | Progress::Long | Progress::Done => {
                return None;
            }
        };
        let words = div()
            .id("failure")
            .role(Role::Status)
            .aria_label(words.clone())
            .px(space::MEDIUM)
            .pb(space::SMALL)
            .text_size(text::SMALL)
            .text_color(cx.strata().palette().muted.hsla())
            .child(words);
        Some(words.test_support().into_any_element())
    }
}

/// Connects the keys of the list.
fn with_commands<E: InteractiveElement>(list: E, cx: &Context<HistoryView>) -> E {
    list.on_action(cx.listener(|view, _: &PreviousCommit, _, cx| view.step(-1, cx)))
        .on_action(cx.listener(|view, _: &NextCommit, _, cx| view.step(1, cx)))
        .on_action(cx.listener(|view, _: &PageUp, _, cx| view.step(-view.page(cx), cx)))
        .on_action(cx.listener(|view, _: &PageDown, _, cx| view.step(view.page(cx), cx)))
        .on_action(cx.listener(|view, _: &FirstCommit, _, cx| view.go_to(0, cx)))
        .on_action(cx.listener(|view, _: &LastCommit, _, cx| view.go_to(usize::MAX, cx)))
        .on_action(cx.listener(|view, _: &OpenCommit, _, cx| view.open_chosen(cx)))
}
