//! The keys of the sidebar.
//!
//! The list is one stop for Tab, so a long list of drives does not stand
//! between the sidebar and the files. Inside it the arrow keys move.

use gpui_kit::{App, Context, KeyBinding, actions};
use onyx_core::AbsPath;
use onyx_ui::main_key;

use super::{PlaceEvent, PlacesView};

/// Set on the list of places.
pub(super) const CONTEXT: &str = "Places";

actions!(
    places,
    [
        PreviousPlace,
        NextPlace,
        FirstPlace,
        LastPlace,
        OpenPlace,
        OpenPlaceInNewTab,
        LeavePlaces
    ]
);

/// Binds the keys. Call once at the start.
pub fn init(cx: &mut App) {
    let places = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", PreviousPlace, places),
        KeyBinding::new("down", NextPlace, places),
        KeyBinding::new("home", FirstPlace, places),
        KeyBinding::new("end", LastPlace, places),
        KeyBinding::new("enter", OpenPlace, places),
        KeyBinding::new("space", OpenPlace, places),
        KeyBinding::new(main_key!("enter"), OpenPlaceInNewTab, places),
        KeyBinding::new("escape", LeavePlaces, places),
    ]);
}

impl PlacesView {
    /// The place the arrow keys are on.
    pub(super) fn cursor(&self) -> Option<&AbsPath> {
        // A drive may have been unplugged under the cursor.
        let known = self.places.iter().find(|place| {
            let cursor = self.cursor.as_ref();
            cursor == Some(*place)
        });
        known
            .or_else(|| self.places.around(&self.folder))
            .or_else(|| self.places.iter().next())
    }

    /// Moves the cursor, at most to either end.
    pub(super) fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let cursor = self.cursor();
        let position = self.places.iter().position(|place| Some(place) == cursor);
        let (Some(position), Some(last)) = (position, self.places.iter().count().checked_sub(1))
        else {
            return;
        };
        let position = position.saturating_add_signed(by).min(last);
        self.cursor = self.places.iter().nth(position).cloned();
        // The title above the drives is an element of the list as well.
        let titles = usize::from(position >= self.places.folders.len());
        self.scroll.scroll_to_item(position + titles);
        cx.notify();
    }

    pub(super) fn choose(&self, event: fn(AbsPath) -> PlaceEvent, cx: &mut Context<Self>) {
        if let Some(place) = self.cursor() {
            cx.emit(event(place.clone()));
        }
    }
}
