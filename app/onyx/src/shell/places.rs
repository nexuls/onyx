//! Connects the places in the sidebar with the files.

use gpui_kit::{Context, Entity, Focusable as _, Window};
use onyx_places_ui::{PlaceEvent, PlacesView};
use onyx_transfer::Request;

use super::Shell;

impl Shell {
    pub(super) fn on_place_event(
        &mut self,
        _: &Entity<PlacesView>,
        event: &PlaceEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PlaceEvent::Chosen(folder) => self.with_files(window, cx, |files, window, cx| {
                files.go_to(folder.clone(), window, cx);
            }),
            PlaceEvent::NewTabWanted(folder) => self.with_files(window, cx, |files, window, cx| {
                files.open_behind(folder.clone(), window, cx);
            }),
            PlaceEvent::Left => {
                self.with_files(window, cx, |files, window, cx| files.focus(window, cx));
            }
            PlaceEvent::FilesDropped { files, into } => self.drop_files(files, into, cx),
            PlaceEvent::FilesThrownAway(files) => {
                let request = Request::Trash(files.items.clone());
                self.transfers
                    .update(cx, |model, cx| model.run(request, cx));
            }
            PlaceEvent::TrashWanted => self.open_trash(window, cx),
            PlaceEvent::PassphraseWanted(volume) => {
                let title = format!("“{}” is locked", volume.name);
                self.transfers.update(cx, |model, cx| {
                    model.report(title, "Onyx cannot unlock drives yet.", cx);
                });
            }
            PlaceEvent::DriveLeft(folders) => {
                if let Some(home) = self.home.clone() {
                    self.files
                        .update(cx, |files, cx| files.leave(folders, &home, cx));
                }
            }
            PlaceEvent::DriveRefused { title, reason } => {
                let (title, reason) = (title.clone(), reason.clone());
                self.transfers
                    .update(cx, |model, cx| model.report(title, reason, cx));
            }
            PlaceEvent::PinsChanged(pins) => {
                let pins = pins.clone();
                self.memory
                    .update(cx, |memory, cx| memory.remember_pins(pins, cx));
            }
        }
    }

    pub(crate) fn focus_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.questions.read(cx).asks() {
            return;
        }
        self.close_dialog(window, cx);
        if !self.sidebar.is_open() {
            self.toggle_sidebar(cx);
        }
        let inside = match &self.geode {
            Some(geode) => self.focus_of(geode, cx),
            None => self.places.focus_handle(cx),
        };
        window.focus(&inside, cx);
    }
}
