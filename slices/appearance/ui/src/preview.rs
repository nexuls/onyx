//! What a card shows: a small Onyx in the colours of a theme, or a few icons.

use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{Div, Pixels, div, px, relative};
use onyx_core::Category;
use onyx_theme::{CategoryIcons, Color, Palette, Vein};
use onyx_ui::ToHsla as _;
use onyx_ui::components::FileIcon;
use onyx_ui::tokens::space;

pub(crate) const HEIGHT: Pixels = px(88.0);

/// The categories people look at most, and which differ most between packs.
const SAMPLE: [Category; 4] = [
    Category::Folder,
    Category::Image,
    Category::Audio,
    Category::Code,
];

/// A sidebar and a list with one selected row, drawn with plain bars.
pub(crate) fn theme(palette: &Palette) -> Div {
    let place = |vein| bar(palette.vein(vein), 0.7);
    let row = |color, width| div().px(px(6.0)).py(px(5.0)).child(bar(color, width));
    div()
        .h(HEIGHT)
        .flex()
        .bg(palette.base.hsla())
        .child(
            div()
                .w(relative(0.3))
                .p(space::SMALL)
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(place(Vein::Jade))
                .child(place(Vein::Azure))
                .child(place(Vein::Coral)),
        )
        .child(
            div()
                .flex_1()
                .mt(space::SMALL)
                .p(px(6.0))
                .bg(palette.sheet.hsla())
                .border_t_1()
                .border_l_1()
                .border_color(palette.hairline.hsla())
                .rounded_tl(px(6.0))
                .child(row(palette.text, 0.6))
                .child(
                    row(palette.text, 0.8)
                        .rounded(px(3.0))
                        .bg(palette.selection.hsla()),
                )
                .child(row(palette.muted, 0.5))
                .child(row(palette.accent, 0.35)),
        )
}

/// A few icons of a pack on the current background.
pub(crate) fn icons(pack: &Arc<CategoryIcons>, palette: &Palette) -> Div {
    div()
        .h(HEIGHT)
        .px(space::MEDIUM)
        .flex()
        .items_center()
        .justify_between()
        .bg(palette.sheet.hsla())
        .children(SAMPLE.map(|category| {
            let icon = FileIcon::new(category).size(px(24.0));
            icon.from_pack(Arc::clone(pack))
        }))
}

fn bar(color: Color, width: f32) -> Div {
    div()
        .h(px(4.0))
        .w(relative(width))
        .rounded_full()
        .bg(color.hsla())
}
