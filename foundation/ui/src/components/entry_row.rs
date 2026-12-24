//! One file or folder as a row: icon, name, size and date.
//!
//! The row only draws. The list that owns it decides what is selected and what
//! a click means, and supplies text that is ready to show. Handlers can be added
//! as on any other element.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, InteractiveElement, Interactivity, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled as _, Window, div, px, transparent_black,
};
use onyx_core::Category;

use self::cells::Cells;
use crate::tokens::{RowSizes as _, radius, space};
use crate::{ActiveStrata as _, ToHsla as _};

mod cells;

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
    editor: Option<AnyElement>,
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
            editor: None,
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

    /// Puts something in the place of the name, such as a field to change it.
    #[must_use]
    pub fn editor(mut self, editor: impl IntoElement) -> Self {
        self.editor = Some(editor.into_any_element());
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
        let outline = if self.cursor {
            palette.accent.hsla()
        } else {
            // Always there, so that rows do not jump when the cursor moves.
            transparent_black()
        };

        // The place of the name, a little wider for the frame of a field.
        let start = space::SMALL * 2.0 + strata.density.icon_size() - space::TIGHT;
        let columns = [
            self.size.as_ref().map(|_| Self::SIZE_WIDTH),
            self.modified.as_ref().map(|_| Self::DATE_WIDTH),
        ];
        let taken = columns.into_iter().flatten();
        let end = taken.fold(space::SMALL, |end, width| end + width + space::SMALL);
        let editor = self.editor.map(|editor| {
            let place = div().absolute().top_0().bottom_0().left(start).right(end);
            place.flex().items_center().child(editor)
        });
        let name = match &editor {
            Some(_) => SharedString::default(),
            None => self.name.clone(),
        };
        let cells = Cells {
            category: self.category,
            name,
            size: self.size,
            modified: self.modified,
        };

        self.base
            .role(Role::Row)
            .aria_label(self.name)
            .aria_selected(self.selected)
            .relative()
            .h(strata.density.row_height())
            .w_full()
            .px(space::SMALL)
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
            .child(cells.draw())
            .children(editor)
            .test_support()
    }
}
