//! How entries are laid out: one in each line, or a grid.
//!
//! Scrolling, paging and the arrow keys only need to know how many entries
//! share a line and how high a line is. A list is the case with one.

use gpui_kit::{App, Context, Pixels, px};
use onyx_browse::{Layout, TileSize, ViewSettings};
use onyx_ui::ActiveStrata as _;
use onyx_ui::components::EntryTile;
use onyx_ui::tokens::{RowSizes as _, space};

use super::BrowseView;
use crate::BrowseEvent;
use crate::list::Columns;

/// The layout the user chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arrangement {
    /// Rows with details.
    List,
    /// Tiles with large icons.
    Grid(TileSize),
}

/// The side of the icons in tiles of a size.
pub(crate) fn icon_side(size: TileSize) -> Pixels {
    px(match size {
        TileSize::Small => 32.0,
        TileSize::Medium => 48.0,
        TileSize::Large => 72.0,
        TileSize::Huge => 112.0,
    })
}

impl Arrangement {
    pub(super) fn new(settings: ViewSettings) -> Self {
        match settings.layout {
            Layout::List => Self::List,
            Layout::Grid => Self::Grid(settings.tile_size),
        }
    }

    pub(crate) fn line_height(self, cx: &App) -> Pixels {
        match self {
            Self::List => cx.strata().density.row_height(),
            Self::Grid(size) => EntryTile::height(icon_side(size)) + space::TIGHT,
        }
    }

    /// How many entries fit beside each other.
    fn columns(self, width: Pixels) -> usize {
        match self {
            Self::List => 1,
            Self::Grid(size) => {
                let tile = EntryTile::least_width(icon_side(size)) + space::TIGHT;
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
    /// How this view shows folders, to open another in the same way.
    #[must_use]
    pub fn settings(&self) -> ViewSettings {
        ViewSettings {
            layout: match self.arrangement {
                Arrangement::List => Layout::List,
                Arrangement::Grid(_) => Layout::Grid,
            },
            tile_size: self.tile_size,
            order: self.options.order,
            show_hidden: self.options.show_hidden,
        }
    }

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

    /// Shows the folder as `settings` say. Unlike the commands below this is not
    /// reported, since whoever calls it knows.
    pub fn show_as(&mut self, settings: ViewSettings, cx: &mut Context<Self>) {
        if self.settings() == settings {
            return;
        }
        self.options.order = settings.order;
        self.options.show_hidden = settings.show_hidden;
        self.feed.set_options(self.options.clone());
        self.arrange(cx, |view| {
            view.tile_size = settings.tile_size;
            view.arrangement = Arrangement::new(settings);
        });
    }

    /// Shows rows with details.
    pub fn show_list(&mut self, cx: &mut Context<Self>) {
        self.arrange(cx, |view| view.arrangement = Arrangement::List);
        cx.emit(BrowseEvent::SettingsChanged);
    }

    /// Shows tiles with large icons.
    pub fn show_grid(&mut self, cx: &mut Context<Self>) {
        self.arrange(cx, |view| {
            view.arrangement = Arrangement::Grid(view.tile_size);
        });
        cx.emit(BrowseEvent::SettingsChanged);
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
            cx.emit(BrowseEvent::SettingsChanged);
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
