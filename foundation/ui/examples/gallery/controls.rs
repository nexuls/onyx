//! What can be pressed and set: buttons, bars and the lines of the settings.

use gpui_kit::assets::IconName;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{Axis, KeyBinding, NoAction, SharedString, div, px};
use onyx_core::{ByteSize, Capacity};
use onyx_ui::ToHsla as _;
use onyx_ui::components::{
    Available as _, CapacityBar, FittedRow, KeyCaps, Loader, ResizeHandle, Room, Segments,
    SettingsGroup, SettingsRow, Stepper, icon_button, question, word_button,
};
use onyx_ui::tokens::{Density, Palette, RowSizes as _, Vein, radius, space};

use crate::page::{section, sheet};

pub(crate) fn controls(palette: &Palette) -> impl IntoElement {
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
                // Fades in, so a saved picture may only have its place.
                div()
                    .h(px(56.0))
                    .child(Loader::new("loader").words("Opening the folder…")),
            )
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

/// The card over the dimmed window, which the app gives its background.
pub(crate) fn question(palette: &Palette) -> impl IntoElement {
    let answer = |id, words| word_button(id, words, Room::Open);
    let card = question::card("question", "A question?".into())
        .child("What the answers mean, in a sentence or two.")
        .child(
            question::answers()
                .child(answer("question-no", "Cancel"))
                .child(answer("question-yes", "Go on").primary()),
        );
    sheet(palette).p_0().w(px(420.0)).child(card)
}

pub(crate) fn settings(palette: &Palette) -> impl IntoElement {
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
                SettingsRow::new("Font size")
                    .about("One of many options that have an order.")
                    .child(Stepper::new("Font size", "20 px").less(|_, _| {})),
            )
            .child(
                SettingsRow::new("New tab")
                    .child(key("ctrl-shift-t"))
                    .child(key("f5"))
                    .child(key("up")),
            ),
    )
}
