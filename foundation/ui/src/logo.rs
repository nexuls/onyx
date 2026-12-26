//! [`Logo`]: the marks of Onyx and Geode, and [`Assets`], which holds them beside
//! the icons of the Kit.
//!
//! In a row of icons a logo is one of them, in one colour. As a [`Symbol`] it goes
//! wherever an icon goes. On its own, drawn by [`logo`], the crystal of Geode has
//! the accent colour. [`wordmark`] draws the name.

use std::borrow::Cow;

use gpui_kit::assets::{AllAssets, IconName, IconNamed};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, AssetSource, Pixels, Result, Role, SharedString, div, svg};

use crate::{ActiveStrata as _, ToHsla as _};

/// The mark of one of the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Logo {
    /// The closed stone: the app, and its explorer.
    Onyx,
    /// The opened stone: a folder as a workspace.
    Geode,
}

const STONE: &str = "brand/geode-stone.svg";
const CRYSTAL: &str = "brand/geode-crystal.svg";

const ONYX_NAME: &str = "brand/onyx-name.svg";
const GEODE_NAME: &str = "brand/geode-name.svg";

/// The files that are ours, by the path the app asks for.
const FILES: [(&str, &[u8]); 6] = [
    (
        ONYX_NAME,
        include_bytes!("../../../assets/brand/onyx/wordmark.svg"),
    ),
    (
        GEODE_NAME,
        include_bytes!("../../../assets/brand/geode/wordmark.svg"),
    ),
    (
        "brand/onyx.svg",
        include_bytes!("../../../assets/brand/onyx/symbolic.svg"),
    ),
    (
        "brand/geode.svg",
        include_bytes!("../../../assets/brand/geode/symbolic.svg"),
    ),
    (
        STONE,
        include_bytes!("../../../assets/brand/geode/symbolic-stone.svg"),
    ),
    (
        CRYSTAL,
        include_bytes!("../../../assets/brand/geode/symbolic-crystal.svg"),
    ),
];

impl IconNamed for Logo {
    fn path(self) -> SharedString {
        match self {
            Self::Onyx => "brand/onyx.svg",
            Self::Geode => "brand/geode.svg",
        }
        .into()
    }
}

/// An icon of the Kit or one of our logos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Symbol {
    /// One of the Kit.
    Icon(IconName),
    /// One of ours.
    Logo(Logo),
}

impl IconNamed for Symbol {
    fn path(self) -> SharedString {
        match self {
            Self::Icon(icon) => IconNamed::path(icon),
            Self::Logo(logo) => logo.path(),
        }
    }
}

impl From<IconName> for Symbol {
    fn from(icon: IconName) -> Self {
        Self::Icon(icon)
    }
}

impl From<Logo> for Symbol {
    fn from(logo: Logo) -> Self {
        Self::Logo(logo)
    }
}

/// A logo that stands on its own, in the colours of the theme.
pub fn logo(logo: Logo, size: Pixels, cx: &App) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let (stone, crystal) = match logo {
        Logo::Onyx => (Icon::new(logo), None),
        Logo::Geode => (
            Icon::default().path(STONE),
            Some(Icon::default().path(CRYSTAL)),
        ),
    };
    let crystal = crystal.map(|crystal| {
        let crystal = crystal.with_size(size).text_color(palette.accent.hsla());
        div().absolute().inset_0().child(crystal)
    });
    div()
        .relative()
        .flex_none()
        .size(size)
        .child(stone.with_size(size).text_color(palette.text.hsla()))
        .children(crystal)
}

/// How wide a [`wordmark`] is.
#[must_use]
pub fn wordmark_width(name: Logo, height: Pixels) -> Pixels {
    // Of the files, whose letters are 100 high.
    height
        * match name {
            Logo::Onyx => 5.779,
            Logo::Geode => 7.29,
        }
}

/// The name in the letters of the brand, which are drawn and need no font. All of them
/// are capitals of this height.
pub fn wordmark(name: Logo, height: Pixels, cx: &App) -> impl IntoElement + use<> {
    let (path, label) = match name {
        Logo::Onyx => (ONYX_NAME, "Onyx"),
        Logo::Geode => (GEODE_NAME, "Geode"),
    };
    let letters = svg()
        .path(path)
        .size_full()
        .text_color(cx.strata().palette().text.hsla());
    div()
        .id(path)
        .role(Role::Heading)
        .aria_label(label)
        .flex_none()
        .w(wordmark_width(name, height))
        .h(height)
        .child(letters)
}

/// Icons and logos for the app: pass it to `with_assets`.
///
/// The Kit's smaller default set holds only the icons its own components use,
/// and a missing icon is drawn as blank space without an error.
#[derive(Clone, Copy, Debug)]
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match FILES.iter().find(|(name, _)| *name == path) {
            Some((_, file)) => Ok(Some(Cow::Borrowed(file))),
            None => AllAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let ours = FILES.iter().map(|(name, _)| *name);
        let mut found = AllAssets.list(path)?;
        found.extend(ours.filter(|name| name.starts_with(path)).map(Into::into));
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_symbol_has_a_file() {
        let symbols: [Symbol; 3] = [
            Logo::Onyx.into(),
            Logo::Geode.into(),
            IconName::Folder.into(),
        ];
        let paths = symbols.map(IconNamed::path);
        for path in paths
            .iter()
            .map(AsRef::as_ref)
            .chain([STONE, CRYSTAL, ONYX_NAME, GEODE_NAME])
        {
            let file = Assets.load(path).ok().flatten();
            assert!(file.is_some_and(|file| !file.is_empty()), "{path}");
        }
    }

    #[test]
    fn logos_are_listed_beside_icons() {
        assert_eq!(Assets.list("brand/").unwrap().len(), FILES.len());
        assert!(Assets.list("icons/").unwrap().len() > 100);
    }
}
