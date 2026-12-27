//! The links on a page of a PDF.

use hayro::hayro_interpret::TransformExt as _;
use hayro::hayro_syntax::Pdf;
use hayro::hayro_syntax::object::{Array, Dict, Name, Rect, String as Text};
use hayro::hayro_syntax::page::Page;
use hayro::kurbo::Point;

use super::outline::{Places, text};
use crate::document::{Area, PageLink, Target};

/// More on one page would be a hostile file.
const MOST: usize = 5000;

pub(super) fn read(pdf: &Pdf, page: &Page<'_>) -> Vec<PageLink> {
    let Some(notes) = page.raw().get::<Array<'_>>("Annots") else {
        return Vec::new();
    };
    let links = notes.iter::<Dict<'_>>().take(MOST);
    let links = links.filter(|note| note.get::<Name<'_>>("Subtype").as_deref() == Some(b"Link"));
    let mut links = links.peekable();
    if links.peek().is_none() {
        return Vec::new();
    }
    let places = Places::of(pdf);
    links
        .filter_map(|link| {
            let place = link.get::<Rect>("Rect")?;
            let one = seen(page, (place.x0, place.y0));
            let other = seen(page, (place.x1, place.y1));
            let target = match places.of_item(&link) {
                Some(place) => Target::Place(place),
                None => Target::Web(address(&link)?),
            };
            Some(PageLink {
                area: Area::between(one, other),
                target,
            })
        })
        .collect()
}

/// Only what a browser or a program for mail opens.
fn address(link: &Dict<'_>) -> Option<String> {
    let address = link.get::<Dict<'_>>("A")?.get::<Text<'_>>("URI")?;
    let address = text(address.as_bytes());
    let is_known = ["http://", "https://", "mailto:"].iter().any(|start| {
        let beginning = address.get(..start.len());
        beginning.is_some_and(|it| it.eq_ignore_ascii_case(start))
    });
    is_known.then_some(address)
}

/// Where a point of the file is on the page as we see it.
#[expect(clippy::cast_possible_truncation, reason = "pages are not that large")]
pub(super) fn seen(page: &Page<'_>, (across, up): (f64, f64)) -> (f32, f32) {
    let place = page.initial_transform(true).to_kurbo() * Point::new(across, up);
    (place.x as f32, place.y as f32)
}
