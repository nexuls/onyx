//! [`Panel`]: how wide the preview beside the files is, and whether it is wanted.

/// The width in pixels, kept while it is switched off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Panel {
    width: u16,
    open: bool,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            width: Self::USUAL,
            open: true,
        }
    }
}

impl Panel {
    /// A photo can be recognised, and the lines about it have room.
    const USUAL: u16 = 340;
    /// Narrower, and the switches for permissions would push their names out.
    const LEAST: u16 = 290;
    /// Wider, and it is no longer something beside the files.
    pub(crate) const MOST: u16 = 900;
    /// Pushed in further than this, the user wants it gone.
    const CLOSES: f32 = 120.0;
    /// The files keep at least this much. Two tiles, or a name with its size.
    const FOR_FILES: f32 = 280.0;

    /// What was remembered. It may come from another version with other limits.
    pub(crate) fn remembered(width: u64, open: bool) -> Self {
        let width = u16::try_from(width).unwrap_or(Self::MOST);
        Self {
            width: width.clamp(Self::LEAST, Self::MOST),
            open,
        }
    }

    /// The width that the user chose.
    #[must_use]
    pub const fn width(self) -> u16 {
        self.width
    }

    /// Whether the user wants it.
    #[must_use]
    pub const fn is_open(self) -> bool {
        self.open
    }

    /// Switches it on.
    pub const fn open(&mut self) {
        self.open = true;
    }

    /// Switches it off.
    pub const fn close(&mut self) {
        self.open = false;
    }

    /// Follows the pointer that drags its edge. Far in, it closes, and it comes back when
    /// the pointer does.
    pub fn drag_to(&mut self, width: f32) {
        self.open = width >= Self::CLOSES;
        if self.open {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "it is between two small numbers"
            )]
            let width = width.clamp(Self::LEAST.into(), Self::MOST.into()) as u16;
            self.width = width;
        }
    }

    /// Goes back to the width it had at first.
    pub const fn reset(&mut self) {
        self.width = Self::USUAL;
    }

    /// The width it gets where it shares this much with the files. `None` if they would
    /// have too little left.
    #[must_use]
    pub fn fitting(self, both: f32) -> Option<u16> {
        let left = both - Self::FOR_FILES;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it is not below the least width, and no screen is that wide"
        )]
        (left >= Self::LEAST.into()).then(|| self.width.min(left as u16))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_stays_within_limits_and_closes_far_in() {
        let mut panel = Panel::default();
        panel.drag_to(9000.0);
        assert_eq!(panel.width(), Panel::MOST);
        panel.drag_to(150.0);
        assert_eq!((panel.width(), panel.is_open()), (Panel::LEAST, true));
        panel.drag_to(300.7);
        panel.drag_to(-40.0);
        assert_eq!((panel.width(), panel.is_open()), (300, false));
        panel.drag_to(400.0);
        assert_eq!((panel.width(), panel.is_open()), (400, true));
    }

    #[test]
    fn the_files_keep_enough_room() {
        let mut panel = Panel::default();
        panel.drag_to(400.0);
        assert_eq!(panel.fitting(900.0), Some(400));
        assert_eq!(panel.fitting(600.0), Some(320));
        assert_eq!(panel.fitting(570.0), Some(Panel::LEAST));
        assert_eq!(panel.fitting(569.0), None);
        assert_eq!(panel.fitting(0.0), None);
    }
}
