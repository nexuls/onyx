//! [`Sidebar`]: how wide the sidebar is, and whether it is open.

/// The width in pixels, kept while the sidebar is closed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sidebar {
    width: f32,
    open: bool,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            width: Self::USUAL,
            open: true,
        }
    }
}

impl Sidebar {
    /// Names of places fit well.
    const USUAL: f32 = 240.0;
    /// Narrower, and free space can no longer be read.
    const LEAST: f32 = 180.0;
    const MOST: f32 = 420.0;
    /// Pulled in further than this, the user wants it gone.
    const CLOSES: f32 = 110.0;

    /// The width it has, or would have when opened.
    #[must_use]
    pub const fn width(self) -> f32 {
        self.width
    }

    /// Whether it can be seen.
    #[must_use]
    pub const fn is_open(self) -> bool {
        self.open
    }

    /// Opens or closes it.
    pub const fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Follows the pointer that drags its edge. Far in, it closes, and it comes
    /// back when the pointer does.
    pub const fn drag_to(&mut self, width: f32) {
        self.open = width >= Self::CLOSES;
        if self.open {
            self.width = width.clamp(Self::LEAST, Self::MOST);
        }
    }

    /// Goes back to the width it had at first.
    pub const fn reset(&mut self) {
        self.width = Self::USUAL;
        self.open = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_stays_within_limits_and_closes_far_in() {
        let mut sidebar = Sidebar::default();
        sidebar.drag_to(9000.0);
        assert_eq!(sidebar.width(), Sidebar::MOST);
        sidebar.drag_to(150.0);
        assert_eq!((sidebar.width(), sidebar.is_open()), (Sidebar::LEAST, true));
        sidebar.drag_to(300.0);
        sidebar.drag_to(40.0);
        assert!(!sidebar.is_open());
        sidebar.toggle();
        assert_eq!((sidebar.width(), sidebar.is_open()), (300.0, true));
    }
}
