//! [`Maker`]: who makes pictures, started when the first one is wanted.

use std::sync::Arc;

use gpui_kit::RenderImage;
use image::{Frame, RgbaImage};
use onyx_preview::{Picture, Previews};

/// Who makes pictures.
#[derive(Default)]
pub(crate) enum Maker {
    /// Nobody has asked for a picture yet.
    #[default]
    Asleep,
    Awake(Previews),
    /// It could not be started, and would not start the next time.
    Missing,
}

impl Maker {
    pub(crate) fn awake(&mut self) -> Option<&Previews> {
        if matches!(self, Self::Asleep) {
            *self = Previews::start().map_or_else(
                |error| {
                    log::warn!("there are no previews: {error}");
                    Self::Missing
                },
                Self::Awake,
            );
        }
        match self {
            Self::Awake(previews) => Some(previews),
            Self::Asleep | Self::Missing => None,
        }
    }
}

/// The same pixels for GPUI.
pub(crate) fn to_image(picture: Picture) -> Option<Arc<RenderImage>> {
    let size = picture.size();
    let pixels = RgbaImage::from_raw(size.width, size.height, picture.into_pixels())?;
    // GPUI wants blue first, which is how they come.
    Some(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
}
