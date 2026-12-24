//! One file or folder as a row: icon, name, size and date.
//!
//! The row only draws. The list that owns it decides what is selected and what
//! a click means, and supplies text that is ready to show. Handlers can be added
//! as on any other element.

use std::sync::Arc;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, ElementId, FontFeatures, InteractiveElement, Interactivity, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled as _, Window, div, px, transparent_black,
};
use onyx_core::Category;

use super::FileIcon;
use crate::tokens::{radius, space};
use crate::{ActiveStrata as _, ToHsla as _};

/// Hidden entries stay readable, but step back.
const FAINT: f32 = 0.6;

/// A row in the list view.
#[derive(IntoElement)]
pub struct EntryRow {
    base: Stateful<Div>,
    category: Category,
    name: SharedString,
    size: Option<SharedString>,
    modified: Option<SharedString>,
    selected: bool,
    cursor: bool,
    faint: bool,
}

impl EntryRow {
    /// The width of the size column, for headers above it.
    pub const SIZE_WIDTH: Pixels = px(88.0);
    /// The width of the date column.
    pub const DATE_WIDTH: Pixels = px(136.0);

    /// A row for an entry. The id must follow the entry, not its position, so
    /// that the row keeps its state when the list is sorted again.
    pub fn new(
        id: impl Into<ElementId>,
        category: Category,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            base: div().id(id),
            category,
            name: name.into(),
            size: None,
            modified: None,
            selected: false,
            cursor: false,
            faint: false,
        }
    }

    /// The text of the size column. Leave it out where there is no such column.
    #[must_use]
    pub fn size(mut self, size: impl Into<SharedString>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// The text of the date column. Leave it out where there is no such column.
    #[must_use]
    pub fn modified(mut self, modified: impl Into<SharedString>) -> Self {
        self.modified = Some(modified.into());
        self
    }

    /// Marks the row as part of the selection.
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Outlines the row that keys act on.
    #[must_use]
    pub fn cursor(mut self, cursor: bool) -> Self {
        self.cursor = cursor;
        self
    }

    /// Draws the row with less weight, for hidden entries.
    #[must_use]
    pub fn faint(mut self, faint: bool) -> Self {
        self.faint = faint;
        self
    }
}

impl InteractiveElement for EntryRow {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for EntryRow {}

impl RenderOnce for EntryRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let strata = cx.strata();
        let palette = strata.palette();
        // Figures of equal width keep the columns straight.
        let muted = palette.muted.hsla();
        let figures = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
        let column = |width, text| {
            div()
                .w(width)
                .flex_none()
                .text_right()
                .text_color(muted)
                .font_features(figures.clone())
                .child(text)
        };
        let outline = if self.cursor {
            palette.accent.hsla()
        } else {
            // Always there, so that rows do not jump when the cursor moves.
            transparent_black()
        };

        self.base
            .role(Role::Row)
            .aria_label(self.name.clone())
            .aria_selected(self.selected)
            .h(strata.density.row_height())
            .w_full()
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(outline)
            .text_sm()
            .text_color(palette.text.hsla())
            .when(self.faint, |row| row.opacity(FAINT))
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
            .children(self.size.map(|size| column(Self::SIZE_WIDTH, size)))
            .children(self.modified.map(|date| column(Self::DATE_WIDTH, date)))
            .test_support()
    }
}
