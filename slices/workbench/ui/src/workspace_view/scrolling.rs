//! What a strip shows of its tabs when they need more room than it has.
//!
//! Tabs keep a width at which their titles can be read. Beyond that the strip scrolls, and
//! the tab on screen is brought into sight when another one takes its place.

use std::ops::Range;

use gpui_kit::{App, Bounds, Context, EntityId, Pixels, ScrollDelta, ScrollEvent, Window, px};
use onyx_ui::Glide;
use onyx_ui::tokens::motion;
use onyx_workbench::{Landing, PaneId};

use super::strip::PLUS;
use super::{Content, WorkspaceView};

/// What is seen of the neighbour, so that there is no doubt that it goes on.
const PEEK: Pixels = px(24.0);
/// One line of a wheel with steps.
const LINE: Pixels = px(40.0);
/// A dragged tab this near to an end scrolls.
const EDGE: Pixels = px(28.0);
/// How far in each frame.
const PULL: Pixels = px(7.0);

/// How far a strip is scrolled.
pub(super) struct Scroll {
    glide: Glide<Pixels>,
    wanted: Pixels,
    /// What was drawn last.
    now: Pixels,
    most: Pixels,
    /// Follows the hand, without a movement of its own.
    at_once: bool,
    seen: Option<Seen>,
}

/// What decides whether a tab has to be brought into sight.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Seen {
    pub(super) current: EntityId,
    pub(super) position: usize,
    pub(super) count: usize,
    pub(super) room: Pixels,
}

impl Seen {
    /// A tab that is closed or opened elsewhere moves the current one, but is no reason to
    /// go there.
    fn asks_to_look(self, before: Option<Self>) -> bool {
        before.is_none_or(|before| {
            let moved = self.position != before.position && self.count == before.count;
            self.current != before.current || self.room != before.room || moved
        })
    }
}

impl Scroll {
    pub(super) fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            glide: Glide::from(px(0.0), window, cx),
            wanted: px(0.0),
            now: px(0.0),
            most: px(0.0),
            at_once: true,
            seen: None,
        }
    }

    /// How far it is for this frame. `length` is that of all tabs, and `tab` is where the one
    /// on screen is among them.
    pub(super) fn advance(
        &mut self,
        length: Pixels,
        tab: Range<Pixels>,
        seen: Seen,
        window: &mut Window,
        cx: &mut App,
    ) -> Pixels {
        self.most = (length - seen.room).max(px(0.0));
        if seen.asks_to_look(self.seen) {
            // As the first thing on screen it is simply there.
            self.at_once = self.seen.is_none_or(|before| before.room != seen.room);
            let least = tab.end + PEEK - seen.room;
            self.wanted = self.wanted.max(least).min((tab.start - PEEK).max(px(0.0)));
        }
        self.seen = Some(seen);
        self.wanted = self.wanted.clamp(px(0.0), self.most);
        let speed = if self.at_once {
            motion::none()
        } else {
            motion::normal()
        };
        self.now = self.glide.to(self.wanted, speed, window, cx);
        self.now
    }

    /// How much is hidden before the start and after the end.
    pub(super) fn beyond(&self) -> (Pixels, Pixels) {
        (self.now, self.most - self.now)
    }

    /// Whether that made a difference.
    fn by(&mut self, way: Pixels, at_once: bool) -> bool {
        let wanted = (self.wanted + way).clamp(px(0.0), self.most);
        let moves = wanted != self.wanted;
        self.wanted = wanted;
        self.at_once = at_once;
        moves
    }
}

impl<V: Content> WorkspaceView<V> {
    /// How far the strip of a pane is scrolled on screen.
    pub(super) fn scrolled(&self, pane: PaneId) -> Pixels {
        let motion = self.strip_motion.get(&pane);
        motion.map_or(px(0.0), |motion| motion.scroll.now)
    }

    /// Both directions of a wheel count, as most have only one.
    pub(super) fn turn_wheel(&mut self, pane: PaneId, event: &ScrollEvent, cx: &mut Context<Self>) {
        let Some(motion) = self.strip_motion.get_mut(&pane) else {
            return;
        };
        let way = event.delta.pixel_delta(LINE);
        let way = if way.x.abs() > way.y.abs() {
            way.x
        } else {
            way.y
        };
        let smooth = matches!(event.delta, ScrollDelta::Pixels(_));
        if motion.scroll.by(-way, smooth) {
            cx.notify();
        }
    }

    /// Goes on while a tab is held at an end of the strip.
    pub(super) fn pull_strip(
        &mut self,
        pane: PaneId,
        strip: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = &self.drag else {
            return;
        };
        if !matches!(drag.landing, Some(Landing::Strip { pane: over, .. }) if over == pane) {
            return;
        }
        let way = if drag.pointer.x < strip.left() + EDGE {
            -PULL
        } else if drag.pointer.x > strip.right() - PLUS - EDGE {
            PULL
        } else {
            return;
        };
        let motion = self.strip_motion.get_mut(&pane);
        if motion.is_some_and(|motion| motion.scroll.by(way, true)) {
            let landing = self.landing();
            if let Some(drag) = &mut self.drag {
                drag.landing = landing;
            }
            let this = cx.entity().downgrade();
            window.on_next_frame(move |_, cx| {
                // Fails only while the window closes.
                let _ = this.update(cx, |_, cx| cx.notify());
            });
        }
    }
}
