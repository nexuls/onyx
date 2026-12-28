//! One file or folder as a row: icon, name, size and date.
//!
//! The row only draws. The list that owns it decides what is selected and what
//! a click means, and supplies text that is ready to show. Handlers can be added
//! as on any other element.

use std::sync::Arc;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, InteractiveElement, Interactivity, IntoElement,
    ParentElement as _, Pixels, RenderImage, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled as _, Window, div, transparent_black,
};
use onyx_core::{Category, Mark, SeenPart};

use self::cells::Cells;
use super::{FileIcon, MarkLetter, seen_bar};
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
    /// What is drawn in place of the name.
    short: Option<SharedString>,
    kind: Option<(Pixels, SharedString)>,
    size: Option<(Pixels, SharedString)>,
    modified: Option<(Pixels, SharedString)>,
    selected: bool,
    cursor: bool,
    faint: bool,
    mark: Option<Mark>,
    seen: Option<SeenPart>,
    editor: Option<AnyElement>,
    picture: Option<Arc<RenderImage>>,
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
            base: div().id(id),
            category,
            name: name.into(),
            short: None,
            kind: None,
            size: None,
            modified: None,
            selected: false,
            cursor: false,
            faint: false,
            mark: None,
            seen: None,
            editor: None,
            picture: None,
        }
    }

    /// The square for a picture of the file, which takes some of the gap around an icon.
    #[must_use]
    pub fn picture_side(cx: &App) -> Pixels {
        cx.strata().density.icon_size() * 1.4
    }

    /// Draws a shorter name. Icons and screen readers still get the whole one.
    #[must_use]
    pub fn shown_as(mut self, short: impl Into<SharedString>) -> Self {
        self.short = Some(short.into());
        self
    }

    /// The width and text of the column with the kind of file. Leave it out where there is
    /// none.
    #[must_use]
    pub fn kind(mut self, width: Pixels, text: impl Into<SharedString>) -> Self {
        self.kind = Some((width, text.into()));
        self
    }

    /// The width and text of the size column. Leave it out where there is none.
    #[must_use]
    pub fn size(mut self, width: Pixels, text: impl Into<SharedString>) -> Self {
        self.size = Some((width, text.into()));
        self
    }

    /// The width and text of the date column. Leave it out where there is none.
    #[must_use]
    pub fn modified(mut self, width: Pixels, text: impl Into<SharedString>) -> Self {
        self.modified = Some((width, text.into()));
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

    /// Shows what version control says about the entry.
    #[must_use]
    pub fn mark(mut self, mark: Option<Mark>) -> Self {
        self.mark = mark;
        self
    }

    /// Shows a picture of the file in place of its icon, if there is one.
    #[must_use]
    pub fn picture(mut self, picture: Option<Arc<RenderImage>>) -> Self {
        self.picture = picture;
        self
    }

    /// Shows how much of a film was seen, if it was begun.
    #[must_use]
    pub fn seen(mut self, seen: Option<SeenPart>) -> Self {
        self.seen = seen;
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
            self.kind.as_ref().map(|(width, _)| *width),
            self.size.as_ref().map(|(width, _)| *width),
            self.modified.as_ref().map(|(width, _)| *width),
        ];
        let taken = columns.into_iter().flatten();
        let marked = self.mark.map(|_| MarkLetter::WIDTH);
        let end = taken
            .chain(marked)
            .fold(space::SMALL, |end, width| end + width + space::SMALL);
        let editor = self.editor.map(|editor| {
            let place = div().absolute().top_0().bottom_0().left(start).right(end);
            place.flex().items_center().child(editor)
        });
        let name = match &editor {
            Some(_) => SharedString::default(),
            None => self.short.unwrap_or_else(|| self.name.clone()),
        };
        let cells = Cells {
            icon: FileIcon::new(self.category)
                .named(self.name.clone())
                .picture(self.picture),
            name,
            kind: self.kind,
            size: self.size,
            modified: self.modified,
            mark: self.mark,
            seen: self.seen,
        };

        self.base
            .role(Role::Row)
            .aria_label(self.name)
            .aria_selected(self.selected)
            .when_some(seen_bar::describe(self.mark, self.seen), |row, words| {
                row.aria_description(words)
            })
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
