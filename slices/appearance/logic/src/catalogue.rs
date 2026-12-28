//! [`Catalogue`]: everything there is to choose from, ready to be shown.

use std::sync::Arc;

use onyx_platform::themes::ThemeService;
use onyx_theme::{Appearance, BuiltIn, PackIcons, Palette, ThemeKind};

use crate::families::families;
use crate::{IconChoice, ThemeChoice};

/// The themes and icon packs on offer, with what is needed to preview them.
#[derive(Clone, Debug, PartialEq)]
pub struct Catalogue {
    /// Groups of themes. Empty groups are left out.
    pub themes: Vec<ThemeGroup>,
    /// The icon packs.
    pub icons: Vec<IconOption>,
}

/// Themes that belong together.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeGroup {
    /// The heading.
    pub title: &'static str,
    /// The themes, sorted.
    pub themes: Vec<ThemeOption>,
}

/// A theme on offer.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeOption {
    /// The name shown to people.
    pub title: String,
    /// What choosing it means.
    pub choice: ThemeChoice,
    /// The colours it would give.
    pub sides: Sides,
}

/// The colours of a theme.
#[derive(Clone, Debug, PartialEq)]
pub enum Sides {
    /// It is only light or only dark.
    One(Arc<Palette>),
    /// It is both.
    Both {
        /// While it is light.
        light: Arc<Palette>,
        /// While it is dark.
        dark: Arc<Palette>,
    },
}

impl Sides {
    fn of(palette: impl Fn(Appearance) -> Palette) -> Self {
        let [light, dark] = [Appearance::Light, Appearance::Dark].map(palette);
        if light.appearance == dark.appearance {
            return Self::One(Arc::new(dark));
        }
        Self::Both {
            light: Arc::new(light),
            dark: Arc::new(dark),
        }
    }
}

/// An icon pack on offer.
#[derive(Clone, Debug, PartialEq)]
pub struct IconOption {
    /// The name shown to people.
    pub title: String,
    /// What choosing it means.
    pub choice: IconChoice,
    /// The icons it would give.
    pub icons: Arc<PackIcons>,
}

impl Catalogue {
    /// Collects everything on offer. This reads every installed theme, so it can
    /// take a second or two: call it off the UI thread.
    #[must_use]
    pub fn load(service: &dyn ThemeService) -> Self {
        let mut own = vec![ThemeOption {
            title: "System".into(),
            choice: ThemeChoice::System,
            sides: Sides::of(|appearance| match service.system_theme(appearance) {
                Ok(colors) => Palette::derive(&colors),
                Err(_) => Palette::strata(appearance).clone(),
            }),
        }];
        own.extend(BuiltIn::ALL.map(|theme| ThemeOption {
            title: theme.title().into(),
            choice: ThemeChoice::BuiltIn(theme),
            sides: Sides::of(|appearance| theme.palette(appearance)),
        }));

        let mut found = service.themes();
        let installed = [
            (ThemeKind::Gtk, "GTK themes"),
            (ThemeKind::Kde, "KDE colour schemes"),
            (ThemeKind::Qt, "Qt colour schemes"),
        ]
        .map(|(kind, title)| {
            let (these, others) = found.drain(..).partition(|theme| theme.id.kind() == kind);
            found = others;
            let themes = families(these);
            ThemeGroup { title, themes }
        });

        let mut themes = vec![ThemeGroup {
            title: "Themes",
            themes: own,
        }];
        themes.extend(
            installed
                .into_iter()
                .filter(|group| !group.themes.is_empty()),
        );

        let mut icons = vec![
            IconOption {
                title: "System".into(),
                choice: IconChoice::System,
                icons: Arc::new(service.system_icons().unwrap_or_default()),
            },
            IconOption {
                title: "Onyx".into(),
                choice: IconChoice::BuiltIn,
                icons: Arc::default(),
            },
        ];
        icons.extend(service.icon_packs().into_iter().map(|pack| IconOption {
            title: pack.title,
            choice: IconChoice::Pack(pack.name),
            icons: Arc::new(pack.icons),
        }));
        Self { themes, icons }
    }
}

#[cfg(test)]
mod tests {
    use onyx_platform::themes::NoThemes;

    use super::*;

    #[test]
    fn the_built_in_choices_are_there_on_every_system() {
        let catalogue = Catalogue::load(&NoThemes);
        assert_eq!(catalogue.themes.len(), 1);
        assert_eq!(catalogue.themes[0].themes.len(), 1 + BuiltIn::ALL.len());
        for theme in &catalogue.themes[0].themes {
            assert!(matches!(theme.sides, Sides::Both { .. }), "{}", theme.title);
        }
        assert_eq!(catalogue.icons.len(), 2);
    }
}
