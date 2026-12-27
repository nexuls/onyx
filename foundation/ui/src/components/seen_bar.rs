//! The bar on the icon of a film that was begun: so much of it was seen.
//!
//! It lies on a small picture as well as on an icon, so nothing of them shines through.

use gpui_kit::prelude::*;
use gpui_kit::{App, Bounds, Pixels, SharedString, Window, canvas, fill, point, px, size};
use onyx_core::{Mark, SeenPart};

use super::MarkLetter;
use crate::{ActiveStrata as _, ToHsla as _};

/// Where the bar is on an icon of this place, and the part of it that is filled.
fn places(icon: Bounds<Pixels>, seen: SeenPart) -> (Bounds<Pixels>, Bounds<Pixels>) {
    // Thin on small icons, but never a hair.
    let height = (icon.size.height * 0.07).max(px(3.0)).min(px(5.0));
    let left = point(icon.left(), icon.bottom() - height);
    let whole = Bounds::new(left, size(icon.size.width, height));
    // At the beginning, a dot still shows that there is something.
    let width = (whole.size.width * seen.part()).max(height);
    (whole, Bounds::new(left, size(width, height)))
}

/// Draws the bar over an icon.
pub(super) fn paint(icon: Bounds<Pixels>, seen: SeenPart, window: &mut Window, cx: &App) {
    let (whole, filled) = places(icon, seen);
    let palette = cx.strata().palette();
    let round = whole.size.height / 2.0;
    // The rest has to be seen too, or nobody knows how much is left.
    let rest = palette.text.hsla().opacity(0.35);
    for (place, color) in [
        (whole, palette.sheet.hsla()),
        (whole, rest),
        (filled, palette.accent.hsla()),
    ] {
        window.paint_quad(fill(place, color).corner_radii(round));
    }
}

/// The bar for an icon that is an element. It fills the box around it.
pub(super) fn seen_bar(seen: SeenPart) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| paint(bounds, seen, window, cx),
    )
    .absolute()
    .inset_0()
}

/// What the marks of a file say, for people who cannot see them.
pub(super) fn describe(mark: Option<Mark>, seen: Option<SeenPart>) -> Option<SharedString> {
    let mark = mark.map(MarkLetter::words);
    let seen = seen.map(|seen| format!("seen to {} %", seen.hundredths()));
    match (mark, seen) {
        (Some(mark), Some(seen)) => Some(format!("{mark}, {seen}").into()),
        (Some(mark), None) => Some(mark.into()),
        (None, seen) => seen.map(SharedString::from),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn it_grows_with_the_film_and_stays_on_the_icon() {
        let icon = Bounds::new(point(px(10.0), px(20.0)), size(px(64.0), px(64.0)));
        let width = |at| {
            let seen = SeenPart::new(Duration::from_secs(at), Duration::from_secs(100));
            let (whole, filled) = places(icon, seen.unwrap());
            assert_eq!(whole.bottom(), icon.bottom());
            assert!(filled.right() <= whole.right());
            f32::from(filled.size.width)
        };
        assert!((width(50) - 32.0).abs() < 0.01);
        assert!(width(1) >= 3.0 && width(1) < width(20));
    }
}
