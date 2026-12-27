//! Shows in the folders how far films were seen (PLY-08).
//!
//! The `player` slice knows where films were left, and the views of folders draw a bar.
//! Neither knows the other.

use std::rc::Rc;

use gpui_kit::{App, Entity};
use onyx_browse_ui::{Begun, BrowseView};
use onyx_player_ui::SeenFilms;

/// Keeps the marks of a view current, for as long as there is the view.
pub(crate) fn follow(view: &Entity<BrowseView>, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.set_begun(begun(cx), cx);
        cx.observe_global::<SeenFilms>(|view, cx| view.set_begun(begun(cx), cx))
            .detach();
    });
}

fn begun(cx: &App) -> Begun {
    let films = cx.try_global::<SeenFilms>();
    let parts = films.into_iter().flat_map(|films| films.0.parts());
    Rc::new(parts.map(|(path, seen)| (path.clone(), seen)).collect())
}
