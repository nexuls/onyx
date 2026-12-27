//! [`Sight`]: how large a picture is shown, and which part of it.
//!
//! All lengths are in pixels of the screen, and places are counted from the middle of the
//! frame. A picture starts as a whole. Whoever comes closer keeps the point below the
//! pointer where it is.

use crate::Size;

/// Pixels of the screen for one of the picture. More shows nothing but squares.
const CLOSEST: f32 = 16.0;
/// A little less than this is no difference that anybody could see.
const SAME: f32 = 1.001;

/// A place or a way: to the right, and down.
type Point = (f32, f32);

/// What a picture is shown in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Width and height of the place for it.
    pub room: (f32, f32),
    /// The size of the picture in its file.
    pub picture: Size,
    /// Whether it is drawn anew in each size, so that it has none of its own.
    pub is_drawing: bool,
}

/// How a picture is looked at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sight {
    /// `None` shows all of it, whatever the size of the frame.
    scale: Option<f32>,
    /// From the middle of the frame to the middle of the picture.
    away: Point,
}

impl Frame {
    #[expect(clippy::cast_precision_loss, reason = "no picture is that large")]
    fn size(&self) -> (f32, f32) {
        let Size { width, height } = self.picture;
        (width.max(1) as f32, height.max(1) as f32)
    }

    /// The scale that shows all of it. Photos are never made larger than they are, since
    /// that adds nothing.
    fn whole(&self) -> f32 {
        let (width, height) = self.size();
        let fits = (self.room.0 / width).min(self.room.1 / height).max(0.0);
        if self.is_drawing { fits } else { fits.min(1.0) }
    }
}

impl Sight {
    /// Whether all of the picture is shown.
    #[must_use]
    pub const fn is_whole(&self) -> bool {
        self.scale.is_none()
    }

    /// Pixels of the screen for one of the picture.
    #[must_use]
    pub fn scale(&self, frame: &Frame) -> f32 {
        let whole = frame.whole();
        // The frame may have grown since.
        self.scale.map_or(whole, |scale| scale.max(whole))
    }

    /// Where the picture lies: its middle, and its width and height.
    #[must_use]
    pub fn place(&self, frame: &Frame) -> (Point, (f32, f32)) {
        let scale = self.scale(frame);
        let size = frame.size();
        let size = (size.0 * scale, size.1 * scale);
        (Self::within(self.away, size, frame), size)
    }

    /// Comes closer by a factor, or goes back by one below 1. What is at `point` stays.
    pub fn zoom(&mut self, by: f32, point: Point, frame: &Frame) {
        self.zoom_to(self.scale(frame) * by, point, frame);
    }

    /// Shows the picture in this scale. What is at `point` stays there.
    pub fn zoom_to(&mut self, scale: f32, point: Point, frame: &Frame) {
        let whole = frame.whole();
        if !scale.is_finite() || scale <= whole * SAME {
            *self = Self::default();
            return;
        }
        let before = self.scale(frame);
        let (away, _) = self.place(frame);
        let scale = scale.min(CLOSEST.max(whole));
        let by = if before > 0.0 { scale / before } else { 1.0 };
        let stays = |point: f32, away: f32| point - (point - away) * by;
        self.scale = Some(scale);
        self.away = (stays(point.0, away.0), stays(point.1, away.1));
        self.away = self.place(frame).0;
    }

    /// Moves the picture along with a hand.
    pub fn pull(&mut self, by: Point, frame: &Frame) {
        let (away, size) = self.place(frame);
        self.away = Self::within((away.0 + by.0, away.1 + by.1), size, frame);
    }

    /// Goes from all of it to one pixel for each, and back. A picture that is whole at that
    /// size already gets twice as large.
    pub fn toggle(&mut self, point: Point, frame: &Frame) {
        if self.is_whole() {
            let whole = frame.whole();
            let closer = if whole * SAME < 1.0 { 1.0 } else { whole * 2.0 };
            self.zoom_to(closer, point, frame);
        } else {
            *self = Self::default();
        }
    }

    /// No edge of the picture comes into the frame while there is more on its other side.
    fn within(away: Point, size: (f32, f32), frame: &Frame) -> Point {
        let within = |away: f32, size: f32, room: f32| {
            let most = ((size - room) / 2.0).max(0.0);
            away.clamp(-most, most)
        };
        (
            within(away.0, size.0, frame.room.0),
            within(away.1, size.1, frame.room.1),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHOTO: Frame = Frame {
        room: (400.0, 400.0),
        picture: Size {
            width: 4000,
            height: 2000,
        },
        is_drawing: false,
    };

    fn icon(is_drawing: bool) -> Frame {
        let side = 32;
        Frame {
            picture: Size {
                width: side,
                height: side,
            },
            is_drawing,
            ..PHOTO
        }
    }

    #[test]
    fn a_picture_starts_as_a_whole() {
        let sight = Sight::default();
        assert_eq!(sight.place(&PHOTO), ((0.0, 0.0), (400.0, 200.0)));
        // A small photo keeps its size, and a drawing has none.
        assert_eq!(sight.place(&icon(false)).1, (32.0, 32.0));
        assert_eq!(sight.place(&icon(true)).1, (400.0, 400.0));
    }

    #[test]
    fn what_is_below_the_pointer_stays() {
        let mut sight = Sight::default();
        let pointer = (100.0, 40.0);
        let below = |sight: &Sight| {
            let ((x, y), (width, height)) = sight.place(&PHOTO);
            ((pointer.0 - x) / width, (pointer.1 - y) / height)
        };
        let before = below(&sight);
        // Far enough that no edge is in the way.
        sight.zoom(5.0, pointer, &PHOTO);
        let after = below(&sight);
        assert!((before.0 - after.0).abs() < 0.001 && (before.1 - after.1).abs() < 0.001);
        sight.zoom(0.1, pointer, &PHOTO);
        assert!(sight.is_whole());
    }

    #[test]
    fn no_edge_comes_into_the_frame() {
        let mut sight = Sight::default();
        sight.pull((50.0, 50.0), &PHOTO);
        assert_eq!(sight.place(&PHOTO).0, (0.0, 0.0));
        sight.zoom_to(0.4, (0.0, 0.0), &PHOTO);
        sight.pull((9000.0, -9000.0), &PHOTO);
        assert_eq!(sight.place(&PHOTO), ((600.0, -200.0), (1600.0, 800.0)));
        // In a larger frame there is less to move.
        let larger = Frame {
            room: (1000.0, 900.0),
            ..PHOTO
        };
        assert_eq!(sight.place(&larger).0, (300.0, 0.0));
    }

    #[test]
    fn two_clicks_go_to_the_real_size_and_back() {
        let mut sight = Sight::default();
        sight.toggle((0.0, 0.0), &PHOTO);
        assert_eq!(sight.scale(&PHOTO), 1.0);
        sight.toggle((0.0, 0.0), &PHOTO);
        assert!(sight.is_whole());
        sight.toggle((0.0, 0.0), &icon(false));
        assert_eq!(sight.scale(&icon(false)), 2.0);
    }

    #[test]
    fn strange_numbers_do_no_harm() {
        let mut sight = Sight::default();
        sight.zoom(f32::INFINITY, (0.0, 0.0), &PHOTO);
        assert!(sight.is_whole());
        sight.zoom(1e9, (0.0, 0.0), &PHOTO);
        assert_eq!(sight.scale(&PHOTO), CLOSEST);
        let nothing = Frame {
            room: (0.0, 0.0),
            ..PHOTO
        };
        let ((x, y), (width, height)) = Sight::default().place(&nothing);
        assert_eq!((x, y, width, height), (0.0, 0.0, 0.0, 0.0));
    }
}
