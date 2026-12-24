//! [`Catalogue`]: everything there is to choose from, ready to be shown.

use std::sync::Arc;

use onyx_platform::themes::ThemeService;
use onyx_theme::{Appearance, BuiltIn, CategoryIcons, Palette, ThemeKind};

use crate::{IconChoice, Settings, ThemeChoice, resolve};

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
    pub palette: Arc<Palette>,
}

/// An icon pack on offer.
#[derive(Clone, Debug, PartialEq)]
pub struct IconOption {
    /// The name shown to people.
    pub title: String,
    /// What choosing it means.
    pub choice: IconChoice,
    /// The icons it would give.
    pub icons: Arc<CategoryIcons>,
}

impl Catalogue {
    /// Collects everything on offer. This reads every installed theme, so it can
    /// take a second or two: call it off the UI thread.
    #[must_use]
    pub fn load(system: Appearance, service: &dyn ThemeService) -> Self {
        let follow = Settings {
            theme: ThemeChoice::System,
            icons: IconChoice::System,
            ..Settings::default()
        };
        let current = resolve(&follow, system, service).look;

        let mut own = vec![ThemeOption {
            title: "System".into(),
            choice: ThemeChoice::System,
            palette: current.palette,
        }];
        own.extend(BuiltIn::ALL.map(|theme| ThemeOption {
            title: theme.title().into(),
            choice: ThemeChoice::BuiltIn(theme),
            palette: Arc::new(theme.palette(system)),
        }));

        let mut groups = [
            (ThemeKind::Gtk, "GTK themes"),
            (ThemeKind::Kde, "KDE colour schemes"),
            (ThemeKind::Qt, "Qt colour schemes"),
        ]
        .map(|(kind, title)| {
            (
                kind,
                ThemeGroup {
                    title,
                    themes: Vec::new(),
                },
            )
        });
        for theme in service.themes() {
            let group = groups.iter_mut().find(|(kind, _)| *kind == theme.id.kind());
            if let Some((_, group)) = group {
                group.themes.push(ThemeOption {
                    title: theme.title,
                    choice: ThemeChoice::Installed(theme.id),
                    palette: Arc::new(Palette::derive(&theme.colors)),
                });
            }
        }

        let mut themes = vec![ThemeGroup {
            title: "Themes",
            themes: own,
        }];
        let installed = groups.into_iter().map(|(_, group)| group);
        themes.extend(installed.filter(|group| !group.themes.is_empty()));

        let mut icons = vec![
            IconOption {
                title: "System".into(),
                choice: IconChoice::System,
                icons: current.icons,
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
        let catalogue = Catalogue::load(Appearance::Dark, &NoThemes);
        assert_eq!(catalogue.themes.len(), 1);
        assert_eq!(catalogue.themes[0].themes.len(), 1 + BuiltIn::ALL.len());
        assert_eq!(catalogue.icons.len(), 2);
    }
}
