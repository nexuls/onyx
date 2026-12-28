//! [`Waiting`]: what is on screen until the file was read. It comes at once, so that nobody
//! takes the file from before for this one.
//!
//! The files beside it often have a small picture already. Drawn large it is blurred, but in
//! the right place, and the sharp one only has to take over.

use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Bounds, Context, Corners, DevicePixels, Pixels, RenderImage, SharedString, Size,
    canvas, point, px, size,
};
use onyx_core::{AbsPath, Category};
use onyx_ui::components::Loader;
use onyx_ui::tokens::{button, space};

use super::{GlanceView, Shown};

/// One file on its way.
pub(super) struct Waiting {
    /// Tells it from the one before, whose loader may be in sight already.
    id: SharedString,
    small: Option<Small>,
}

struct Small {
    image: Arc<RenderImage>,
    /// The file has no more pixels than these.
    is_all: bool,
}

impl GlanceView {
    /// Shows that this file is on its way.
    pub(super) fn wait_for(&mut self, path: &AbsPath, category: Category, cx: &mut Context<Self>) {
        let small = match category {
            Category::Image => self.pictures.as_ref().and_then(|pictures| {
                let (image, is_all) = pictures.read(cx).largest(path)?;
                Some(Small { image, is_all })
            }),
            Category::Folder
            | Category::Audio
            | Category::Video
            | Category::Document
            | Category::Code
            | Category::Archive
            | Category::Other => None,
        };
        let id = path.as_path().display().to_string().into();
        let shown = match category {
            // It lies above something else, which says the same.
            Category::Folder => Shown::Nothing,
            Category::Image
            | Category::Audio
            | Category::Video
            | Category::Document
            | Category::Code
            | Category::Archive
            | Category::Other => Shown::Waiting(Waiting { id, small }),
        };
        self.replace(shown, cx);
    }

    /// Lets go of what is shown, since this file will be asked for in a moment.
    pub fn expect(&mut self, path: &AbsPath, category: Category, cx: &mut Context<Self>) {
        if self.subject.as_ref() != Some(path) {
            (self.subject, self.coming) = (None, None);
            self.wait_for(path, category, cx);
        }
    }
}

impl Waiting {
    pub(super) fn draw(&self, density: f32) -> AnyElement {
        let Some(small) = &self.small else {
            return Loader::new(self.id.clone()).into_any_element();
        };
        let (image, is_all) = (Arc::clone(&small.image), small.is_all);
        canvas(
            |_, _, _| {},
            move |room, (), window, _| {
                let place = place(room, image.size(0), density, is_all);
                let drawn = window.paint_image(room, place, Corners::default(), image, 0, false);
                if let Err(error) = drawn {
                    log::warn!("a small picture could not be drawn: {error}");
                }
            },
        )
        .size_full()
        .into_any_element()
    }
}

/// Where the sharp picture will be: above its buttons, as large as it fits.
fn place(
    mut room: Bounds<Pixels>,
    pixels: Size<DevicePixels>,
    density: f32,
    is_all: bool,
) -> Bounds<Pixels> {
    room.size.height = (room.size.height - button::BAR - space::SMALL).max(px(1.0));
    #[allow(clippy::cast_precision_loss, reason = "small pictures have few pixels")]
    let own = |length: DevicePixels| (length.0.max(1)) as f32 / density;
    let (width, height) = (own(pixels.width), own(pixels.height));
    let fits = (f32::from(room.size.width) / width).min(f32::from(room.size.height) / height);
    let scale = if is_all { fits.min(1.0) } else { fits };
    let middle = room.origin + point(room.size.width / 2.0, room.size.height / 2.0);
    Bounds::centered_at(middle, size(px(width * scale), px(height * scale)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_picture_lies_where_the_sharp_one_will() {
        let room = Bounds::new(point(px(10.0), px(0.0)), size(px(400.0), px(336.0)));
        let pixels = size(DevicePixels(100), DevicePixels(50));
        let large = place(room, pixels, 1.0, false);
        assert_eq!(large.size, size(px(400.0), px(200.0)));
        assert_eq!(large.center(), point(px(210.0), px(150.0)));
        // It has no more pixels, and will not be larger either.
        assert_eq!(place(room, pixels, 1.0, true).size.width, px(100.0));
    }
}
