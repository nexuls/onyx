//! Moves the toolbox by its handle: it follows the pointer, and glides to the nearest place
//! once it is let go.

use gpui_kit::{Context, DragMoveEvent, MouseDownEvent, Pixels, Point, Size, Window, point};
use onyx_preview::Dock;
use onyx_ui::Glide;
use onyx_ui::tokens::{motion, space};

use super::floating::Floating;
use super::window::ShowWindow;

/// The handle is dragged.
pub(super) struct Grip;

/// Whether the toolbox is where it belongs.
#[derive(Default)]
pub(super) enum Pull {
    #[default]
    Resting,
    /// The hand has it. This is where its corner goes.
    Held(Point<Pixels>),
    /// It was let go, and is on its way from so far away.
    Gliding {
        from: Point<Pixels>,
        /// What is left of the way, from 1 to 0.
        left: Glide<f32>,
    },
}

impl Pull {
    pub(super) const fn is_held(&self) -> bool {
        matches!(self, Self::Held(_))
    }
}

impl ShowWindow {
    /// Notes where on the toolbox the hand is, which stays under it.
    pub(super) fn grab_toolbox(&mut self, event: &MouseDownEvent) {
        self.floating.hold = event.position - self.floating.tools.origin;
    }

    pub(super) fn pull_toolbox(
        &mut self,
        event: &DragMoveEvent<Grip>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let floating = &mut self.floating;
        // Never out of the window, where nobody could take it again.
        let (stage, size) = (floating.stage, floating.tools.size);
        let to = event.event.position - floating.hold;
        let last = stage.bottom_right() - point(size.width, size.height);
        let to = to.min(&last).max(&stage.origin);
        floating.pull = Pull::Held(to);
        floating.show();
        cx.notify();
    }

    /// How far the toolbox is from its place now. Call it in every frame.
    pub(super) fn pulled_by(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Point<Pixels> {
        let dock = self.talk.read(cx).desk.dock;
        match &self.floating.pull {
            Pull::Resting => Point::default(),
            Pull::Held(to) if cx.has_active_drag() => *to - self.floating.rest_of_tools(dock),
            Pull::Held(to) => {
                let to = *to;
                let dock = self.floating.nearest(to);
                self.talk
                    .update(cx, |talk, cx| talk.arrange(|desk| desk.dock = dock, cx));
                let from = to - self.floating.rest_of_tools(dock);
                let left = Glide::from(1.0, window, cx);
                left.to(0.0, motion::normal(), window, cx);
                self.floating.pull = Pull::Gliding { from, left };
                self.floating.settle(cx);
                from
            }
            Pull::Gliding { from, left } => {
                let (from, left) = (*from, left.to(0.0, motion::normal(), window, cx));
                if left <= 0.0 {
                    self.floating.pull = Pull::Resting;
                }
                from * left
            }
        }
    }
}

impl Floating {
    /// The upper left corner of the tools when they are at rest.
    pub(super) fn rest_of_tools(&self, dock: Dock) -> Point<Pixels> {
        self.corner(dock, self.tools.size)
    }

    /// The same for something of this size.
    pub(super) fn corner(&self, dock: Dock, size: Size<Pixels>) -> Point<Pixels> {
        let room = self.stage.inset(space::MEDIUM);
        let free = room.size - size;
        let across = match dock {
            Dock::TopLeft | Dock::BottomLeft => 0.0,
            Dock::Top | Dock::Bottom => 0.5,
            Dock::TopRight | Dock::BottomRight => 1.0,
        };
        let down = if dock.is_above() { 0.0 } else { 1.0 };
        room.origin + point(free.width * across, free.height * down)
    }

    /// The place that is nearest to this corner of the tools.
    fn nearest(&self, corner: Point<Pixels>) -> Dock {
        let (first, last) = (
            self.rest_of_tools(Dock::TopLeft),
            self.rest_of_tools(Dock::BottomRight),
        );
        let part = |at: Pixels, first: Pixels, last: Pixels| {
            if last > first {
                (at - first) / (last - first)
            } else {
                // No room to choose from.
                0.0
            }
        };
        Dock::nearest(
            part(corner.x, first.x, last.x),
            part(corner.y, first.y, last.y),
        )
    }
}
