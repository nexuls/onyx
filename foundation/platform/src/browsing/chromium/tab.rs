//! [`Tab`]: what the pilot knows about one tab, and what it remembers between messages.

use std::time::Instant;

use serde_json::Value;

use crate::browsing::{Order, Viewport};

/// Enough for a browser that is slow to take a new size, and no endless asking if it never
/// does.
const RETAKES: u8 = 5;

/// What is known about a tab.
#[allow(clippy::struct_excessive_bools, reason = "each is a fact of its own")]
pub(super) struct Tab {
    /// Missing until the browser has made the page.
    pub(super) session: Option<String>,
    /// The name of the page, and of its outermost frame.
    pub(super) page: String,
    /// Came before the page was there.
    pub(super) early: Vec<Order>,
    pub(super) view: Viewport,
    /// How often we may still ask for a picture that has the right size.
    pub(super) retakes: u8,
    pub(super) is_shown: bool,
    pub(super) is_busy: bool,
    pub(super) pointer: (f64, f64),
    /// The last press and how many there were, for double clicks.
    pub(super) pressed: Option<(Instant, (f64, f64), u32)>,
    /// The number and address of each page, and which is shown.
    pub(super) history: (usize, Vec<(i64, String)>),
    /// Where it is, or is about to be.
    pub(super) address: String,
    /// The user has asked for the next page, not the one before.
    pub(super) ours: bool,
    /// A page has opened it, and its first page is not there yet.
    pub(super) may_be_early: bool,
    /// Where the open list is.
    pub(super) list: Option<(String, Value, Vec<i64>)>,
    /// Where files go that the user picks.
    pub(super) chooser: Option<Value>,
    pub(super) clipboard: String,
    /// Our own world beside the scripts of the page.
    pub(super) context: Option<Value>,
}

impl Tab {
    pub(super) fn new(view: Viewport) -> Self {
        Self {
            session: None,
            page: String::new(),
            early: Vec::new(),
            view,
            retakes: RETAKES,
            is_shown: true,
            is_busy: false,
            pointer: (0.0, 0.0),
            pressed: None,
            history: (0, Vec::new()),
            address: String::new(),
            ours: false,
            may_be_early: false,
            list: None,
            chooser: None,
            clipboard: String::new(),
            context: None,
        }
    }

    /// How many pixels a picture of it has.
    pub(super) fn pixels(&self) -> (f64, f64) {
        let side = |length: u32| (f64::from(length.max(1)) * self.view.scale).round();
        (side(self.view.width), side(self.view.height))
    }

    /// Gives it another size.
    pub(super) fn resize(&mut self, view: Viewport) {
        (self.view, self.retakes) = (view, RETAKES);
    }

    /// Whether a picture is from before the last change of the size, and another one is
    /// needed. A page that stands still sends none by itself.
    pub(super) fn needs_retake(&mut self, (width, height): (f64, f64)) -> bool {
        let wanted = self.pixels();
        let fits = (wanted.0 - width).abs() < 2.0 && (wanted.1 - height).abs() < 2.0;
        let again = !fits && self.retakes > 0;
        if again {
            self.retakes -= 1;
        }
        again
    }
}
