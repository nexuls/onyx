//! [`Arrangement`]: what of the speaker view fits into the pane, and where.

use gpui_kit::{Pixels, Size, px};

/// From here on, two slides fit beside each other.
const WIDE: Pixels = px(720.0);
/// Below that, a second slide would make the first one tiny.
const HIGH: Pixels = px(520.0);
/// The least for the slide, its tools and the line above.
const LOW: Pixels = px(300.0);

/// How the parts are put together. The slide, the steps and the end are always there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Arrangement {
    /// The next slide and the notes on the right.
    Beside,
    /// The same below the slide, next to each other.
    Below,
    /// The slide with its tools.
    Slide,
    /// The slide, and only the way back and on.
    Bare,
}

impl Arrangement {
    pub(super) fn of(room: Size<Pixels>) -> Self {
        if room.height < LOW {
            Self::Bare
        } else if room.width >= WIDE {
            Self::Beside
        } else if room.height >= HIGH {
            Self::Below
        } else {
            Self::Slide
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::size;

    use super::*;

    #[test]
    fn small_panes_leave_out_what_matters_least() {
        for (width, height, wanted) in [
            (1200.0, 800.0, Arrangement::Beside),
            (1200.0, 320.0, Arrangement::Beside),
            (500.0, 800.0, Arrangement::Below),
            (500.0, 400.0, Arrangement::Slide),
            (500.0, 200.0, Arrangement::Bare),
            (1200.0, 200.0, Arrangement::Bare),
        ] {
            let room = size(px(width), px(height));
            assert_eq!(Arrangement::of(room), wanted, "{width} x {height}");
        }
    }
}
