//! What a card shows: a small Onyx in the colours of a theme, or a few icons.

use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{Div, Pixels, div, px, relative};
use onyx_appearance::Sides;
use onyx_core::Category;
use onyx_theme::{Color, PackIcons, Palette, Vein};
use onyx_ui::ToHsla as _;
use onyx_ui::components::FileIcon;
use onyx_ui::tokens::{radius, space};

pub(crate) const HEIGHT: Pixels = px(88.0);

/// The categories people look at most, and which differ most between packs.
const SAMPLE: [Category; 4] = [
    Category::Folder,
    Category::Image,
    Category::Audio,
    Category::Code,
];

/// How a theme looks: light on the left and dark on the right, if it is both.
pub(crate) fn theme(sides: &Sides) -> Div {
    // Children are not cut at round corners.
    let round = radius::PANEL - px(2.0);
    match sides {
        Sides::One(palette) => window(palette).rounded_t(round),
        Sides::Both { light, dark } => {
            let half = |palette| window(palette).flex_1().min_w_0();
            div()
                .flex()
                .child(half(light).rounded_tl(round))
                .child(half(dark).rounded_tr(round))
        }
    }
}

/// A sidebar and a list with one selected row, drawn with plain bars.
fn window(palette: &Palette) -> Div {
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
pub(crate) fn icons(pack: &Arc<PackIcons>, palette: &Palette) -> Div {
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
