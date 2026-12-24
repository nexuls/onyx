//! One file or folder as a row: icon, name, size and date.
//!
//! The row only draws. The list that owns it decides what is selected and what
//! a click means, and supplies text that is ready to show.

use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, FontFeatures, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use onyx_core::Category;

use super::FileIcon;
use crate::tokens::{radius, space};
use crate::{ActiveStrata as _, ToHsla as _};

const SIZE_WIDTH: Pixels = px(88.0);
const DATE_WIDTH: Pixels = px(128.0);

/// A row in the list view.
#[derive(IntoElement)]
pub struct EntryRow {
    id: ElementId,
    category: Category,
    name: SharedString,
    size: SharedString,
    modified: SharedString,
    selected: bool,
}

impl EntryRow {
    /// A row for an entry. The id must follow the entry, not its position, so
    /// that the row keeps its state when the list is sorted again.
    pub fn new(
        id: impl Into<ElementId>,
        category: Category,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            category,
            name: name.into(),
            size: SharedString::default(),
            modified: SharedString::default(),
            selected: false,
        }
    }

    /// The text of the size column. Leave it out for folders.
    #[must_use]
    pub fn size(mut self, size: impl Into<SharedString>) -> Self {
        self.size = size.into();
        self
    }

    /// The text of the date column.
    #[must_use]
    pub fn modified(mut self, modified: impl Into<SharedString>) -> Self {
        self.modified = modified.into();
        self
    }

    /// Marks the row as part of the selection.
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

impl RenderOnce for EntryRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let strata = cx.strata();
        let palette = strata.palette();
        // Figures of equal width keep the columns straight.
        let muted = palette.muted.hsla();
        let figures = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
        let column = move |width, text| {
            div()
                .w(width)
                .flex_none()
                .text_right()
                .text_color(muted)
                .font_features(figures.clone())
                .child(text)
        };

        div()
            .id(self.id)
            .role(Role::Row)
            .aria_label(self.name.clone())
            .aria_selected(self.selected)
            .h(strata.density.row_height())
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .rounded(radius::CONTROL)
            .text_sm()
            .text_color(palette.text.hsla())
            .map(|row| {
                if self.selected {
                    row.bg(palette.selection.hsla())
                } else {
                    row.hover(|row| row.bg(palette.hover.hsla()))
                }
            })
            .child(FileIcon::new(self.category))
            // Shorten the middle, because the end of a name holds the extension.
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_ellipsis_middle()
                    .child(self.name),
            )
            .child(column(SIZE_WIDTH, self.size))
            .child(column(DATE_WIDTH, self.modified))
    }
}
