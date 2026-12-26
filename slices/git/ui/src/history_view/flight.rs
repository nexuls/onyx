//! How the card moves from one commit to the next: it slides to its new place and gets
//! the height of what it shows now, while the old words fade out and the new ones in.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{App, Pixels, Window, px};
use onyx_git::CommitId;
use onyx_ui::Glide;
use onyx_ui::tokens::motion;

/// One card on its way, from when it opens until it closes.
pub(super) struct Flight {
    /// Whose words fade in.
    of: CommitId,
    words: Glide<f32>,
    /// How high the words are. Drawing finds that out.
    pub(super) measured: Rc<Cell<Pixels>>,
    /// Nothing before the first height is known.
    frame: Option<Frame>,
}

struct Frame {
    top: Glide<f32>,
    height: Glide<f32>,
    seen: Glide<f32>,
}

/// The card in this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placed {
    pub(super) top: Pixels,
    pub(super) height: Pixels,
    pub(super) seen: f32,
    /// How far the words have changed, from 0 to 1.
    pub(super) words: f32,
}

impl Flight {
    pub(super) fn new(of: CommitId, window: &mut Window, cx: &mut App) -> Self {
        Self {
            of,
            words: Glide::from(1.0, window, cx),
            measured: Rc::default(),
            frame: None,
        }
    }

    /// Goes on by one frame, on the way to a commit whose row is at `top`. `None` while
    /// nobody knows how high the card is.
    pub(super) fn step(
        &mut self,
        to: &CommitId,
        top: Pixels,
        margin: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Placed> {
        if self.of != *to {
            self.of = to.clone();
            self.words = Glide::from(0.0, window, cx);
        }
        let height = self.measured.get();
        if height <= px(0.0) {
            return None;
        }
        // It stays in the window with all of its height.
        let lowest = window.viewport_size().height - height - margin;
        let (top, height) = (f32::from(top.min(lowest).max(margin)), f32::from(height));
        let frame = self.frame.get_or_insert_with(|| Frame {
            top: Glide::from(top, window, cx),
            height: Glide::from(height, window, cx),
            seen: Glide::from(0.0, window, cx),
        });
        Some(Placed {
            top: px(frame.top.to(top, motion::normal(), window, cx)),
            height: px(frame.height.to(height, motion::normal(), window, cx)),
            seen: frame.seen.to(1.0, motion::fast(), window, cx),
            words: self.words.to(1.0, motion::normal(), window, cx),
        })
    }
}
