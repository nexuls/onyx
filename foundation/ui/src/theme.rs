//! The active theme: the colours, icons and density the app is using now.
//!
//! GPUI Kit keeps its own theme for its components. This module owns the choice
//! and passes it on, so the two never disagree. Which look to use is decided
//! elsewhere, by the `appearance` slice.

use std::sync::Arc;

use gpui_kit::component::{Theme as KitTheme, ThemeMode};
use gpui_kit::{App, Global, Hsla, WindowAppearance, rgb};
use onyx_theme::{CategoryIcons, Look};

use crate::kit_theme;
use crate::tokens::{Appearance, Color, Density, Palette};

/// The settings of the design system in use.
#[derive(Clone, Debug)]
pub struct Strata {
    look: Look,
    /// How tightly rows are packed.
    pub density: Density,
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
    pub fn icons(&self) -> &Arc<CategoryIcons> {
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
    cx.set_global(Strata {
        look: look.clone(),
        density: Density::default(),
    });
    set_look(look, cx);
}

/// Changes colours and icons, and redraws every window.
pub fn set_look(look: Look, cx: &mut App) {
    let config = kit_theme::config(&look.palette);
    let mode = match look.palette.appearance {
        Appearance::Light => ThemeMode::Light,
        Appearance::Dark => ThemeMode::Dark,
    };
    cx.global_mut::<Strata>().look = look;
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

    /// Two dark themes in a row: the Kit must notice although its mode stays.
    #[gpui_kit::test]
    fn the_kit_follows_every_change(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
            for theme in [BuiltIn::StrataDark, BuiltIn::Basalt, BuiltIn::Marble] {
                let palette = theme.palette(Appearance::Dark);
                let sheet = palette.sheet;
                set_look(palette.into(), cx);
                assert_eq!(cx.strata().palette().sheet, sheet);
                assert_eq!(cx.theme().background, sheet.hsla(), "{theme:?}");
            }
        });
    }
}
