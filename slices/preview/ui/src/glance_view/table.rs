//! Spreadsheets and texts with values, which have cells. A spreadsheet can also be shown as
//! the pages that `LibreOffice` makes of it.

use std::time::Duration;

use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Entity, EventEmitter, Task, div};
use onyx_core::{AbsPath, Category};
use onyx_preview::{Pages, PreviewError, Table, TableSource, Unreadable};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{bar, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{GlanceView, Shown, icon, sentence};
use crate::table_view::TableView;

/// Large ones take some seconds.
const PATIENCE: Duration = Duration::from_millis(600);

/// What only the app can do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GlanceEvent {
    /// The user wants to change this file as a text.
    TextWanted(AbsPath),
}

impl EventEmitter<GlanceEvent> for GlanceView {}

impl GlanceView {
    /// The table on screen, if there is one.
    pub(crate) const fn table(&self) -> Option<&Entity<TableView>> {
        match &self.shown {
            Shown::Table(table) => Some(table),
            Shown::Nothing
            | Shown::Picture(_)
            | Shown::Document(_)
            | Shown::Locked(_)
            | Shown::Office(_)
            | Shown::Text(_)
            | Shown::Folder(_)
            | Shown::Bytes(_)
            | Shown::Icon { .. } => None,
        }
    }

    pub(crate) fn show_as_pages(&mut self, path: AbsPath, cx: &mut Context<Self>) {
        self.as_pages = Some(path.clone());
        self.show(path, Category::Document, cx);
    }

    pub(super) fn show_as_table(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.as_pages.take() {
            self.show(path, Category::Document, cx);
        }
    }

    /// Stands above the pages of a spreadsheet, as a way back.
    pub(super) fn way_back(&self, cx: &Context<Self>) -> Option<Div> {
        let is_page = matches!(self.shown, Shown::Document(_) | Shown::Office(_));
        if !is_page || self.as_pages.is_none() {
            return None;
        }
        let palette = cx.strata().palette();
        let back = word_button("as-table", "Show as a table", Room::Row)
            .ghost()
            .on_click(cx.listener(|view, _, _, cx| view.show_as_table(cx)));
        Some(
            div()
                .flex_none()
                .h(bar::HEADER)
                .px(space::SMALL)
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(palette.hairline.hsla())
                .text_size(text::SMALL)
                .text_color(palette.muted.hsla())
                .child("As it would be printed")
                .child(back),
        )
    }

    /// Below the way back, if there is one.
    pub(super) fn with_way_back(&self, content: AnyElement, cx: &Context<Self>) -> AnyElement {
        match self.way_back(cx) {
            Some(back) => div()
                .size_full()
                .flex()
                .flex_col()
                .child(back)
                .child(div().flex_1().min_h_0().child(content))
                .into_any_element(),
            None => content,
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

const fn is_locked(error: &PreviewError) -> bool {
    matches!(error, PreviewError::Unreadable(Unreadable::Locked))
}
