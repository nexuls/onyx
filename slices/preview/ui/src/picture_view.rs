//! [`PictureView`]: one picture that can be looked at closely (PRV-03). It starts as a
//! whole, and the wheel, a pinch, two clicks or the buttons bring it nearer.
//!
//! It is read in the size that is on screen. When the user comes closer, the old pixels are
//! stretched until sharper ones are there.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, Pixels, Point, RenderImage, Subscription, Task,
};
use onyx_core::AbsPath;
use onyx_preview::{Decoded, Frame, Picture, Side, Sight, Size, Turn};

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

/// How a picture is looked at, for another state of the same file.
#[derive(Clone, Copy, Default)]
pub(crate) struct How {
    pub(crate) sight: Sight,
    pub(crate) turn: Turn,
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
    /// How the pixels lie, and how the user wants them. The first follows the second.
    turned: Turn,
    turn: Turn,
    /// Where it was drawn last.
    bounds: Bounds<Pixels>,
    /// Pixels of the screen for each of ours.
    density: f32,
    /// Where the hand was last, while it pulls.
    held: Option<Point<Pixels>>,
    sharper: Option<Task<()>>,
    turning: Option<Task<()>>,
    _release: Subscription,
}

impl PictureView {
    /// `None` if there is nothing to show. The pixels are turned already as `how` says.
    pub(crate) fn new(
        source: Source,
        decoded: Decoded,
        how: How,
        cx: &mut gpui_kit::App,
    ) -> Option<Entity<Self>> {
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
            sight: how.sight,
            turned: how.turn,
            turn: how.turn,
            bounds: Bounds::default(),
            density: 1.0,
            held: None,
            sharper: None,
            turning: None,
            _release: cx.on_release(|view: &mut Self, cx| {
                // The graphics card has a copy.
                cx.drop_image(Arc::clone(&view.image), None);
            }),
        }))
    }

    pub(crate) const fn path(&self) -> &AbsPath {
        &self.source.path
    }

    pub(crate) const fn how(&self) -> How {
        How {
            sight: self.sight,
            turn: self.turn,
        }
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
        let is_busy = self.sharper.is_some() || self.turning.is_some();
        if is_busy || self.wanted().is_none() {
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
            // Turning it drops this task, so the turn stays the same.
            let turn = view.read_with(cx, |view, _| view.turn);
            let turned = match decoded.zip(turn.ok()) {
                Some((decoded, turn)) => {
                    let turned = cx.background_spawn(async move { decoded.turned(turn) });
                    Some(turned.await)
                }
                None => None,
            };
            let _ = view.update(cx, |view, cx| {
                view.sharper = None;
                if let Some(decoded) = turned {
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

    /// Turns what is on screen, and shows all of it. The file stays as it is.
    pub(crate) fn turn(&mut self, turn: fn(Turn) -> Turn, cx: &mut Context<Self>) {
        self.turn = turn(self.turn);
        (self.sharper, self.asked) = (None, 0);
        if self.turning.is_none() {
            self.follow_turn(cx);
        }
    }

    /// A large picture takes a moment, and the user may turn it further meanwhile.
    fn follow_turn(&mut self, cx: &mut Context<Self>) {
        let (image, original, turn) = (Arc::clone(&self.image), self.original, self.turn);
        let way = turn.since(self.turned);
        if way == Turn::None {
            self.turning = None;
            return;
        }
        let turned = cx.background_spawn(async move {
            let picture = pixels(&image)?;
            Some(Decoded { picture, original }.turned(way))
        });
        self.turning = Some(cx.spawn(async move |view, cx| {
            let turned = turned.await;
            let _ = view.update(cx, |view: &mut Self, cx| {
                if let Some(decoded) = turned {
                    view.sight = Sight::default();
                    view.replace(decoded, cx);
                }
                view.turned = turn;
                view.follow_turn(cx);
            });
        }));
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

/// The picture that is on screen.
fn pixels(image: &RenderImage) -> Option<Picture> {
    let size = image.size(0);
    let size = Size {
        width: u32::try_from(size.width.0).ok()?,
        height: u32::try_from(size.height.0).ok()?,
    };
    Picture::new(size, image.as_bytes(0)?.to_vec())
}

fn longer(size: Size) -> u32 {
    size.width.max(size.height)
}

#[cfg(test)]
mod tests;
