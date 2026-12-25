//! [`Palette`]: every colour of one theme.
//!
//! The palettes chosen by hand are below: change the look of Onyx in `strata.rs`.
//! All others are derived from a few colours.
//!
//! The tests hold every pairing to the contrast promised in the design system,
//! so a new value that is hard to read fails to pass.

use onyx_core::{Category, Mark};

use crate::Color;

mod github;
mod strata;

/// Light or dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    /// Dark text on light layers.
    Light,
    /// Light text on dark layers.
    Dark,
}

/// The colour of a place, shown as a thin band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum Vein {
    Jade,
    Amber,
    Coral,
    Azure,
    Orchid,
}

impl Vein {
    /// Every vein, in the order offered to users.
    pub const ALL: [Self; 5] = [
        Self::Jade,
        Self::Amber,
        Self::Coral,
        Self::Azure,
        Self::Orchid,
    ];
}

/// Every colour in one theme.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    /// Whether this is a light or a dark theme.
    pub appearance: Appearance,
    /// Window and sidebar.
    pub base: Color,
    /// The file area and the preview.
    pub sheet: Color,
    /// Cards and toolbars.
    pub raised: Color,
    /// Menus and dialogs.
    pub float: Color,
    /// Main text.
    pub text: Color,
    /// Secondary text, still readable on every layer.
    pub muted: Color,
    /// Lines between areas.
    pub hairline: Color,
    /// Background of a row under the pointer.
    pub hover: Color,
    /// Background of selected items.
    pub selection: Color,
    /// Main buttons, focus rings and links.
    pub accent: Color,
    /// Text on top of `accent`.
    pub on_accent: Color,
    /// Errors, and actions that destroy something.
    pub danger: Color,
    pub(crate) veins: [Color; 5],
    pub(crate) categories: [Color; 8],
    /// Of what was changed, added, renamed, and is in conflict. Readable as text on
    /// every row.
    pub(crate) marks: [Color; 4],
}

impl Palette {
    /// The Strata palette, the default look of Onyx.
    #[must_use]
    pub const fn strata(appearance: Appearance) -> &'static Self {
        match appearance {
            Appearance::Light => &strata::LIGHT,
            Appearance::Dark => &strata::DARK,
        }
    }

    /// The colours of GitHub.
    #[must_use]
    pub const fn github(appearance: Appearance) -> &'static Self {
        match appearance {
            Appearance::Light => &github::LIGHT,
            Appearance::Dark => &github::DARK,
        }
    }

    /// The colour of a vein.
    #[must_use]
    pub const fn vein(&self, vein: Vein) -> Color {
        // Fieldless enums convert to their position, and the array has one entry
        // for each, so the index is always in range.
        self.veins[vein as usize]
    }

    /// The icon colour of a file category.
    #[must_use]
    pub const fn category(&self, category: Category) -> Color {
        self.categories[category as usize]
    }

    /// The colour of a mark of version control. A letter goes with it, since some
    /// marks share one.
    #[must_use]
    pub const fn mark(&self, mark: Mark) -> Color {
        let [changed, added, renamed, conflict] = self.marks;
        match mark {
            Mark::Inside | Mark::Changed => changed,
            Mark::Added | Mark::New => added,
            Mark::Renamed => renamed,
            Mark::Conflict => conflict,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn layers(palette: &Palette) -> [Color; 4] {
        [palette.base, palette.sheet, palette.raised, palette.float]
    }

    /// The promise every palette makes, whatever it was built from.
    pub(crate) fn unreadable_pairs(palette: &Palette) -> Vec<String> {
        let mut pairs = Vec::new();
        let mut need = |what: String, front: Color, back: Color, minimum: f32| {
            let contrast = front.contrast(back);
            if contrast < minimum {
                pairs.push(format!(
                    "{what} {front:?} on {back:?}: {contrast:.2} < {minimum}"
                ));
            }
        };
        for back in layers(palette) {
            need("danger".into(), palette.danger, back, 4.5);
            need("accent".into(), palette.accent, back, 4.5);
        }
        for back in layers(palette)
            .into_iter()
            .chain([palette.hover, palette.selection])
        {
            need("text".into(), palette.text, back, 4.5);
            need("muted".into(), palette.muted, back, 4.5);
            for mark in Mark::ALL {
                need(format!("{mark:?}"), palette.mark(mark), back, 4.5);
            }
        }
        need("button".into(), palette.on_accent, palette.accent, 4.5);
        for back in [palette.base, palette.sheet, palette.selection] {
            for category in Category::ALL {
                need(
                    format!("{category:?}"),
                    palette.category(category),
                    back,
                    3.0,
                );
            }
            for vein in Vein::ALL {
                need(format!("{vein:?}"), palette.vein(vein), back, 3.0);
            }
        }
        pairs
    }

    #[test]
    fn strata_is_readable() {
        for palette in [&strata::LIGHT, &strata::DARK] {
            assert_eq!(unreadable_pairs(palette), Vec::<String>::new());
        }
    }

    #[test]
    fn dark_layers_get_lighter_as_they_rise() {
        let rise = layers(&strata::DARK).map(Color::luminance);
        assert!(rise.is_sorted_by(|lower, upper| lower < upper), "{rise:?}");
    }
}
