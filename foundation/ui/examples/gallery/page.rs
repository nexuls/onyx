//! The gallery page itself: layers, veins, categories and components.

use gpui_kit::assets::IconName;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, Axis, Context, KeyBinding, NoAction, SharedString, Window, div, px};
use onyx_core::{ByteSize, Capacity, Category, Mark};
use onyx_ui::components::{
    Available as _, CapacityBar, EntryRow, FileIcon, FittedRow, KeyCaps, PageTab, PageTabs,
    ResizeHandle, Room, Segments, SettingsGroup, SettingsRow, VeinBand, icon_button, word_button,
};
use onyx_ui::tokens::{Color, Density, Palette, RowSizes as _, Vein, radius, space};
use onyx_ui::{ActiveStrata as _, Logo, ToHsla as _, logo, wordmark};

/// The view that shows everything.
pub(crate) struct Gallery;

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        div()
            .id("gallery")
            .size_full()
            .overflow_y_scroll()
            .p(space::LARGE)
            .flex()
            .flex_col()
            .gap(space::LARGE)
            .bg(palette.base.hsla())
            .text_color(palette.text.hsla())
            .child(layers(&palette))
            .child(
                columns()
                    .child(logos(&palette, cx))
                    .child(veins(&palette))
                    .child(categories(&palette)),
            )
            .child(columns().child(rows(&palette)).child(controls(&palette)))
            .child(section("Tabs", &palette).flex_none().child(tabs(&palette)))
            .child(
                section("Settings", &palette)
                    .flex_none()
                    .child(settings(&palette)),
            )
    }
}

fn columns() -> gpui_kit::Div {
    div().flex().gap(space::LARGE)
}

/// A titled part of the page.
fn section(title: &'static str, palette: &Palette) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(space::SMALL)
        .child(
            div()
                .text_sm()
                .text_color(palette.muted.hsla())
                .child(title),
        )
}

/// A surface like the one files are shown on.
fn sheet(palette: &Palette) -> gpui_kit::Div {
    div()
        .p(space::MEDIUM)
        .rounded(radius::PANEL)
        .bg(palette.sheet.hsla())
        .border_1()
        .border_color(palette.hairline.hsla())
}

fn layers(palette: &Palette) -> impl IntoElement {
    let swatch = |name: &'static str, color: Color| {
        sheet(palette)
            .flex_1()
            .h(px(72.0))
            .bg(color.hsla())
            .child(name)
            .child(
                div()
                    .text_xs()
                    .text_color(palette.muted.hsla())
                    .child("Secondary text"),
            )
    };
    section("Layers", palette).flex_none().child(
        div()
            .flex()
            .gap(space::MEDIUM)
            .child(swatch("Base", palette.base))
            .child(swatch("Sheet", palette.sheet))
            .child(swatch("Raised", palette.raised))
            .child(swatch("Float", palette.float)),
    )
}

fn logos(palette: &Palette, cx: &App) -> impl IntoElement {
    let both = [Logo::Onyx, Logo::Geode];
    let sizes = [px(18.0), px(24.0), px(48.0)];
    let marks = both.map(|mark| {
        let row = div().flex().items_center().gap(space::SMALL);
        row.children(sizes.map(|size| logo(mark, size, cx)))
            .child(wordmark(mark, px(10.0), cx))
    });
    section("Logos", palette)
        .flex_none()
        .child(sheet(palette).flex().gap(space::LARGE).children(marks))
}

fn veins(palette: &Palette) -> impl IntoElement {
    section("Veins", palette).child(sheet(palette).flex().justify_between().children(
        Vein::ALL.map(|vein| {
            div()
                .flex()
                .items_center()
                .h(px(24.0))
                .gap(space::SMALL)
                .text_sm()
                .child(VeinBand::new(vein))
                .child(SharedString::from(format!("{vein:?}")))
        }),
    ))
}

fn categories(palette: &Palette) -> impl IntoElement {
    section("Categories", palette).child(sheet(palette).flex().justify_between().children(
        Category::ALL.map(|category| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(space::TIGHT)
                .text_xs()
                .child(FileIcon::new(category).size(px(24.0)))
                .child(SharedString::from(format!("{category:?}")))
        }),
    ))
}

fn rows(palette: &Palette) -> impl IntoElement {
    let entries = [
        (Category::Folder, "Projects", "", "Today, 09:41"),
        (
            Category::Image,
            "harbour-at-dawn.jpg",
            "4.2 MB",
            "Yesterday",
        ),
        (Category::Code, "main.rs", "1.1 KB", "12 Dec 2026"),
        (
            Category::Archive,
            "backup-2026-11-30-complete-home-folder.tar.zst",
            "18.4 GB",
            "30 Nov 2026",
        ),
        (Category::Audio, "日本の歌.flac", "31.7 MB", "3 Mar 2024"),
        (Category::Document, "notes.md", "2.0 KB", "3 Mar 2024"),
    ];
    section("Rows", palette).child(sheet(palette).p(space::SMALL).children(
        entries.into_iter().zip(Mark::ALL).enumerate().map(
            |(index, ((category, name, size, modified), mark))| {
                EntryRow::new(name, category, name)
                    .size(px(88.0), size)
                    .modified(px(136.0), modified)
                    .selected(index == 1)
                    .mark(Some(mark))
            },
        ),
    ))
}

fn controls(palette: &Palette) -> impl IntoElement {
    let volume = |name: &'static str, total, free, vein| {
        let capacity = Capacity::parse(ByteSize::new(total), ByteSize::new(free));
        let capacity = capacity.expect("the sample numbers are consistent");
        div()
            .flex()
            .flex_col()
            .gap(space::TIGHT)
            .text_sm()
            .child(name)
            .child(CapacityBar::new(name, capacity, vein))
            .child(div().text_xs().child(format!("{} free", capacity.free())))
    };
    section("Volumes, buttons and density", palette).child(
        sheet(palette)
            .flex()
            .flex_col()
            .gap(space::MEDIUM)
            .child(volume(
                "System",
                512_000_000_000,
                210_000_000_000,
                Vein::Azure,
            ))
            .child(volume(
                "USB drive",
                64_000_000_000,
                2_100_000_000,
                Vein::Amber,
            ))
            .children([Room::Row, Room::Bar, Room::Open].map(buttons))
            .children([px(420.0), px(180.0)].map(|width| {
                // Leaves out what matters least.
                let row = FittedRow::default()
                    .left(1, "main")
                    .left(2, "4 changed")
                    .right(0, "Ln 1, Col 1")
                    .right(3, "UTF-8");
                div().h(px(24.0)).w(width).text_xs().child(row)
            }))
            .child(
                // Shows its line only under the pointer.
                ResizeHandle::new("handle", "Resize", Axis::Vertical)
                    .w_full()
                    .h(space::GAP),
            )
            .child(
                div()
                    .flex()
                    .gap(space::MEDIUM)
                    .text_xs()
                    .children(Density::ALL.map(|density| {
                        div()
                            .h(density.row_height())
                            .px(space::SMALL)
                            .flex()
                            .items_center()
                            .rounded(radius::CONTROL)
                            .bg(palette.selection.hsla())
                            .child(SharedString::from(format!("{density:?}")))
                    })),
            ),
    )
}

/// The same buttons with the room they have in one kind of place.
fn buttons(room: Room) -> impl IntoElement {
    let icon = |id: &'static str, icon| icon_button(id, icon, room).tooltip(id);
    div()
        .id(SharedString::from(format!("{room:?}")))
        .flex()
        .items_center()
        .gap(space::SMALL)
        .child(icon("Hidden files", IconName::Eye).selected(true))
        .child(icon("Up", IconName::ArrowUp))
        .child(icon("Forward", IconName::ArrowRight).available(false))
        .child(word_button("open", "Open", room).primary())
        .child(word_button("rename", "Rename", room))
        .child(word_button("trash", "Delete", room).danger())
        .child(word_button("restore", "Put back", room).available(false))
}

fn tabs(palette: &Palette) -> impl IntoElement {
    let tab = |page, title, icon| PageTab { page, title, icon };
    let tabs = vec![
        tab(0, "General", IconName::Info),
        tab(1, "Permissions", IconName::KeyRound),
    ];
    let strip = |id: &'static str| PageTabs::new(id, 0, tabs.clone(), |_, _, _| {});
    sheet(palette)
        .child(strip("with words"))
        .child(strip("only icons").only_icons())
}

fn settings(palette: &Palette) -> impl IntoElement {
    let sizes = Density::ALL.map(|density| (density, density.title()));
    let key = |keys: &'static str| KeyCaps::of(&KeyBinding::new(keys, NoAction, None));
    sheet(palette).child(
        SettingsGroup::new("A group")
            .about("What its settings have in common.")
            .child(
                SettingsRow::new("Height of rows")
                    .about("One of a few options.")
                    .child(Segments::new(
                        "Height of rows",
                        Density::Regular,
                        sizes,
                        |_, _, _| {},
                    )),
            )
            .child(
                SettingsRow::new("New tab")
                    .child(key("ctrl-shift-t"))
                    .child(key("f5"))
                    .child(key("up")),
            ),
    )
}
