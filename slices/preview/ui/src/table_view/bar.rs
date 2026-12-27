//! What stands around the cells: buttons and the field for finding above them, and the chosen
//! cell and the names of the sheets below.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Action, App, Context, Div, Focusable as _, Pixels, Role, Stateful, div, px};
use onyx_core::AbsPath;
use onyx_preview::{Pages, TableSource};
use onyx_ui::components::{Available as _, Room, icon_button, word_button};
use onyx_ui::tokens::{bar, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::find::Find;
use super::{TableView, address};
use crate::actions::{
    CloseField, CopyChosen, FindInDocument, FindNext, FindPrevious, TABLE, TYPING_IN_TABLE,
};
use crate::{GlanceEvent, GlanceView};

/// Some lines of a long value. More can be scrolled to.
const VALUE: Pixels = px(96.0);

impl TableView {
    pub(super) fn bar(&self, cx: &Context<Self>) -> Div {
        let sheet = self.shown();
        let size = format!(
            "{}{}, {}",
            // The rest has no room here.
            if sheet.is_cut() { "The first " } else { "" },
            counted(sheet.rows(), "row"),
            counted(sheet.columns(), "column")
        );
        let other = match self.source {
            TableSource::Text => Some(self.leave_button(
                "Edit as text",
                IconName::SquarePen,
                |_, path, cx| cx.emit(GlanceEvent::TextWanted(path)),
            )),
            TableSource::Book(Pages::Kept | Pages::ToMake) => Some(self.leave_button(
                "Show as pages",
                IconName::FileText,
                GlanceView::show_table_as_pages,
            )),
            TableSource::Book(Pages::NoProgram) => None,
        };
        row(cx)
            .border_b_1()
            .child(div().min_w_0().truncate().child(size))
            .child(div().flex_1())
            .child(
                self.button(IconName::Search, "Find", &FindInDocument, cx)
                    .selected(self.find.is_some()),
            )
            .children(other)
    }

    /// A button that shows the file in another way.
    fn leave_button(
        &self,
        words: &'static str,
        icon: IconName,
        does: fn(&mut GlanceView, AbsPath, &mut Context<GlanceView>),
    ) -> Button {
        let (glance, path) = (self.glance.clone(), self.path.clone());
        icon_button(words, icon, Room::Row)
            .accessibility_label(words)
            .tooltip(words)
            .on_click(move |_, _, cx| {
                let _ = glance.update(cx, |glance, cx| does(glance, path.clone(), cx));
            })
    }

    pub(super) fn find_row(&self, find: &Find, cx: &Context<Self>) -> Div {
        let words = find.words(cx);
        let has_hits = find.has_hits();
        let input = Input::new(&find.input)
            .small()
            .aria_label("Find in the table");
        row(cx)
            .border_b_1()
            .child(div().flex_1().min_w_0().max_w(px(320.0)).child(input))
            .child(
                div()
                    .id("found")
                    .role(Role::Status)
                    .aria_label(words.clone())
                    .test_support()
                    .flex_none()
                    .min_w(px(56.0))
                    .child(words),
            )
            .child(
                self.button(IconName::ChevronUp, "Previous place", &FindPrevious, cx)
                    .available(has_hits),
            )
            .child(
                self.button(IconName::ChevronDown, "Next place", &FindNext, cx)
                    .available(has_hits),
            )
            .child(
                icon_button("Close", IconName::X, Room::Row)
                    .accessibility_label("Close")
                    .tooltip_with_action("Close", &CloseField, Some(TYPING_IN_TABLE))
                    .on_click(cx.listener(|view, _, window, cx| view.close_find(window, cx))),
            )
    }

    /// All of the chosen cell, which has often no room in its column.
    pub(super) fn value(&self, cx: &Context<Self>) -> Option<Div> {
        let (cell, value) = self.chosen(cx)?;
        let palette = cx.strata().palette();
        let address = address(cell);
        // Each line by itself, as an empty one would have no height.
        let lines = value.lines().map(|line| {
            let line = if line.is_empty() { " " } else { line };
            div().child(line.to_owned())
        });
        let is_empty = value.is_empty();
        let copy = self
            .button(IconName::Copy, "Copy the value", &CopyChosen, cx)
            .available(!is_empty);
        Some(
            div()
                .flex_none()
                .px(space::SMALL)
                .py(space::TIGHT)
                .flex()
                .items_start()
                .gap(space::SMALL)
                .border_t_1()
                .border_color(palette.hairline.hsla())
                .text_size(text::SMALL)
                .child(
                    div()
                        .flex_none()
                        .min_w(px(36.0))
                        .py(px(3.0))
                        .text_color(palette.muted.hsla())
                        .child(address.clone()),
                )
                .child(
                    div()
                        // Another cell begins at its top again.
                        .id(gpui_kit::SharedString::from(address))
                        .role(Role::Status)
                        .aria_label(value.clone())
                        .test_support()
                        .flex_1()
                        .min_w_0()
                        .py(px(3.0))
                        .max_h(VALUE)
                        .overflow_y_scroll()
                        .children(lines),
                )
                .child(copy),
        )
    }

    /// The names of the sheets, if there is more than one.
    pub(super) fn sheets(&self, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let names = self.table.sheets().enumerate().map(|(at, sheet)| {
            word_button(("sheet", at), sheet.name().to_owned(), Room::Row)
                .ghost()
                .flex_none()
                .selected(at == self.sheet)
                .on_click(cx.listener(move |view, _, window, cx| view.show_sheet(at, window, cx)))
        });
        let names: Vec<_> = names.collect();
        (names.len() > 1).then(|| {
            row(cx)
                .id("sheets")
                .role(Role::Toolbar)
                .aria_label("Sheets")
                .border_t_1()
                .overflow_x_scroll()
                .children(names)
        })
    }

    /// Sends a command to this table, which may not have the keys.
    fn button(
        &self,
        icon: IconName,
        words: &'static str,
        command: &(impl Action + Clone),
        cx: &App,
    ) -> Button {
        let sent = command.clone();
        let table = self.focus_handle(cx);
        icon_button(words, icon, Room::Row)
            .accessibility_label(words)
            .tooltip_with_action(words, command, Some(TABLE))
            .on_click(move |_, window, cx| table.dispatch_action(&sent, window, cx))
    }
}

fn row(cx: &Context<TableView>) -> Div {
    let palette = cx.strata().palette();
    div()
        .flex_none()
        .h(bar::HEADER)
        .px(space::SMALL)
        .flex()
        .items_center()
        .gap(space::TIGHT)
        .border_color(palette.hairline.hsla())
        .text_size(text::SMALL)
        .text_color(palette.muted.hsla())
}

/// As in `12,345 rows`.
fn counted(count: usize, what: &str) -> String {
    let digits = count.to_string();
    let mut written = String::new();
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(3) {
            written.push(',');
        }
        written.push(digit);
    }
    let end = if count == 1 { "" } else { "s" };
    format!("{written} {what}{end}")
}

#[cfg(test)]
mod tests {
    use super::counted;

    #[test]
    fn large_counts_can_be_read() {
        assert_eq!(counted(1, "row"), "1 row");
        assert_eq!(counted(999, "row"), "999 rows");
        assert_eq!(counted(1_048_576, "row"), "1,048,576 rows");
    }
}
