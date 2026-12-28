//! Tests of the model without a window, on a system without themes.

use std::sync::atomic::{AtomicBool, Ordering};

use gpui_kit::TestAppContext;
use onyx_appearance::{IconPack, InstalledTheme, NoThemes, ThemeError};
use onyx_theme::{BuiltIn, Color, PackIcons, PackName, Palette, SystemColors, ThemeId};
use onyx_ui::ActiveStrata as _;

use super::*;

fn start(folder: &AbsPath, cx: &mut TestAppContext) -> Entity<AppearanceModel> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        let loaded = Loaded::read(Arc::new(NoThemes), Some(folder), Appearance::Dark);
        cx.new(|cx| AppearanceModel::new(loaded, cx))
    })
}

fn colours(cx: &mut TestAppContext) -> Palette {
    cx.update(|cx| (*cx.strata().palette()).clone())
}

#[gpui_kit::test]
fn a_choice_is_drawn_and_remembered(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let folder = AbsPath::parse(folder.path()).unwrap();
    let model = start(&folder, cx);
    assert_eq!(colours(cx), *Palette::strata(Appearance::Dark));

    // Two quick clicks: the last one counts, on screen and in the file.
    model.update(cx, |model, cx| {
        model.choose_theme(ThemeChoice::BuiltIn(BuiltIn::Basalt), cx);
        model.choose_theme(ThemeChoice::BuiltIn(BuiltIn::Contrast), cx);
    });
    cx.run_until_parked();
    let contrast = BuiltIn::Contrast.palette(Appearance::Dark);
    assert_eq!(colours(cx), contrast);
    model.read_with(cx, |model, _| assert_eq!(model.problems().count(), 0));

    let loaded = Loaded::read(Arc::new(NoThemes), Some(&folder), Appearance::Dark);
    assert_eq!(*loaded.resolved.look.palette, contrast);
}

#[gpui_kit::test]
fn a_missing_theme_is_reported_and_kept(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let folder = AbsPath::parse(folder.path()).unwrap();
    let model = start(&folder, cx);
    let theme: ThemeChoice = "gtk:Gone".parse().unwrap();
    model.update(cx, |model, cx| model.choose_theme(theme.clone(), cx));
    cx.run_until_parked();
    model.read_with(cx, |model, _| {
        assert_eq!(model.problems().count(), 1);
        assert_eq!(model.settings().theme, theme);
    });
}

#[gpui_kit::test]
fn a_failed_save_is_reported(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    // A file cannot hold the settings file.
    let blocked = tempfile::NamedTempFile::new_in(folder.path()).unwrap();
    let model = start(&AbsPath::parse(blocked.path()).unwrap(), cx);
    model.update(cx, |model, cx| {
        model.choose_theme(ThemeChoice::BuiltIn(BuiltIn::Basalt), cx);
    });
    cx.run_until_parked();
    model.read_with(cx, |model, _| {
        let problems: Vec<_> = model.problems().collect();
        assert!(problems[0].contains("could not be saved"), "{problems:?}");
    });
    assert_eq!(colours(cx), BuiltIn::Basalt.palette(Appearance::Dark));
}

/// A desktop whose theme turns blue when told to.
struct Desktop(AtomicBool);

impl ThemeService for Desktop {
    fn system_theme(&self, _: Appearance) -> Result<SystemColors, ThemeError> {
        let blue = self.0.load(Ordering::Relaxed);
        Ok(SystemColors {
            window: Color::hex(if blue { 0x00_0030 } else { 0x30_0000 }),
            view: Color::BLACK,
            text: Color::WHITE,
            accent: None,
            danger: None,
        })
    }

    fn themes(&self) -> Vec<InstalledTheme> {
        NoThemes.themes()
    }

    fn icon_packs(&self) -> Vec<IconPack> {
        NoThemes.icon_packs()
    }

    fn theme(&self, id: &ThemeId) -> Result<SystemColors, ThemeError> {
        NoThemes.theme(id)
    }

    fn icons(&self, pack: &PackName) -> Result<PackIcons, ThemeError> {
        NoThemes.icons(pack)
    }

    fn system_icons(&self) -> Result<PackIcons, ThemeError> {
        NoThemes.system_icons()
    }
}

#[gpui_kit::test]
fn a_new_desktop_theme_is_picked_up(cx: &mut TestAppContext) {
    let desktop = Arc::new(Desktop(AtomicBool::new(false)));
    let service = Arc::clone(&desktop);
    let model = cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        let loaded = Loaded::read(service, None, Appearance::Dark);
        cx.new(|cx| AppearanceModel::new(loaded, cx))
    });
    model.update(cx, |model, cx| model.choose_theme(ThemeChoice::System, cx));
    cx.run_until_parked();
    let red = colours(cx);
    desktop.0.store(true, Ordering::Relaxed);
    model.update(cx, AppearanceModel::refresh);
    cx.run_until_parked();
    assert_ne!(colours(cx).base, red.base);
}

#[gpui_kit::test]
fn light_and_dark_can_be_switched_by_hand(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let folder = AbsPath::parse(folder.path()).unwrap();
    let model = start(&folder, cx);
    for wanted in [Appearance::Light, Appearance::Dark] {
        model.update(cx, AppearanceModel::switch_brightness);
        cx.run_until_parked();
        assert_eq!(colours(cx), *Palette::strata(wanted));
    }
}
