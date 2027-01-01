//! [`PickerWindow`]: the places, the files and the bar that answers, in a small window.

use std::sync::Arc;

use gpui_kit::component::TitleBar;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Bounds, Context, Entity, Focusable as _, Result, SharedString,
    Subscription, Task, TitlebarOptions, Window, WindowBounds, WindowOptions, px, size,
};
use onyx_appearance_ui::AppearanceModel;
use onyx_browse::Kinds;
use onyx_browse_ui::{BrowseEvent, BrowseView, Picking};
use onyx_core::{AbsPath, NonEmpty};
use onyx_picker::{Asked, Count, FileFilter, KnownTypes, Question, Sieve, Wanted};
use onyx_picker_ui::{Pick, PickerBar, PickerEvent};
use onyx_places_ui::{PlaceEvent, PlacesView};

use super::Beginning;
use crate::thumbnails;

mod beside;
mod page;
mod peeking;
mod render;

use self::beside::Beside;
use self::peeking::Peek;

/// Nothing in a dialog changes a file.
const CHANGE_IT_IN_ONYX: &str = "Open this file in Onyx to change it.";

/// Opens a dialog for this question.
pub(super) fn open(
    asked: Asked,
    beginning: Beginning,
    appearance: Entity<AppearanceModel>,
    cx: &mut App,
) -> Task<Result<(AnyWindowHandle, Entity<PickerWindow>)>> {
    let wanted = size(px(900.0), px(600.0));
    let bounds = Bounds::centered(None, wanted, cx);
    let title = title(&asked.question);
    let usual = TitleBar::window_options();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(520.0), px(360.0))),
        // Not that of Onyx, so that a rule of the user can let it float.
        app_id: Some("onyx.picker".into()),
        titlebar: Some(TitlebarOptions {
            title: Some(title),
            ..usual.titlebar.unwrap_or_default()
        }),
        ..usual
    };
    gpui_kit::open_window(options, cx, move |window, cx| {
        appearance.update(cx, |model, cx| model.follow(window, cx));
        cx.new(|cx| {
            let picker = PickerWindow::new(asked, beginning, window, cx);
            picker.places.update(cx, PlacesView::follow);
            picker
        })
    })
}

/// The root view of a dialog.
pub(crate) struct PickerWindow {
    title: SharedString,
    /// Taken by the answer. Without one, closing the window says that nothing was chosen.
    asked: Option<Asked>,
    pub(super) places: Entity<PlacesView>,
    files: Entity<BrowseView>,
    bar: Entity<PickerBar>,
    filters: Vec<FileFilter>,
    types: Arc<KnownTypes>,
    beside: Entity<Beside>,
    /// The quick preview, while it is open.
    peek: Option<Peek>,
    #[allow(dead_code, reason = "kept because dropping it ends the task")]
    unasked: Task<()>,
    _subscriptions: [Subscription; 5],
}

impl PickerWindow {
    pub(crate) fn new(
        asked: Asked,
        beginning: Beginning,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Beginning {
            folder,
            home,
            view,
            pins,
            drives,
            types,
        } = beginning;
        let question = asked.question.clone();
        let places = cx.new(|cx| {
            // Whatever is in the trash cannot be opened.
            PlacesView::new(folder.clone(), pins, false, drives, cx)
        });
        let files = cx.new(|cx| BrowseView::new(folder.clone(), home, view, window, cx));
        files.update(cx, |files, cx| {
            files.pick(picking(&question.wanted), cx);
            files.set_pictures(thumbnails::source(cx), cx);
        });
        let beside = cx.new(|cx| Beside::new(files.clone(), cx));
        let (filters, filter) = (question.filters.clone(), question.filter);
        let title = title(&question);
        let bar = cx.new(|cx| PickerBar::new(question, folder, window, cx));
        if !bar.update(cx, |bar, cx| bar.focus_name(window, cx)) {
            window.focus(&files.focus_handle(cx), cx);
        }
        let closed = asked.closed();
        let unasked = cx.spawn_in(window, async move |_, cx| {
            // Nothing is ever sent, it only ends.
            let _ = closed.recv().await;
            let _ = cx.update(|window, _| window.remove_window());
        });
        let picker = Self {
            title,
            asked: Some(asked),
            _subscriptions: [
                cx.subscribe_in(&places, window, Self::on_place_event),
                cx.subscribe_in(&files, window, Self::on_browse_event),
                cx.subscribe_in(&bar, window, Self::on_picker_event),
                cx.subscribe(&beside, |picker, _, _, cx| {
                    picker.tell(CHANGE_IT_IN_ONYX, cx);
                }),
                // Whatever had the keys may be gone, such as a button of a question.
                cx.on_focus_lost(window, |picker, window, cx| picker.focus_front(window, cx)),
            ],
            places,
            files,
            bar,
            filters,
            types,
            beside,
            peek: None,
            unasked,
        };
        picker.show_filter(filter, cx);
        picker
    }

    /// Whether the folder was read, for pictures.
    #[cfg(test)]
    pub(super) fn is_settled(&self, cx: &App) -> bool {
        self.files.read(cx).is_settled()
    }

    fn focus_files(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.files.focus_handle(cx), cx);
    }

    fn tell(&self, problem: &str, cx: &mut Context<Self>) {
        self.bar.update(cx, |bar, cx| bar.refuse(problem, cx));
    }

    fn go_to(&self, folder: AbsPath, cx: &mut Context<Self>) {
        self.files.update(cx, |files, cx| files.go_to(folder, cx));
    }

    /// Shows only what the program can open.
    fn show_filter(&self, position: usize, cx: &mut Context<Self>) {
        let Some(filter) = self.filters.get(position) else {
            return;
        };
        let sieve = Sieve::new(filter, Arc::clone(&self.types));
        let kinds = Kinds::only(move |name| sieve.accepts(name));
        self.files
            .update(cx, |files, cx| files.show_only(kinds, cx));
    }

    fn on_place_event(
        &mut self,
        _: &Entity<PlacesView>,
        event: &PlaceEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PlaceEvent::Chosen(folder) | PlaceEvent::NewTabWanted(folder) => {
                self.go_to(folder.clone(), cx);
                self.focus_files(window, cx);
            }
            PlaceEvent::Left => self.focus_files(window, cx),
            PlaceEvent::PassphraseWanted(_) => self.tell("Unlock this drive in Onyx first.", cx),
            PlaceEvent::DriveRefused { title, reason } => {
                self.tell(&format!("{title}: {reason}"), cx);
            }
            // Files cannot be moved here, and pins are kept by Onyx.
            PlaceEvent::TrashWanted
            | PlaceEvent::FilesThrownAway(_)
            | PlaceEvent::PinsChanged(_)
            | PlaceEvent::FilesDropped { .. }
            | PlaceEvent::DriveLeaving(_)
            | PlaceEvent::DriveLeft(_) => {}
        }
    }

    fn on_browse_event(
        &mut self,
        files: &Entity<BrowseView>,
        event: &BrowseEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            BrowseEvent::FolderChanged => {
                let folder = files.read(cx).folder().clone();
                self.places
                    .update(cx, |places, cx| places.set_folder(&folder, cx));
                self.bar.update(cx, |bar, cx| bar.set_folder(folder, cx));
                self.stop_peeking(window, cx);
            }
            BrowseEvent::Chosen(_) | BrowseEvent::FilesChanged => {
                self.note_picks(window, cx);
                self.peek_again(window, cx);
            }
            BrowseEvent::FileOpened(_) => {
                self.note_picks(window, cx);
                self.bar.update(cx, |bar, cx| bar.accept(window, cx));
            }
            BrowseEvent::LookWanted => self.peek(window, cx),
            BrowseEvent::NewTabWanted(folder) => self.go_to(folder.clone(), cx),
            // There is nothing else to do with files here, and how they are shown is for
            // this once.
            BrowseEvent::FileOpenedBehind(_)
            | BrowseEvent::Resized
            | BrowseEvent::Refreshed
            | BrowseEvent::SettingsChanged
            | BrowseEvent::FilesDropped { .. }
            | BrowseEvent::RenameWanted { .. } => {}
        }
    }

    fn note_picks(&self, window: &mut Window, cx: &mut Context<Self>) {
        let files = self.files.read(cx);
        let rows = files.chosen_rows();
        let picks = rows.iter().flat_map(NonEmpty::iter).map(|row| Pick {
            path: files.folder().join(&row.name),
            is_folder: row.kind.opens_as_folder(),
        });
        let picks = picks.collect();
        self.bar
            .update(cx, |bar, cx| bar.set_picks(picks, window, cx));
    }

    fn on_picker_event(
        &mut self,
        _: &Entity<PickerBar>,
        event: &PickerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PickerEvent::Done(chosen) => {
                if let Some(asked) = self.asked.take() {
                    asked.answer(chosen.clone());
                }
                window.remove_window();
            }
            PickerEvent::Left => window.remove_window(),
            PickerEvent::FolderWanted(folder) => self.go_to(folder.clone(), cx),
            PickerEvent::FilterChosen(position) => self.show_filter(*position, cx),
            PickerEvent::FilesWanted => self.focus_files(window, cx),
        }
    }
}

/// What the window says at the top.
fn title(question: &Question) -> SharedString {
    if let Some(title) = question.title.clone() {
        return title.into();
    }
    match question.wanted {
        Wanted::Files(Count::One) => "Open a file",
        Wanted::Files(Count::Many) => "Open files",
        Wanted::Folders(Count::One) => "Choose a folder",
        Wanted::Folders(Count::Many) => "Choose folders",
        Wanted::NewFile(_) => "Save a file",
        Wanted::PlaceFor(_) => "Save files",
    }
    .into()
}

const fn picking(wanted: &Wanted) -> Picking {
    match wanted {
        // A file that is there can lend its name to the new one.
        Wanted::Files(Count::One) | Wanted::NewFile(_) => Picking::File,
        Wanted::Files(Count::Many) => Picking::Files,
        Wanted::Folders(Count::One) | Wanted::PlaceFor(_) => Picking::Folder,
        Wanted::Folders(Count::Many) => Picking::Folders,
    }
}
