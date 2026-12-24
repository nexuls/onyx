//! How entries are laid out: one in each line, or a grid.
//!
//! Scrolling, paging and the arrow keys only need to know how many entries
//! share a line and how high a line is. A list is the case with one.

use gpui_kit::{App, Context, Pixels, px};
use onyx_ui::ActiveStrata as _;
use onyx_ui::components::EntryTile;
use onyx_ui::tokens::space;

use super::BrowseView;
use crate::list::Columns;

/// The layout the user chose.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Arrangement {
    /// Rows with details.
    #[default]
    List,
    /// Tiles with large icons.
    Grid(TileSize),
}

/// How large the icons of a grid are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TileSize {
    Small,
    #[default]
    Medium,
    Large,
    Huge,
}

impl TileSize {
    pub(crate) fn icon(self) -> Pixels {
        px(match self {
            Self::Small => 32.0,
            Self::Medium => 48.0,
            Self::Large => 72.0,
            Self::Huge => 112.0,
        })
    }

    fn larger(self) -> Self {
        match self {
            Self::Small => Self::Medium,
            Self::Medium => Self::Large,
            Self::Large | Self::Huge => Self::Huge,
        }
    }

    fn smaller(self) -> Self {
        match self {
            Self::Small | Self::Medium => Self::Small,
            Self::Large => Self::Medium,
            Self::Huge => Self::Large,
        }
    }
}

impl Arrangement {
    pub(crate) fn line_height(self, cx: &App) -> Pixels {
        match self {
            Self::List => cx.strata().density.row_height(),
            Self::Grid(size) => EntryTile::height(size.icon()) + space::TIGHT,
        }
    }

    /// How many entries fit beside each other.
    fn columns(self, width: Pixels) -> usize {
        match self {
            Self::List => 1,
            Self::Grid(size) => {
                let tile = EntryTile::least_width(size.icon()) + space::TIGHT;
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a width is positive and small"
                )]
                let columns = ((width + space::TIGHT) / tile) as usize;
                columns.max(1)
            }
        }
    }
}

impl BrowseView {
    pub(crate) fn columns(&self) -> usize {
        self.arrangement.columns(self.width)
    }

    /// The width of the list at the last layout.
    pub(crate) const fn width(&self) -> Pixels {
        self.width
    }

    /// Takes the width of the list, which is known only after layout.
    pub(crate) fn set_width(&mut self, width: Pixels, cx: &mut Context<Self>) {
        let before = (self.columns(), Columns::for_width(self.width));
        let after = (self.arrangement.columns(width), Columns::for_width(width));
        // While a pane moves the width differs in every frame, but rarely
        // enough to show anything else.
        if before == after {
            self.width = width;
        } else {
            self.arrange(cx, |view| view.width = width);
        }
    }

    /// Shows rows with details.
    pub fn show_list(&mut self, cx: &mut Context<Self>) {
        self.arrange(cx, |view| view.arrangement = Arrangement::List);
    }

    /// Shows tiles with large icons.
    pub fn show_grid(&mut self, cx: &mut Context<Self>) {
        self.arrange(cx, |view| {
            view.arrangement = Arrangement::Grid(view.tile_size);
        });
    }

    pub(super) fn enlarge(&mut self, cx: &mut Context<Self>) {
        self.resize_tiles(cx, TileSize::larger);
    }

    pub(super) fn shrink(&mut self, cx: &mut Context<Self>) {
        self.resize_tiles(cx, TileSize::smaller);
    }

    fn resize_tiles(&mut self, cx: &mut Context<Self>, change: fn(TileSize) -> TileSize) {
        if let Arrangement::Grid(size) = self.arrangement {
            self.arrange(cx, |view| {
                view.tile_size = change(size);
                view.arrangement = Arrangement::Grid(view.tile_size);
            });
        }
    }

    /// Changes the layout and keeps the same entries in sight.
    fn arrange(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Self)) {
        let top = self.top_row(cx);
        change(self);
        if let Some((name, _)) = top
            && let Some(position) = self.rows().and_then(|rows| rows.position(&name))
        {
            self.scroll_to(position, px(0.0), cx);
        }
        cx.notify();
    }
}
