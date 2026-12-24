//! Tests with a pretend system that has one theme and one icon pack.

use onyx_core::Category;
use onyx_platform::themes::{IconPack, InstalledTheme, NoThemes};
use onyx_theme::{BuiltIn, Color, PackName, SystemColors, ThemeId};

use super::*;

/// Has the theme `gtk:Sea`, which is also the system's, and the pack `Reef`.
struct Sea;

fn sea() -> SystemColors {
    SystemColors {
        window: Color::hex(0x00_1020),
        view: Color::hex(0x00_1828),
        text: Color::WHITE,
        accent: None,
        danger: None,
    }
}

fn reef() -> CategoryIcons {
    CategoryIcons::find(|_| Some("/reef.svg".into()))
}

impl ThemeService for Sea {
    fn themes(&self) -> Vec<InstalledTheme> {
        Vec::new()
    }

    fn icon_packs(&self) -> Vec<IconPack> {
        Vec::new()
    }

    fn theme(&self, id: &ThemeId) -> Result<SystemColors, ThemeError> {
        let known = id.to_string() == "gtk:Sea";
        known.then(sea).ok_or(ThemeError::NotFound)
    }

    fn system_theme(&self, _: Appearance) -> Result<SystemColors, ThemeError> {
        Ok(sea())
    }

    fn icons(&self, pack: &PackName) -> Result<CategoryIcons, ThemeError> {
        let known = pack.as_str() == "Reef";
        known.then(reef).ok_or(ThemeError::Unusable)
    }

    fn system_icons(&self) -> Result<CategoryIcons, ThemeError> {
        Ok(reef())
    }
}

fn settings(theme: &str, icons: &str) -> Settings {
    Settings {
        theme: theme.parse().unwrap(),
        icons: icons.parse().unwrap(),
        ..Settings::default()
    }
}

#[test]
fn the_system_look_is_used_where_there_is_one() {
    let resolved = resolve(&settings("system", "system"), Appearance::Dark, &Sea);
    assert_eq!(*resolved.look.palette, Palette::derive(&sea()));
    assert!(resolved.look.icons.get(Category::Folder).is_some());
    assert_eq!(resolved.problems, Vec::<String>::new());
}

#[test]
fn elsewhere_the_system_choice_quietly_means_strata() {
    for system in [Appearance::Light, Appearance::Dark] {
        let resolved = resolve(&settings("system", "system"), system, &NoThemes);
        assert_eq!(resolved.look, Look::strata(system));
        assert_eq!(resolved.problems, Vec::<String>::new());
    }
}

#[test]
fn theme_and_icons_are_independent() {
    let resolved = resolve(
        &settings("onyx:marble", "pack:Reef"),
        Appearance::Dark,
        &Sea,
    );
    let marble = BuiltIn::Marble.palette(Appearance::Dark);
    assert_eq!(*resolved.look.palette, marble);
    assert!(!resolved.look.icons.is_empty());

    let resolved = resolve(&settings("gtk:Sea", "onyx"), Appearance::Dark, &Sea);
    assert_eq!(*resolved.look.palette, Palette::derive(&sea()));
    assert!(resolved.look.icons.is_empty());
}

#[test]
fn what_is_missing_is_replaced_and_named() {
    let resolved = resolve(&settings("gtk:Gone", "pack:Lost"), Appearance::Light, &Sea);
    assert_eq!(resolved.look, Look::strata(Appearance::Light));
    assert_eq!(
        resolved.problems,
        [
            "The GTK theme “Gone” is not installed. Showing Strata instead.",
            "The icon pack “Lost” has nothing that Onyx can use. Showing the Onyx icons instead.",
        ]
    );
}
