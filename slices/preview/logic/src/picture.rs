//! What comes out of a file: a [`Picture`], or the reason why there is none.

/// Width and height in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Size {
    /// From left to right.
    pub width: u32,
    /// From top to bottom.
    pub height: u32,
}

/// The square that a picture has to fit into, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Side(pub(crate) u16);

impl Side {
    /// More than the longer side of an 8K screen. Graphics cards take no more than twice
    /// this, and memory is limited by it as well.
    pub const LARGEST: Self = Self(8192);

    /// The nearest size that is allowed.
    #[must_use]
    pub fn new(pixels: u16) -> Self {
        Self(pixels.clamp(1, Self::LARGEST.0))
    }

    /// In pixels.
    #[must_use]
    pub fn get(self) -> u16 {
        self.0
    }
}

/// Pixels ready for the screen: blue, green, red and opacity, a byte each, row by row
/// from the top. Colours are not multiplied by the opacity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    size: Size,
    pixels: Vec<u8>,
}

impl Picture {
    /// Returns `None` when there are no pixels, or not as many as the size says.
    #[must_use]
    pub fn new(size: Size, pixels: Vec<u8>) -> Option<Self> {
        let bytes = u128::from(size.width) * u128::from(size.height) * 4;
        (bytes > 0 && bytes == pixels.len() as u128).then_some(Self { size, pixels })
    }

    /// Its size, which may be smaller than that of the original.
    #[must_use]
    pub fn size(&self) -> Size {
        self.size
    }

    /// Four bytes for each pixel.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// The pixels without a copy.
    #[must_use]
    pub fn into_pixels(self) -> Vec<u8> {
        self.pixels
    }
}

/// A picture that was read from a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decoded {
    /// Made smaller where it did not fit.
    pub picture: Picture,
    /// The size in the file, turned like the picture.
    pub original: Size,
}

impl Decoded {
    /// The picture as large as the file says, or smaller. Drawings are drawn as large as
    /// they were asked for, and would be giants in a text. Takes a moment.
    #[must_use]
    pub fn in_own_size(self) -> Picture {
        let side = self.original.width.max(self.original.height);
        let side = Side::new(u16::try_from(side).unwrap_or(u16::MAX));
        crate::decode::smaller_picture(self.picture, side)
    }
}

/// Why a file gives no picture. It stays so until the file changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unreadable {
    /// It is of no type that we know.
    #[error("the content is of no known type")]
    Unknown,
    /// Its content makes no sense.
    #[error("the file is damaged")]
    Broken,
    /// It would take too much memory.
    #[error("the picture is too large to be shown")]
    TooLarge,
    /// Nobody can read it without its password.
    #[error("the file is protected with a password")]
    Locked,
    /// It ended the helper.
    #[error("the file could not be read safely")]
    Harmful,
    /// Reading it did not end in time.
    #[error("reading the file took too long")]
    TooSlow,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_has_as_many_pixels_as_it_says() {
        let size = |width, height| Size { width, height };
        assert!(Picture::new(size(2, 3), vec![0; 24]).is_some());
        assert!(Picture::new(size(2, 3), vec![0; 23]).is_none());
        assert!(Picture::new(size(0, 3), Vec::new()).is_none());
        // Would be 0 in 32 bits.
        assert!(Picture::new(size(1 << 16, 1 << 16), Vec::new()).is_none());
        assert!(Picture::new(size(u32::MAX, u32::MAX), vec![0; 4]).is_none());
    }

    #[test]
    fn a_side_stays_in_its_limits() {
        let sides = [0, 256, u16::MAX].map(|it| Side::new(it).get());
        assert_eq!(sides, [1, 256, 8192]);
    }
}
