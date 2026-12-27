//! The small player: a film that goes on in a card over the window while the user does
//! something else (PLY-06).
//!
//! Its tab stays where it is, and is what keeps the film. So closing that ends it, and there
//! is always a way back.

use gpui_kit::prelude::*;
use gpui_kit::{
    Bounds, Context, DragMoveEvent, Empty, Entity, Pixels, Point, Size, WeakEntity, Window, point,
    px,
};
use onyx_player_ui::{Extent, PlayerView};

use super::Shell;
use super::dialog::Content;

mod card;

/// So near it comes to the edges of the window.
const EDGE: Pixels = px(4.0);

#[derive(Default)]
pub(super) struct Small {
    /// Its tab keeps it, and lets it go when it closes.
    film: Option<WeakEntity<PlayerView>>,
    /// Where the user has put it, until Onyx is closed: parts of the way from the upper left
    /// corner of the window to the lower right, so that it stays in a smaller window.
    place: Option<Point<f32>>,
    /// Where it was drawn last.
    area: Bounds<Pixels>,
    /// Where on the card the hand took hold.
    hold: Point<Pixels>,
}

impl Small {
    fn film(&self) -> Option<Entity<PlayerView>> {
        self.film.as_ref()?.upgrade()
    }

    pub(super) fn is(&self, film: &Entity<PlayerView>) -> bool {
        self.film().as_ref() == Some(film)
    }
}

/// The card is pulled by its title.
struct Pulled;

impl Render for Pulled {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl Shell {
    /// Lets a film go on in the corner, in place of the one that is there.
    pub(super) fn make_small(
        &mut self,
        film: &Entity<PlayerView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leave_stage(window, cx);
        if !self.house_film(film, window, cx) {
            return;
        }
        if let Some(before) = self.small.film().filter(|before| before != film) {
            before.update(cx, |before, cx| {
                before.pause(cx);
                before.set_extent(Extent::Inside, cx);
            });
        }
        self.small.film = Some(film.downgrade());
        film.update(cx, |film, cx| film.set_extent(Extent::Small, cx));
        cx.notify();
    }

    /// Finds the tab that the film belongs to, or gives it one.
    fn house_film(
        &mut self,
        film: &Entity<PlayerView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let on_card = match self.content() {
            Some(Content::QuickPreview(_, reader)) => Some(reader.clone()),
            _ => None,
        };
        if let Some(reader) = on_card.filter(|reader| reader.read(cx).film() == Some(film)) {
            let taken = reader.update(cx, |reader, cx| reader.take_film(window, cx));
            self.close_dialog(window, cx);
            if let Some(film) = taken {
                self.files
                    .update(cx, |files, cx| files.receive_film(film, window, cx));
            }
            return true;
        }
        let mut all = self.all_files().into_iter();
        all.any(|files| files.update(cx, |files, cx| files.house_film(film, window, cx)))
    }

    /// Shows the film in its tab again.
    pub(super) fn bring_back(
        &mut self,
        film: &Entity<PlayerView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.small.is(film) {
            return;
        }
        self.small.film = None;
        film.update(cx, |film, cx| film.set_extent(Extent::Inside, cx));
        let mut all = self.all_files().into_iter();
        if let Some(tab) = all.find_map(|files| files.read(cx).tab_of(film, cx)) {
            self.close_dialog(window, cx);
            self.show_tab(&tab, window, cx);
            film.update(cx, |film, cx| film.focus(window, cx));
        }
        cx.notify();
    }

    /// Ends the film, and closes its tab.
    fn close_small(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(film) = self.small.film() else {
            return;
        };
        self.small.film = None;
        film.update(cx, |film, cx| {
            film.pause(cx);
            film.set_extent(Extent::Inside, cx);
        });
        for files in self.all_files() {
            files.update(cx, |files, cx| files.close_film(&film, window, cx));
        }
        self.focus_top(window, cx);
        cx.notify();
    }

    /// Lets the card follow the pointer that pulls it.
    pub(super) fn follow_small<E: InteractiveElement>(frame: E, cx: &mut Context<Self>) -> E {
        frame.on_drag_move(cx.listener(|shell, event: &DragMoveEvent<Pulled>, _, cx| {
            let small = &mut shell.small;
            let corner = event.event.position - small.hold;
            small.place = Some(part_of(corner, small.area.size, event.bounds.size));
            cx.notify();
        }))
    }
}

/// The corner of the card as parts of the way that it can go in the window.
fn part_of(corner: Point<Pixels>, card: Size<Pixels>, window: Size<Pixels>) -> Point<f32> {
    let part = |at: Pixels, free: Pixels| {
        if free > EDGE * 2.0 {
            ((at - EDGE) / (free - EDGE * 2.0)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let free = window - card;
    point(part(corner.x, free.width), part(corner.y, free.height))
}

/// The way back from [`part_of`].
fn corner_at(part: Point<f32>, card: Size<Pixels>, window: Size<Pixels>) -> Point<Pixels> {
    let free = window - card;
    let at = |part: f32, free: Pixels| EDGE + (free - EDGE * 2.0).max(px(0.0)) * part;
    point(at(part.x, free.width), at(part.y, free.height))
}
