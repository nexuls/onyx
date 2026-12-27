//! Puts the cells and what stands around them together, and hears the keys.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::table::DataTable;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Focusable as _, Role, Window, div};
use onyx_ui::tokens::text;

use super::TableView;
use super::find::Towards;
use crate::actions::{
    CloseField, CopyChosen, FindInDocument, FindNext, FindPrevious, NextSheet, PreviousSheet,
    TABLE, TYPING_IN_TABLE,
};

impl Render for TableView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cells = DataTable::new(&self.prepare(window, cx).state)
            .accessibility_label("Cells")
            .bordered(false)
            .xsmall();
        let context = if self.is_typing(window, cx) {
            TYPING_IN_TABLE
        } else {
            TABLE
        };
        div()
            .id("table")
            .role(Role::Group)
            .aria_label("Table")
            .key_context(context)
            .track_focus(&self.focus)
            .test_support()
            .size_full()
            .flex()
            .flex_col()
            .child(self.bar(cx))
            .children(self.find.as_ref().map(|find| self.find_row(find, cx)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .text_size(text::SMALL)
                    .child(cells),
            )
            .children(self.value(cx))
            .children(self.sheets(cx))
            .on_action(cx.listener(|view, _: &FindInDocument, window, cx| {
                view.open_find(window, cx);
            }))
            .on_action(cx.listener(|view, _: &CloseField, window, cx| view.close_find(window, cx)))
            .on_action(cx.listener(|view, _: &FindNext, _, cx| {
                view.find_next(Towards::End, cx);
            }))
            .on_action(cx.listener(|view, _: &FindPrevious, _, cx| {
                view.find_next(Towards::Start, cx);
            }))
            .on_action(cx.listener(|view, _: &CopyChosen, _, cx| view.copy(cx)))
            .on_action(cx.listener(|view, _: &NextSheet, window, cx| view.next_sheet(window, cx)))
            .on_action(cx.listener(|view, _: &PreviousSheet, window, cx| {
                view.previous_sheet(window, cx);
            }))
    }
}

impl TableView {
    /// Whether letters go into the field for finding.
    pub(crate) fn is_typing(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        let find = self.find.as_ref();
        find.is_some_and(|find| find.input.focus_handle(cx).is_focused(window))
    }
}
