//! When there were commits, and in which files most of them.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, div, px};
use onyx_git::Hotspot;
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::pieces::{figure, figures_row, heading, quiet, quiet_counts, row, sheet};
use super::{Data, InsightEvent, InsightPage, words};
use crate::words as said;

/// So many files are told.
const FILES: usize = 20;

impl InsightPage {
    pub(super) fn activity(&self, data: &Data, cx: &Context<Self>) -> AnyElement {
        let report = &data.report;
        let totals = report.totals;
        let days = totals.days as u64;
        let mean = (totals.commits as u64 * 10 + days / 2)
            .checked_div(days)
            .unwrap_or_default();
        let figures = figures_row()
            .child(figure(words::number(days), "active days", cx))
            .child(figure(
                words::number(totals.streak as u64),
                "days in a row at most",
                cx,
            ))
            .child(figure(
                format!("{}.{}", words::number(mean / 10), mean % 10),
                "commits on an active day",
                cx,
            ))
            .child(figure(words::number(totals.merges as u64), "merges", cx));
        let mut parts = vec![
            figures.into_any_element(),
            self.charts.days.clone().into_any_element(),
            self.charts.hours.clone().into_any_element(),
            self.charts.lines.clone().into_any_element(),
        ];
        if !report.hotspots.is_empty() {
            let files = self.files("Files changed most often", &report.hotspots, FILES, cx);
            parts.push(files.into_any_element());
        }
        sheet("activity", &self.scrolls[3], parts, cx)
    }

    /// Files, each a way to its commits.
    pub(super) fn files(
        &self,
        title: &'static str,
        files: &[Hotspot],
        most: usize,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let root = self.root(cx).cloned();
        let files = files.iter().take(most).enumerate().map(|(place, file)| {
            let (folder, name) = said::folder_and_name(&file.path);
            let commits = words::count(file.commits, "commit");
            let people = match file.people {
                1 => "1 person".to_owned(),
                many => format!("{many} people"),
            };
            let label = format!("{folder}{name}, {commits}");
            let path = root.as_ref().map(|root| file.path.in_folder(root));
            row(("hotspot", place), label, cx)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(palette.muted.hsla())
                                .child(folder),
                        )
                        .child(div().flex_none().max_w_full().truncate().child(name)),
                )
                .child(quiet(format!("{commits}, {people}"), cx).flex_none())
                .child(
                    quiet_counts(words::lines(file.lines), palette.sheet, cx)
                        .flex_none()
                        .min_w(px(110.0))
                        .text_right(),
                )
                .tooltip(|window, cx| {
                    let tip = "Show the history of this file";
                    gpui_kit::component::tooltip::Tooltip::new(tip).build(window, cx)
                })
                .on_click(cx.listener(move |_, _, _, cx| {
                    if let Some(path) = path.clone() {
                        cx.emit(InsightEvent::HistoryWanted(path));
                    }
                }))
                .test_support()
        });
        div()
            .flex()
            .flex_col()
            .child(div().pb(space::SMALL).child(heading(title)))
            .children(files.collect::<Vec<_>>())
    }
}
