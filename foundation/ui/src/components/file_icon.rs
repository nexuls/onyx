//! The icon of a file: from the user's icon pack, or our own.
//!
//! Ours show the category, and take its colour. Shape and colour both tell it, so
//! it is never colour alone. Icons of a pack keep their colours, and may be made
//! for one type of file.

use std::path::Path;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    AnyElement, App, Hsla, IntoElement, Pixels, RenderOnce, SharedString, Styled as _,
    StyledImage as _, Window, img,
};
use onyx_core::Category;
use onyx_theme::PackIcons;

use crate::tokens::RowSizes as _;
use crate::{ActiveStrata as _, ToHsla as _};

/// A pack's icons are detailed drawings and need more room than our outlines.
const PACK_SCALE: f32 = 1.25;

/// An icon for a kind of file.
#[derive(IntoElement)]
pub struct FileIcon {
    category: Category,
    name: Option<SharedString>,
    size: Option<Pixels>,
    pack: Option<Arc<PackIcons>>,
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
}
