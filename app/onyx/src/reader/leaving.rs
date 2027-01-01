//! Gives texts away to the tabs, and passes on what their editors cannot do themselves.

use gpui_kit::{App, Context, Entity, Window};
use onyx_editor_ui::{EditorEvent, EditorView};
use onyx_player_ui::PlayerView;
use onyx_preview_ui::{GlanceEvent, GlanceView};

use super::{Around, Reader, ReaderEvent};
use crate::files::{Files, Spot};
use crate::own_app::View;

impl Reader {
    pub(super) fn has_changes(&self, cx: &App) -> bool {
        self.text().is_some_and(|text| text.read(cx).is_changed(cx))
    }

    /// Gives a text with changes away, before it could get lost.
    pub(crate) fn take_changed(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<EditorView>> {
        self.has_changes(cx).then(|| self.take(window, cx))?
    }

    /// Gives the text away for a tab. From now on it is only looked at here.
    pub(crate) fn take(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<EditorView>> {
        let text = self.text.take()?;
        if self.file() == Some(text.view.read(cx).path()) {
            self.in_tab = true;
            self.look(window, cx);
        }
        cx.notify();
        Some(text.view)
    }

    /// Gives the film away for a tab, and in the sidebar shows only its picture from now on.
    pub(crate) fn take_film(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<PlayerView>> {
        let film = self.film.take()?.view;
        if self.around == Around::Files && self.file() == Some(film.read(cx).path()) {
            self.in_tab = true;
            self.look(window, cx);
        }
        cx.notify();
        Some(film)
    }

    /// Puts a text with changes into a tab, since nobody sees it here any more.
    pub(crate) fn put_away(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.take_changed(window, cx) {
            self.give_to_tab(text, Spot::Behind, window, cx);
        }
        // Nobody would know where the sound comes from.
        if let Some(film) = self.film() {
            film.clone().update(cx, PlayerView::pause);
        }
    }

    pub(super) fn on_text_event(
        &mut self,
        view: &Entity<EditorView>,
        event: &EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            EditorEvent::UnsavedChanged => cx.notify(),
            EditorEvent::TabWanted => {
                if let Some(text) = self.take(window, cx) {
                    self.give_to_tab(text, Spot::Front, window, cx);
                    cx.emit(ReaderEvent::ShownInTab);
                }
            }
            EditorEvent::FolderWanted(_)
            | EditorEvent::Saved
            | EditorEvent::PageWanted(_)
            | EditorEvent::LinkWanted(_)
            | EditorEvent::OtherAppWanted(_) => {
                let (view, event) = (view.clone(), event.clone());
                self.tell_files(window, cx, move |files, window, cx| {
                    files.on_editor_event(&view, &event, window, cx);
                });
            }
        }
    }

    pub(super) fn on_glance_event(
        &mut self,
        _: &Entity<GlanceView>,
        event: &GlanceEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            GlanceEvent::TextWanted(file) => {
                let file = file.clone();
                self.tell_files(window, cx, move |files, window, cx| {
                    files.open_in(View::Text, file, window, cx);
                });
                cx.emit(ReaderEvent::ShownInTab);
            }
            // Those are given from tabs only.
            GlanceEvent::Talk(_) => {}
        }
    }

    /// Brings the tab that has the file to the front.
    pub(super) fn show_tab(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(file) = self.file().cloned() {
            self.tell_files(window, cx, move |files, window, cx| {
                files.show_open(file, window, cx);
            });
            cx.emit(ReaderEvent::ShownInTab);
        }
    }

    pub(super) fn give_to_tab(
        &self,
        text: Entity<EditorView>,
        spot: Spot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tell_files(window, cx, move |files, window, cx| {
            files.receive(text, spot, window, cx);
        });
    }

    /// Later, since the tabs may be what has just called this.
    pub(super) fn tell_files(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        tell: impl FnOnce(&mut Files, &mut Window, &mut Context<Files>) + 'static,
    ) {
        let files = self.files.clone();
        window.defer(cx, move |window, cx| {
            // Fails only while the window closes, which asks before.
            let _ = files.update(cx, |files, cx| tell(files, window, cx));
        });
    }
}
