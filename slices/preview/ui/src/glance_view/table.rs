//! Spreadsheets and texts with values, which have cells.

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, EventEmitter, Task};
use onyx_core::{AbsPath, Category};
use onyx_preview::{Pages, Table, TableSource};

use super::prose::is_locked;
use super::{GlanceView, Shown, icon, sentence};
use crate::TalkStep;
use crate::table_view::TableView;

/// Large ones take some seconds.
const PATIENCE: Duration = Duration::from_millis(600);

/// What only the app can do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GlanceEvent {
    /// The user wants to change this file as a text.
    TextWanted(AbsPath),
    /// The document in a tab is presented, or not any more.
    Talk(TalkStep),
}

impl EventEmitter<GlanceEvent> for GlanceView {}

impl GlanceView {
    /// The table on screen, if there is one.
    pub(crate) const fn table(&self) -> Option<&Entity<TableView>> {
        match &self.shown {
            Shown::Table(table) => Some(table),
            Shown::Nothing
            | Shown::Waiting(_)
            | Shown::Picture(_)
            | Shown::Document(_)
            | Shown::Locked(_)
            | Shown::Office(_)
            | Shown::Prose(_)
            | Shown::Text(_)
            | Shown::Folder(_)
            | Shown::Bytes(_)
            | Shown::Icon { .. } => None,
        }
    }

    pub(super) fn read_table(path: AbsPath, source: TableSource, cx: &Context<Self>) -> Task<()> {
        let answer = Table::open(path.clone());
        let named = path.clone();
        let waiting = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(PATIENCE).await;
            let _ = view.update(cx, |view: &mut Self, cx| {
                let shown = view.table();
                if shown.is_none_or(|table| *table.read(cx).path() != named) {
                    let words = "Reading the table…".into();
                    view.replace(icon(&named, Category::Document)(Some(words)), cx);
                }
            });
        });
        cx.spawn(async move |view, cx| {
            // Given up together with this.
            let _waiting = waiting;
            let answer = answer.recv().await;
            let _ = view.update(cx, |view: &mut Self, cx| match (answer, source) {
                (Ok(Ok(table)), _) => view.show_table(path, source, table, cx),
                // It knows many more forms than we do. But not the password.
                (Ok(Err(error)), TableSource::Book(pages))
                    if pages != Pages::NoProgram && !is_locked(&error) =>
                {
                    log::info!("a spreadsheet is shown as pages: {error}");
                    view.show_office(path, pages, cx);
                }
                (Ok(Err(error)), _) => {
                    let reason = sentence(&error.to_string());
                    view.settle(icon(&path, Category::Document)(Some(reason)), cx);
                }
                (Err(_), _) => view.settle(icon(&path, Category::Document)(None), cx),
            });
        })
    }

    fn show_table(
        &mut self,
        path: AbsPath,
        source: TableSource,
        table: Table,
        cx: &mut Context<Self>,
    ) {
        let before = self.table().cloned();
        let before = before.filter(|before| *before.read(cx).path() == path);
        if let Some(before) = before {
            before.update(cx, |view, cx| view.renew(source, table, cx));
            self.coming = None;
            return cx.notify();
        }
        let glance = cx.weak_entity();
        let view = cx.new(|cx| TableView::new(path, source, table, glance, cx));
        self.settle(Shown::Table(view), cx);
    }
}
