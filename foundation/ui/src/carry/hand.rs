//! [`Hand`]: what follows the pointer while files are carried.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Pixels, Point, SharedString, Window, div, px};

use super::{CarriedFiles, Wish};
use crate::components::FileIcon;
use crate::tokens::{radius, space};
use crate::{ActiveStrata as _, ToHsla as _};

/// Right of the pointer and below it, so that the target stays in sight.
const AWAY: Point<Pixels> = Point {
    x: px(14.0),
    y: px(10.0),
};
/// Longer names are cut.
const WIDEST: Pixels = px(260.0);

/// The name of the file, or how many there are.
pub(crate) struct Hand {
    pub(super) files: CarriedFiles,
    /// Where in the row the pointer was. GPUI keeps it there, but rows are wide.
    pub(super) grab: Point<Pixels>,
}

impl Render for Hand {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(files) = self.files.0.get() else {
            return div();
        };
        let palette = cx.strata().palette();
        let first = files.first();
        let name = first.path.name();
        let name = name.map(|name| SharedString::from(name.display().to_string()));
        let icon = FileIcon::new(first.category).size(px(16.0));
        let icon = icon.named(name.clone().unwrap_or_default());
        let what = match (files.count(), name) {
            (1, Some(name)) => name,
            (count, _) => format!("{count} items").into(),
        };
        // Without a key the drives decide, which nobody has asked yet.
        let verb = match Wish::held(window.modifiers()) {
            Wish::Usual => None,
            Wish::Copy => Some("Copy"),
            Wish::Move => Some("Move"),
        };
        let verb = verb.map(|verb| {
            div()
                .flex_none()
                .text_color(palette.accent.hsla())
                .child(verb)
        });
        let card = div()
            .max_w(WIDEST)
            .px(space::MEDIUM)
            .py(space::TIGHT)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .rounded(radius::PANEL)
            .bg(palette.float.hsla())
            .border_1()
            .border_color(palette.hairline.hsla())
            .shadow_md()
            .text_sm()
            .text_color(palette.text.hsla())
            .children(verb)
            .child(icon)
            .child(div().min_w_0().truncate().child(what));
        div()
            .pl(self.grab.x + AWAY.x)
            .pt(self.grab.y + AWAY.y)
            .child(card)
    }
}
