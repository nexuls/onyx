//! The active theme: the colours, icons and density the app is using now.
//!
//! GPUI Kit keeps its own theme for its components. This module owns the choice
//! and passes it on, so the two never disagree. Which look to use is decided
//! elsewhere, by the `appearance` slice.

use std::sync::Arc;

use gpui_kit::component::{Theme as KitTheme, ThemeMode};
use gpui_kit::{App, Global, Hsla, SharedString, WindowAppearance, rgb};
use onyx_theme::{Fonts, Look, PackIcons};

use crate::kit_theme;
use crate::tokens::{Appearance, Color, Density, Palette, Panes};

/// The settings of the design system in use.
#[derive(Clone, Debug)]
pub struct Strata {
    look: Look,
    fonts: Fonts,
    /// The families that the Kit has found for this system, for interface and code.
    usual: [SharedString; 2],
    /// How tightly rows are packed.
    pub density: Density,
    /// How the parts of the window lie beside each other.
    pub panes: Panes,
}

impl Global for Strata {}

impl Strata {
    /// The colours in use. Shared, so a view can keep them while it draws.
    #[must_use]
    pub fn palette(&self) -> Arc<Palette> {
        Arc::clone(&self.look.palette)
    }

    /// The icon files in use. Empty for our own icons.
    #[must_use]
    pub fn icons(&self) -> &Arc<PackIcons> {
        &self.look.icons
    }
}

/// Reads the theme from any GPUI context.
pub trait ActiveStrata {
    /// The settings in use. Panics if [`init`] was not called.
    fn strata(&self) -> &Strata;
}

impl ActiveStrata for App {
    fn strata(&self) -> &Strata {
        self.global()
    }
}

/// Turns a colour of the theme into the kind GPUI draws with.
pub trait ToHsla {
    /// The same colour, opaque.
    fn hsla(self) -> Hsla;
}

impl ToHsla for Color {
    fn hsla(self) -> Hsla {
        rgb(self.to_hex()).into()
    }
}

/// Starts with the look of Onyx itself. Call once, after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    let look = Look::strata(appearance_of(cx.window_appearance()));
    let kit = KitTheme::global(cx);
    cx.set_global(Strata {
        look: look.clone(),
        fonts: Fonts::default(),
        usual: [kit.font_family.clone(), kit.mono_font_family.clone()],
        density: Density::default(),
        panes: Panes::default(),
    });
    set_look(look, cx);
}

/// Changes colours and icons, and redraws every window.
pub fn set_look(look: Look, cx: &mut App) {
    cx.global_mut::<Strata>().look = look;
    tell_the_kit(cx);
}

/// Changes the letters of the whole app, and redraws every window.
pub fn set_fonts(fonts: Fonts, cx: &mut App) {
    if cx.strata().fonts != fonts {
        cx.global_mut::<Strata>().fonts = fonts;
        tell_the_kit(cx);
    }
}

fn tell_the_kit(cx: &mut App) {
    let Strata {
        look, fonts, usual, ..
    } = cx.strata();
    // The Kit keeps a family until another one is named.
    let families = [&fonts.interface, &fonts.code];
    let families = [0, 1].map(|at| match families[at] {
        Some(family) => family.clone().into(),
        None => usual[at].clone(),
    });
    let config = kit_theme::config(&look.palette, fonts, families);
    let mode = match look.palette.appearance {
        Appearance::Light => ThemeMode::Light,
        Appearance::Dark => ThemeMode::Dark,
    };
    KitTheme::update(cx, |theme| match mode {
        ThemeMode::Light => theme.light_theme = config,
        ThemeMode::Dark => theme.dark_theme = config,
    });
    KitTheme::change(mode, None, cx);
    cx.refresh_windows();
}

/// Whether this look is the one on screen.
#[must_use]
pub fn shows(look: &Look, cx: &App) -> bool {
    cx.strata().look == *look
}

/// Changes how tightly rows are packed, and redraws every window.
pub fn set_density(density: Density, cx: &mut App) {
    cx.global_mut::<Strata>().density = density;
    cx.refresh_windows();
}

/// Changes how the parts of the window lie beside each other, and redraws every window.
pub fn set_panes(panes: Panes, cx: &mut App) {
    cx.global_mut::<Strata>().panes = panes;
    cx.refresh_windows();
}

/// Whether the system wants light or dark.
///
/// Ask a window for the value when there is one: on Linux the app-wide value can
/// be wrong before the first window opens.
#[must_use]
pub fn appearance_of(system: WindowAppearance) -> Appearance {
    match system {
        WindowAppearance::Light | WindowAppearance::VibrantLight => Appearance::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;
    use gpui_kit::component::ActiveTheme as _;
    use onyx_theme::BuiltIn;

    use super::*;

    #[gpui_kit::test]
    fn letters_change_and_go_back(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
            let read = |cx: &App| (cx.theme().font_size, cx.theme().mono_font_size);
            let usual = read(cx);
            assert_eq!(usual.0, crate::tokens::text::BASE);
            let fonts = Fonts {
                interface: Some("Inter".into()),
                interface_size: onyx_core::Within::nearest(18),
                ..Fonts::default()
            };
            set_fonts(fonts, cx);
            assert_eq!(f32::from(read(cx).0), 18.0);
            assert_eq!(cx.theme().font_family, "Inter");
            set_fonts(Fonts::default(), cx);
            assert_eq!(read(cx), usual);
            assert_ne!(cx.theme().font_family, "Inter");
        });
    }

    /// Two dark themes in a row: the Kit must notice although its mode stays.
    #[gpui_kit::test]
    fn the_kit_follows_every_change(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
            for theme in [BuiltIn::Strata, BuiltIn::Basalt, BuiltIn::GitHub] {
                let palette = theme.palette(Appearance::Dark);
                let sheet = palette.sheet;
                set_look(palette.into(), cx);
                assert_eq!(cx.strata().palette().sheet, sheet);
                assert_eq!(cx.theme().background, sheet.hsla(), "{theme:?}");
            }
        });
    }
}
