//! The page about folders: how they are shown, and what is around them.
//!
//! It shows what the folder in front does. A change acts on every open folder,
//! while the same command in a folder acts on that one only.

use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Window, div};
use onyx_browse::{Direction, Layout, SortBy, TileSize, ViewSettings};
use onyx_preview::Reach;
use onyx_ui::components::{Segments, SettingsGroup, SettingsRow};
use onyx_ui::tokens::{Density, space};

use crate::thumbnails;

use super::{SettingsEvent, SettingsView};

const LAYOUTS: [(Layout, &str); 2] = [(Layout::List, "List"), (Layout::Grid, "Grid")];
const SIZES: [(TileSize, &str); 4] = [
    (TileSize::Small, "Small"),
    (TileSize::Medium, "Medium"),
    (TileSize::Large, "Large"),
    (TileSize::Huge, "Huge"),
];
const COLUMNS: [(SortBy, &str); 3] = [
    (SortBy::Name, "Name"),
    (SortBy::Size, "Size"),
    (SortBy::Modified, "Modified"),
];
const DIRECTIONS: [(Direction, &str); 2] = [
    (Direction::Ascending, "Ascending"),
    (Direction::Descending, "Descending"),
];
const THUMBNAILS: [(Option<Reach>, &str); 3] = [
    (Some(Reach::LocalDrives), "On this computer"),
    (Some(Reach::Everywhere), "Everywhere"),
    (None, "Never"),
];

impl SettingsView {
    pub(super) fn files_page(&self, cx: &mut Context<Self>) -> Div {
        let now = self.files.read(cx).settings(cx);
        let hidden = switch("Show hidden files", now.show_hidden, {
            self.changes(|settings, shown| settings.show_hidden = shown)
        });
        let folders = SettingsGroup::new("Folders")
            .about("For every open folder, and for those opened later.")
            .child(
                self.choice("Layout", now.layout, LAYOUTS, |settings, layout| {
                    settings.layout = layout;
                }),
            )
            .child(self.row_height(cx))
            .child(
                self.choice("Size of tiles", now.tile_size, SIZES, |settings, size| {
                    settings.tile_size = size;
                }),
            )
            .child(
                self.choice("Sort by", now.order.by, COLUMNS, |settings, by| {
                    settings.order.by = by;
                }),
            )
            .child(
                self.choice("Order", now.order.direction, DIRECTIONS, |settings, way| {
                    settings.order.direction = way;
                }),
            )
            .child(hidden)
            .child(self.thumbnails(cx));
        let open = self.memory.read(cx).sidebar().is_open();
        let toggle = cx.listener(|_, _: &bool, _, cx| cx.emit(SettingsEvent::SidebarToggled));
        let sidebar = switch("Show the sidebar", open, move |shown, window, cx| {
            toggle(&shown, window, cx);
        });
        div()
            .flex()
            .flex_col()
            .gap(space::LARGE)
            .child(folders)
            .child(
                SettingsGroup::new("Window")
                    .child(sidebar)
                    .child(self.preview(cx)),
            )
    }

    /// Belongs to the look of Onyx, but people look for it here.
    fn row_height(&self, cx: &Context<Self>) -> SettingsRow {
        let title = "Height of rows";
        let now = self.appearance.read(cx).settings().density;
        let options = Density::ALL.map(|density| (density, density.title()));
        let appearance = self.appearance.clone();
        SettingsRow::new(title).child(Segments::new(title, now, options, move |density, _, cx| {
            appearance.update(cx, |model, cx| {
                model.change(cx, |looks| looks.density = density)
            });
        }))
    }

    fn thumbnails(&self, cx: &Context<Self>) -> SettingsRow {
        let title = "Pictures instead of icons";
        let now = self.memory.read(cx).preview().thumbnails;
        let memory = self.memory.clone();
        let choose = move |thumbnails, _: &mut Window, cx: &mut App| {
            thumbnails::choose(thumbnails, &memory, cx);
        };
        SettingsRow::new(title).child(Segments::new(title, now, THUMBNAILS, choose))
    }

    fn preview(&self, cx: &Context<Self>) -> SettingsRow {
        let memory = self.memory.clone();
        let open = memory.read(cx).preview().panel.is_open();
        switch(
            "Show a preview beside the files",
            open,
            move |shown, _, cx| {
                memory.update(cx, |memory, cx| {
                    let mut settings = memory.preview();
                    if shown {
                        settings.panel.open();
                    } else {
                        settings.panel.close();
                    }
                    memory.remember_preview(settings, cx);
                });
            },
        )
    }

    fn choice<T: Copy + PartialEq + 'static, const N: usize>(
        &self,
        title: &'static str,
        now: T,
        options: [(T, &'static str); N],
        change: fn(&mut ViewSettings, T),
    ) -> SettingsRow {
        let segments = Segments::new(title, now, options, self.changes(change));
        SettingsRow::new(title).child(segments)
    }

    /// Hands a new value to every open folder.
    fn changes<T: Copy + 'static>(
        &self,
        change: fn(&mut ViewSettings, T),
    ) -> impl Fn(T, &mut Window, &mut App) + 'static + use<T> {
        let files = self.files.clone();
        move |value, _, cx| {
            files.update(cx, |files, cx| {
                files.change_settings(cx, |settings| change(settings, value));
            });
        }
    }
}

fn switch(
    title: &'static str,
    on: bool,
    change: impl Fn(bool, &mut Window, &mut App) + 'static,
) -> SettingsRow {
    let switch = Switch::new(title).checked(on).accessibility_label(title);
    let switch = switch.cursor_pointer();
    SettingsRow::new(title).child(switch.on_change(move |on, window, cx| change(*on, window, cx)))
}
