//! The icon of a file: from the user's icon pack, or our own.
//!
//! Ours show the category, and take its colour. Shape and colour both tell it, so
//! it is never colour alone. Icons of a pack keep their colours, and may be made
//! for one type of file.
//!
//! A small picture of the file itself can take the place of any icon.

use std::path::Path;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Hsla, IntoElement, Pixels, RenderImage, RenderOnce, SharedString, Size,
    Window, div, img, px,
};
use onyx_core::Category;
use onyx_theme::PackIcons;

use crate::tokens::RowSizes as _;
use crate::{ActiveStrata as _, ToHsla as _};

/// A pack's icons are detailed drawings and need more room than our outlines.
const PACK_SCALE: f32 = 1.25;

/// How round the corners of a picture are, as a share of its side.
pub(super) const ROUNDING: f32 = 0.06;

/// An icon for a kind of file.
#[derive(IntoElement)]
pub struct FileIcon {
    category: Category,
    name: Option<SharedString>,
    size: Option<Pixels>,
    pack: Option<Arc<PackIcons>>,
    picture: Option<Arc<RenderImage>>,
}

impl FileIcon {
    /// An icon sized for a row at the current density.
    #[must_use]
    pub fn new(category: Category) -> Self {
        Self {
            category,
            name: None,
            size: None,
            pack: None,
            picture: None,
        }
    }

    /// The name of the file, for packs with icons for single types.
    #[must_use]
    pub fn named(mut self, name: SharedString) -> Self {
        self.name = Some(name);
        self
    }

    /// Uses a fixed size, for grids and previews.
    #[must_use]
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }

    /// Shows the icon of another pack than the one in use, to preview it.
    #[must_use]
    pub fn from_pack(mut self, pack: Arc<PackIcons>) -> Self {
        self.pack = Some(pack);
        self
    }

    /// Shows a picture of the file in place of an icon, if there is one.
    #[must_use]
    pub fn picture(mut self, picture: Option<Arc<RenderImage>>) -> Self {
        self.picture = picture;
        self
    }

    /// The picture that takes the place of the icon.
    pub(super) const fn as_picture(&self) -> Option<&Arc<RenderImage>> {
        self.picture.as_ref()
    }

    /// The drawing and its colour if it is one of ours, for places that draw it
    /// without an element.
    pub(super) fn outline(&self, cx: &App) -> Option<(SharedString, Hsla)> {
        let strata = cx.strata();
        let color = strata.palette().category(self.category).hsla();
        let ours = || (icon(self.category).path(), color);
        self.file(strata.icons()).is_none().then(ours)
    }

    fn file<'a>(&'a self, in_use: &'a PackIcons) -> Option<&'a Arc<Path>> {
        let pack = self.pack.as_deref().unwrap_or(in_use);
        match &self.name {
            Some(name) => pack.of_file(self.category, name),
            None => pack.get(self.category),
        }
    }
}

impl RenderOnce for FileIcon {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let strata = cx.strata();
        let size = self.size.unwrap_or(strata.density.icon_size());
        let color = strata.palette().category(self.category).hsla();
        if let Some(picture) = self.picture {
            let fitted = fitted(size, &picture);
            // An image alone would grow out of the square if it is high.
            let picture = img(picture)
                .w(fitted.width)
                .h(fitted.height)
                .rounded(size * ROUNDING);
            let square = div().size(size).flex_none().flex();
            return square
                .items_center()
                .justify_center()
                .child(picture)
                .into_any_element();
        }
        let category = self.category;
        let ours = move || {
            let icon = Icon::new(icon(category)).with_size(size);
            icon.text_color(color).into_any_element()
        };
        match self.file(strata.icons()) {
            Some(file) => from_file(file, size, ours),
            None => ours(),
        }
    }
}

/// The size in which a picture fits into a square. Tiny ones do not grow, since they would
/// only be blurred.
pub(super) fn fitted(side: Pixels, picture: &RenderImage) -> Size<Pixels> {
    #[expect(
        clippy::cast_precision_loss,
        reason = "small pictures have small numbers"
    )]
    let pixels = picture.size(0).map(|pixels| u32::from(pixels) as f32);
    let share = f32::from(side) / pixels.width.max(pixels.height).max(1.0);
    pixels.map(|pixels| px(pixels * share.min(1.0)))
}

/// The file is read in the background. One that cannot be drawn, for example
/// because the pack was removed, is replaced by our icon.
fn from_file(
    file: &Arc<Path>,
    size: Pixels,
    fallback: impl Fn() -> AnyElement + 'static,
) -> AnyElement {
    // The extra room is taken from the surrounding gap, so rows do not move
    // when the pack changes.
    let drawn = size * PACK_SCALE;
    img(Arc::clone(file))
        .size(drawn)
        .flex_none()
        .m((size - drawn) / 2.0)
        .with_fallback(fallback)
        .into_any_element()
}

fn icon(category: Category) -> IconName {
    match category {
        Category::Folder => IconName::Folder,
        Category::Image => IconName::Image,
        Category::Audio => IconName::Music,
        Category::Video => IconName::Film,
        Category::Document => IconName::FileText,
        Category::Code => IconName::FileCode,
        Category::Archive => IconName::FileArchive,
        Category::Other => IconName::File,
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::AssetSource as _;

    use super::*;

    #[test]
    fn every_category_has_an_icon_we_ship() {
        for category in Category::ALL {
            let path = icon(category).path();
            let file = crate::Assets.load(&path).ok().flatten();
            assert!(
                file.is_some_and(|svg| !svg.is_empty()),
                "{category:?}: {path}"
            );
        }
    }

    #[test]
    fn pictures_keep_their_shape_and_tiny_ones_their_size() {
        let fitted = |width, height| {
            let pixels = image::RgbaImage::new(width, height);
            let picture = RenderImage::new(vec![image::Frame::new(pixels)]);
            let size = fitted(px(100.0), &picture);
            (f32::from(size.width), f32::from(size.height))
        };
        assert_eq!(fitted(400, 200), (100.0, 50.0));
        assert_eq!(fitted(100, 200), (50.0, 100.0));
        assert_eq!(fitted(20, 10), (20.0, 10.0));
    }
}
