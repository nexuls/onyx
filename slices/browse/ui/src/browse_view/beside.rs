//! Room for something of the app beside the files, below the path (PRV-01).
//!
//! The app decides what is there and how wide. This view only gives up the room, at once
//! and not little by little, so that the files are arranged a single time while something
//! slides in.

use gpui_kit::prelude::*;
use gpui_kit::{AnyView, Context, Div, IntoElement, Pixels, canvas, div, px};

use super::BrowseView;
use crate::BrowseEvent;

/// What lies beside the files.
pub(super) struct Beside {
    view: AnyView,
    /// Taken from the files, at the right.
    room: Pixels,
}

impl BrowseView {
    /// Lays a view over the right side of the files. It has the width that it gives
    /// itself, and covers them unless it gets [room](Self::set_room).
    pub fn set_beside(&mut self, view: AnyView, cx: &mut Context<Self>) {
        let room = px(0.0);
        self.beside = Some(Beside { view, room });
        cx.notify();
    }

    /// Keeps the files out of this much at the right.
    pub fn set_room(&mut self, room: Pixels, cx: &mut Context<Self>) {
        let Some(before) = self.room().filter(|before| *before != room) else {
            return;
        };
        // The next layout would find out as well, but only after it has drawn a frame
        // with the old number of tiles.
        let width = self.width + before - room;
        if let Some(beside) = &mut self.beside {
            beside.room = room;
        }
        self.made_room = true;
        self.set_width(width, cx);
        cx.notify();
    }

    /// `None` if nothing can be there.
    fn room(&self) -> Option<Pixels> {
        self.beside.as_ref().map(|beside| beside.room)
    }

    /// Whether the files share their place at the moment.
    #[must_use]
    pub fn shares_room(&self) -> bool {
        self.room().is_some_and(|room| room > px(0.0))
    }

    /// The width that the files share with what is beside them, at the last layout.
    #[must_use]
    pub const fn whole_width(&self) -> Pixels {
        self.whole_width
    }

    /// Puts the files and what is beside them next to each other.
    pub(super) fn with_beside(&self, files: impl IntoElement, cx: &Context<Self>) -> Div {
        let this = cx.entity();
        let measure = canvas(
            move |bounds, _, cx| {
                this.update(cx, |view, cx| {
                    if view.whole_width != bounds.size.width {
                        view.whole_width = bounds.size.width;
                        // Heard after this frame, so the answer comes with the next one.
                        cx.emit(BrowseEvent::Resized);
                    }
                });
            },
            |_, (), _, _| {},
        );
        let beside = self.beside.as_ref().map(|beside| {
            let place = div().absolute().top_0().bottom_0().right_0();
            // It may have come between two clicks, right below the pointer.
            let place = place.capture_any_mouse_down(cx.listener(|view, event, _, cx| {
                if view.finish_clicks(event, cx) {
                    cx.stop_propagation();
                }
            }));
            place.child(beside.view.clone())
        });
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .child(measure.absolute().top_0().left_0().w_full().h_0())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .mr(self.room().unwrap_or_default())
                    .flex()
                    .flex_col()
                    .child(files),
            )
            .children(beside)
    }
}
