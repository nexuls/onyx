//! The letters in drawings. Most drawings name fonts of the system they were made on, so
//! something similar has to stand in.

use std::sync::{Arc, OnceLock};

use onyx_platform::confined::font_folders;
use resvg::usvg::fontdb::{Database, Family, ID, Query, Style, Weight};
use resvg::usvg::{Font, FontFamily, FontResolver, FontStyle};

/// What stands in for a kind of letters, best first.
const SERIF: &[&str] = &[
    "Noto Serif",
    "Liberation Serif",
    "DejaVu Serif",
    "Times New Roman",
];
const SANS: &[&str] = &[
    "Noto Sans",
    "Liberation Sans",
    "DejaVu Sans",
    "Arial",
    "Helvetica",
];
const MONO: &[&str] = &[
    "Noto Sans Mono",
    "Liberation Mono",
    "DejaVu Sans Mono",
    "Courier New",
];

pub(super) fn resolver() -> FontResolver<'static> {
    FontResolver {
        // Most drawings have no text, so fonts are looked for when the first one does.
        select_font: Box::new(|font, known| {
            *known = Arc::clone(installed());
            choose(font, known)
        }),
        select_fallback: FontResolver::default_fallback_selector(),
    }
}

/// `usvg` would take letters with serifs for all that it does not know, which are wrong
/// for nearly every diagram.
fn choose(font: &Font, known: &Database) -> Option<ID> {
    let mut families: Vec<_> = font.families().iter().map(family).collect();
    let serif = families.iter().any(|it| match it {
        Family::Name(name) => name.contains("Times") || name.contains("Georgia"),
        Family::Serif => true,
        Family::SansSerif | Family::Cursive | Family::Fantasy | Family::Monospace => false,
    });
    families.push(if serif {
        Family::Serif
    } else {
        Family::SansSerif
    });
    let style = match font.style() {
        FontStyle::Normal => Style::Normal,
        FontStyle::Italic => Style::Italic,
        FontStyle::Oblique => Style::Oblique,
    };
    let weight = Weight(font.weight());
    known.query(&Query {
        families: &families,
        weight,
        style,
        ..Query::default()
    })
}

fn family(family: &FontFamily) -> Family<'_> {
    match family {
        FontFamily::Serif => Family::Serif,
        FontFamily::SansSerif => Family::SansSerif,
        FontFamily::Cursive => Family::Cursive,
        FontFamily::Fantasy => Family::Fantasy,
        FontFamily::Monospace => Family::Monospace,
        FontFamily::Named(name) => Family::Name(name),
    }
}

/// Reads the names of all fonts, once for each helper.
fn installed() -> &'static Arc<Database> {
    static FONTS: OnceLock<Arc<Database>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut fonts = Database::new();
        for folder in font_folders() {
            fonts.load_fonts_dir(folder);
        }
        let find = |names: &[&'static str]| {
            let is_there = |name: &str| {
                let mut families = fonts.faces().flat_map(|face| &face.families);
                families.any(|(family, _)| family == name)
            };
            names.iter().copied().find(|name| is_there(name))
        };
        let (serif, sans, mono) = (find(SERIF), find(SANS), find(MONO));
        if let Some(name) = serif.or(sans) {
            fonts.set_serif_family(name);
        }
        if let Some(name) = sans.or(serif) {
            fonts.set_sans_serif_family(name);
        }
        if let Some(name) = mono {
            fonts.set_monospace_family(name);
        }
        Arc::new(fonts)
    })
}
