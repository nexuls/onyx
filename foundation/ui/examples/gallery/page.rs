//! The gallery page itself: layers, veins, categories and components.

use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, SharedString, Window, div, px};
use onyx_core::{Category, Mark};
use onyx_ui::components::{EntryRow, FileIcon, PageTab, PageTabs, VeinBand};
use onyx_ui::tokens::{Color, Palette, Vein, radius, space};
use onyx_ui::{ActiveStrata as _, Logo, ToHsla as _, logo};

use crate::controls::{controls, question, settings};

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
                section("Questions", &palette)
                    .flex_none()
                    .child(question(&palette)),
            )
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
pub(crate) fn section(title: &'static str, palette: &Palette) -> gpui_kit::Div {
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
pub(crate) fn sheet(palette: &Palette) -> gpui_kit::Div {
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
