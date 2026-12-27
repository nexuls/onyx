//! [`PictureView`]: one picture that can be looked at closely (PRV-03). It starts as a
//! whole, and the wheel, a pinch, two clicks or the buttons bring it nearer.
//!
//! It is read in the size that is on screen. When the user comes closer, the old pixels are
//! stretched until sharper ones are there.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{Bounds, Context, Entity, Pixels, Point, RenderImage, Subscription, Task};
use onyx_core::AbsPath;
use onyx_preview::{Decoded, Frame, Side, Sight, Size};

use crate::ThumbnailModel;
use crate::maker::to_image;

mod render;

/// Nothing is read while the hand still moves.
const REST: Duration = Duration::from_millis(120);
/// Pixels along the longer side, at most. Together they take up to 64 MB, also on the
/// graphics card.
const SHARPEST: f32 = 4096.0;
/// How much more is read than is shown, so that a small step needs nothing new.
const SPARE: f32 = 1.25;

/// The file that is shown, and who can read it again.
pub(crate) struct Source {
    pub(crate) path: AbsPath,
    pub(crate) pictures: Entity<ThumbnailModel>,
}

/// Shows a picture in all the room it gets.
pub(crate) struct PictureView {
    source: Source,
    image: Arc<RenderImage>,
    /// How many pixels were read, along the longer side.
    read: u32,
    /// More than this was asked for already.
    asked: u16,
    original: Size,
    is_drawing: bool,
    sight: Sight,
    /// Where it was drawn last.
    bounds: Bounds<Pixels>,
    /// Pixels of the screen for each of ours.
    density: f32,
    /// Where the hand was last, while it pulls.
    held: Option<Point<Pixels>>,
    sharper: Option<Task<()>>,
    _release: Subscription,
}

impl PictureView {
    /// `None` if there is nothing to show.
    pub(crate) fn new(
        source: Source,
        decoded: Decoded,
        sight: Sight,
        cx: &mut gpui_kit::App,
    ) -> Option<Entity<Self>> {
        use gpui_kit::AppContext as _;
        let Decoded { picture, original } = decoded;
        let read = longer(picture.size());
        let image = to_image(picture)?;
        Some(cx.new(|cx| Self {
            source,
            image,
            read,
            asked: 0,
            original,
            // Only those are ever larger than they say.
            is_drawing: read > longer(original),
            sight,
            bounds: Bounds::default(),
            density: 1.0,
            held: None,
            sharper: None,
            _release: cx.on_release(|view: &mut Self, cx| {
                // The graphics card has a copy.
                cx.drop_image(Arc::clone(&view.image), None);
            }),
        }))
    }

    pub(crate) const fn path(&self) -> &AbsPath {
        &self.source.path
    }

    /// How it is looked at, for another state of the same file.
    pub(crate) const fn sight(&self) -> Sight {
        self.sight
    }

    fn frame(&self) -> Frame {
        let room = self.bounds.size;
        Frame {
            room: (
                f32::from(room.width) * self.density,
                f32::from(room.height) * self.density,
            ),
            picture: self.original,
            is_drawing: self.is_drawing,
        }
    }

    /// The same place, counted from the middle of the frame in pixels of the screen.
    fn seen_from_middle(&self, place: Point<Pixels>) -> (f32, f32) {
        let from = place - self.bounds.center();
        (
            f32::from(from.x) * self.density,
            f32::from(from.y) * self.density,
        )
    }

    /// Changes how it is looked at.
    fn look(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Sight, &Frame)) {
        let frame = self.frame();
        let before = self.sight;
        change(&mut self.sight, &frame);
        if self.sight != before {
            cx.notify();
        }
    }

    /// Reads it again if there are too few pixels for the size on screen.
    fn sharpen(&mut self, cx: &mut Context<Self>) {
        if self.wanted().is_none() || self.sharper.is_some() {
            return;
        }
        self.sharper = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(REST).await;
            let answer = view.update(cx, |view: &mut Self, cx| {
                let side = view.wanted()?;
                view.asked = side.get();
                let path = view.source.path.clone();
                let pictures = view.source.pictures.clone();
                pictures.update(cx, |model, _| model.read(path, side))
            });
            let decoded = match answer {
                Ok(Some(answer)) => answer.recv().await.ok().and_then(Result::ok),
                Ok(None) | Err(_) => None,
            };
            let _ = view.update(cx, |view, cx| {
                view.sharper = None;
                if let Some(decoded) = decoded {
                    view.replace(decoded, cx);
                }
            });
        }));
    }

    /// How large it has to be read, if that is more than there is.
    fn wanted(&self) -> Option<Side> {
        let (_, (width, height)) = self.sight.place(&self.frame());
        #[expect(clippy::cast_precision_loss, reason = "no picture is that large")]
        let (read, original) = (self.read as f32, longer(self.original) as f32);
        let there_are = if self.is_drawing {
            SHARPEST
        } else {
            original.min(SHARPEST)
        };
        let shown = width.max(height).min(there_are);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it lies between nothing and the sharpest"
        )]
        let side = (shown * SPARE).min(there_are).ceil() as u16;
        // A pixel more or less comes from rounding.
        (shown > read + 1.0 && side > self.asked).then(|| Side::new(side))
    }

    fn replace(&mut self, decoded: Decoded, cx: &mut Context<Self>) {
        let read = longer(decoded.picture.size());
        let Some(image) = to_image(decoded.picture) else {
            return;
        };
        self.original = decoded.original;
        self.read = read;
        let before = std::mem::replace(&mut self.image, image);
        cx.drop_image(before, None);
        cx.notify();
    }
}

fn longer(size: Size) -> u32 {
    size.width.max(size.height)
}

#[cfg(test)]
mod tests;
