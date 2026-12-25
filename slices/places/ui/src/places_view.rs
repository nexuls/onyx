//! [`PlacesView`]: the list of places, with the current one marked.

use std::ops::ControlFlow;

use gpui_kit::{App, Context, EventEmitter, FocusHandle, Focusable, ScrollHandle, Task};
use onyx_core::AbsPath;
use onyx_places::{Board, Pins, Places, Spot};
use onyx_ui::FileDrop;

pub use self::keys::{TogglePin, init};
pub use self::shortcuts::shortcuts;

mod drive;
mod keys;
mod place;
mod render;
mod shortcuts;

/// The sidebar of a window.
pub struct PlacesView {
    board: Board,
    /// The folder on screen.
    folder: AbsPath,
    /// Where the arrow keys are. `None` means on the current place.
    cursor: Option<Line>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    #[allow(dead_code, reason = "kept because dropping it ends the task")]
    updates: Task<()>,
}

/// The user picked a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceEvent {
    /// Go there.
    Chosen(AbsPath),
    /// Go there in a new tab.
    NewTabWanted(AbsPath),
    /// Show the trash.
    TrashWanted,
    /// Files were dropped on the trash.
    FilesThrownAway(FileDrop),
    /// The user pinned, moved or removed folders.
    PinsChanged(Pins),
    /// Files were dropped on a place.
    FilesDropped {
        /// What was dropped.
        files: FileDrop,
        /// The folder that takes them.
        into: AbsPath,
    },
    /// Back to the files, with nothing chosen.
    Left,
}

/// Finds a line of the sidebar again after the others have changed.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Line {
    Standard(AbsPath),
    Trash,
    Pinned(AbsPath),
    Drive(AbsPath),
}

impl Line {
    fn of(spot: Spot<'_>) -> Self {
        match spot {
            Spot::Standard(_, folder) => Self::Standard(folder.clone()),
            Spot::Trash => Self::Trash,
            Spot::Pinned(folder) => Self::Pinned(folder.clone()),
            Spot::Drive(volume) => Self::Drive(volume.folder.clone()),
        }
    }
}

impl EventEmitter<PlaceEvent> for PlacesView {}

impl Focusable for PlacesView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PlacesView {
    /// A sidebar without places, until some are shown or followed. `trash` says
    /// whether there is one to look into.
    #[must_use]
    pub fn new(folder: AbsPath, pins: Pins, trash: bool, cx: &App) -> Self {
        Self {
            board: Board {
                places: Places::default(),
                pins,
                trash,
            },
            folder,
            cursor: None,
            // One stop for all places. The arrow keys move between them.
            focus: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            updates: Task::ready(()),
        }
    }

    /// Lists the places of this computer from now on.
    pub fn follow(&mut self, cx: &mut Context<Self>) {
        let (sender, places) = async_channel::bounded(1);
        let followed = onyx_places::follow(move |places| match sender.force_send(places) {
            Ok(_) => ControlFlow::Continue(()),
            // The window is gone.
            Err(_) => ControlFlow::Break(()),
        });
        if let Err(error) = followed {
            log::error!("the sidebar stays empty: {error}");
        }
        self.updates = cx.spawn(async move |view, cx| {
            while let Ok(places) = places.recv().await {
                if view.update(cx, |view, cx| view.show(places, cx)).is_err() {
                    return;
                }
            }
        });
    }

    /// Lists these places.
    pub fn show(&mut self, places: Places, cx: &mut Context<Self>) {
        self.board.places = places;
        cx.notify();
    }

    /// The pinned folders.
    #[must_use]
    pub const fn pins(&self) -> &Pins {
        &self.board.pins
    }

    /// Pins a folder, or takes it away if it is pinned.
    pub fn toggle_pin(&mut self, folder: &AbsPath, cx: &mut Context<Self>) {
        self.board.pins.toggle(folder);
        self.pins_changed(cx);
    }

    fn pins_changed(&self, cx: &mut Context<Self>) {
        cx.emit(PlaceEvent::PinsChanged(self.board.pins.clone()));
        cx.notify();
    }

    /// Marks the place around the folder on screen.
    pub fn set_folder(&mut self, folder: &AbsPath, cx: &mut Context<Self>) {
        if self.folder != *folder {
            self.folder = folder.clone();
            self.cursor = None;
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests;
