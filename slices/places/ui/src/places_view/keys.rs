//! The keys of the sidebar.
//!
//! The list is one stop for Tab, so a long list of drives does not stand
//! between the sidebar and the files. Inside it the arrow keys move.

use gpui_kit::{App, Context, KeyBinding, actions};
use onyx_core::AbsPath;
use onyx_places::Spot;
use onyx_ui::main_key;

use super::render::title;
use super::{Line, PlaceEvent, PlacesView};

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
        MovePinUp,
        MovePinDown,
        RemovePin,
        /// Takes the drive away, so that it can be unplugged.
        EjectDrive,
        /// Pins the chosen folder, or the one on screen, or takes it away again.
        TogglePin,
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
        KeyBinding::new("alt-up", MovePinUp, places),
        KeyBinding::new("alt-down", MovePinDown, places),
        KeyBinding::new("delete", RemovePin, places),
        KeyBinding::new(main_key!("e"), EjectDrive, places),
        KeyBinding::new(main_key!("shift-b"), TogglePin, None),
        KeyBinding::new("escape", LeavePlaces, places),
    ]);
}

impl PlacesView {
    /// The position of the arrow keys.
    pub(super) fn cursor(&self) -> usize {
        // A drive may have been unplugged under the cursor.
        let known = self.cursor.as_ref().and_then(|cursor| {
            let mut spots = self.board.spots();
            spots.position(|spot| Line::of(spot) == *cursor)
        });
        let current = || self.board.around(&self.folder);
        known.or_else(current).unwrap_or(0)
    }

    /// Moves the cursor, at most to either end.
    pub(super) fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(last) = self.board.spots().count().checked_sub(1) else {
            return;
        };
        self.put_cursor(self.cursor().saturating_add_signed(by).min(last), cx);
    }

    fn put_cursor(&mut self, position: usize, cx: &mut Context<Self>) {
        self.cursor = self.board.spots().nth(position).map(Line::of);
        // The titles are elements of the list as well.
        let above = self.board.spots().take(position + 1);
        let mut titles: Vec<_> = above.filter_map(title).collect();
        titles.dedup();
        self.scroll.scroll_to_item(position + titles.len());
        cx.notify();
    }

    /// Goes to the place at the cursor. The trash has no tab of its own.
    pub(super) fn choose(&mut self, event: fn(AbsPath) -> PlaceEvent, cx: &mut Context<Self>) {
        let spot = self.board.spots().nth(self.cursor());
        let dormant = match spot {
            Some(Spot::Trash) => return cx.emit(PlaceEvent::TrashWanted),
            Some(Spot::Dormant(volume)) => volume.clone(),
            Some(spot @ (Spot::Standard(..) | Spot::Pinned(_) | Spot::Drive(_))) => {
                if let Some(folder) = spot.folder() {
                    cx.emit(event(folder.clone()));
                }
                return;
            }
            None => return,
        };
        self.wake(&dormant, event, cx);
    }

    /// The pinned folder at the cursor.
    fn pin_at_cursor(&self) -> Option<AbsPath> {
        match self.board.spots().nth(self.cursor())? {
            Spot::Pinned(folder) => Some(folder.clone()),
            Spot::Standard(..) | Spot::Trash | Spot::Drive(_) | Spot::Dormant(_) => None,
        }
    }

    pub(super) fn shift_pin(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(folder) = self.pin_at_cursor()
            && self.board.pins.shift(&folder, by)
        {
            // It follows the folder, and the list has to follow it.
            self.put_cursor(self.cursor(), cx);
            self.pins_changed(cx);
        }
    }

    pub(super) fn remove_pin(&mut self, cx: &mut Context<Self>) {
        if let Some(folder) = self.pin_at_cursor() {
            let position = self.cursor();
            self.toggle_pin(&folder, cx);
            // On what came into its place, so that the keys go on from here.
            let last = self.board.spots().count().saturating_sub(1);
            self.put_cursor(position.min(last), cx);
        }
    }
}
