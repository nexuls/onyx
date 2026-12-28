//! One file or folder as a tile: a large icon with its name below.
//!
//! The counterpart of [`EntryRow`](super::EntryRow) for grids. It takes the same
//! handlers and shows the same states.

use std::sync::Arc;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, InteractiveElement, Interactivity, IntoElement,
    ParentElement as _, Pixels, RenderImage, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled as _, Window, div, px, transparent_black,
};
use onyx_core::{Category, Mark, SeenPart};

use super::{FileIcon, MarkLetter, seen_bar};
use crate::tokens::{radius, space, text};
use crate::{ActiveStrata as _, ToHsla as _};

/// Two lines of small text.
const NAME_HEIGHT: Pixels = px(34.0);
/// Hidden entries stay readable, but step back.
const FAINT: f32 = 0.6;

/// A tile in the grid view.
#[derive(IntoElement)]
pub struct EntryTile {
    base: Stateful<Div>,
    category: Category,
    name: SharedString,
    /// What is drawn in place of the name.
    short: Option<SharedString>,
    icon: Pixels,
    selected: bool,
    cursor: bool,
    faint: bool,
    mark: Option<Mark>,
    seen: Option<SeenPart>,
    editor: Option<AnyElement>,
    picture: Option<Arc<RenderImage>>,
}

impl EntryTile {
    /// A tile for an entry with an icon of the given size. The id must follow
    /// the entry, not its position.
    pub fn new(
        id: impl Into<ElementId>,
        category: Category,
        name: impl Into<SharedString>,
        icon: Pixels,
    ) -> Self {
        Self {
            base: div().id(id),
            category,
            name: name.into(),
            short: None,
            icon,
            selected: false,
            cursor: false,
            faint: false,
            mark: None,
            seen: None,
            editor: None,
            picture: None,
        }
    }

    /// Draws a shorter name. Icons and screen readers still get the whole one.
    #[must_use]
    pub fn shown_as(mut self, short: impl Into<SharedString>) -> Self {
        self.short = Some(short.into());
        self
    }

    /// The height of a tile, which a grid needs before drawing any.
    #[must_use]
    pub fn height(icon: Pixels) -> Pixels {
        // The padding above and below, and the border.
        icon + space::TIGHT + NAME_HEIGHT + space::SMALL * 2.0 + px(2.0)
    }

    /// The narrowest a tile looks good at.
    #[must_use]
    pub fn least_width(icon: Pixels) -> Pixels {
        icon + px(56.0)
    }

    /// An invisible tile, which keeps those of a short last line in their columns.
    #[must_use]
    pub fn filler() -> impl IntoElement {
        div().flex_1().min_w_0().p(space::SMALL).border_1()
    }

    /// Marks the tile as part of the selection.
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Outlines the tile that keys act on.
    #[must_use]
    pub fn cursor(mut self, cursor: bool) -> Self {
        self.cursor = cursor;
        self
    }

    /// Draws the tile with less weight, for hidden entries.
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

impl InteractiveElement for EntryTile {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for EntryTile {}

impl RenderOnce for EntryTile {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.strata().palette();
        let outline = if self.cursor {
            palette.accent.hsla()
        } else {
            transparent_black()
        };
        self.base
            .role(Role::GridCell)
            .aria_label(self.name.clone())
            .aria_selected(self.selected)
            .when_some(seen_bar::describe(self.mark, self.seen), |tile, words| {
                tile.aria_description(words)
            })
            .h(Self::height(self.icon))
            .flex_1()
            .min_w_0()
            .p(space::SMALL)
            .flex()
            .flex_col()
            .items_center()
            .gap(space::TIGHT)
            .rounded(radius::PANEL)
            .border_1()
            .border_color(outline)
            .text_color(palette.text.hsla())
            .when(self.faint, |tile| tile.opacity(FAINT))
            .map(|tile| {
                if self.selected {
                    tile.bg(palette.selection.hsla())
                } else {
                    tile.hover(|tile| tile.bg(palette.hover.hsla()))
                }
            })
            .child(
                div()
                    .relative()
                    .child(
                        FileIcon::new(self.category)
                            .named(self.name.clone())
                            .picture(self.picture)
                            .size(self.icon),
                    )
                    .children(self.seen.map(seen_bar::seen_bar))
                    // At the icon and not in the corner of the tile, which in a wide
                    // one is just as near to the next.
                    .children(self.mark.map(|mark| {
                        let place = div().absolute().top_0().left(self.icon + px(2.0));
                        place.child(MarkLetter::new(mark))
                    })),
            )
            .child(
                div()
                    .h(NAME_HEIGHT)
                    .w_full()
                    .text_size(text::SMALL)
                    .line_height(px(18.0))
                    .text_center()
                    .overflow_hidden()
                    .text_ellipsis()
                    .line_clamp(2)
                    .when_some(self.mark, |name, mark| {
                        name.text_color(MarkLetter::color(mark, cx))
                    })
                    .map(|name| match self.editor {
                        Some(editor) => name.child(editor),
                        None => name.child(self.short.unwrap_or(self.name)),
                    }),
            )
            .test_support()
    }
}
