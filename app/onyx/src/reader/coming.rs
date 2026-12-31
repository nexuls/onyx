//! Changes what is on screen once the next file is there.

use gpui_kit::{Context, Entity, Subscription, Task, Window};
use onyx_editor_ui::EditorView;
use onyx_preview_ui::GlanceView;

use super::inside::Inside;
use super::playing::Film;
use super::{Reader, Text};
use crate::files::Spot;

pub(super) enum Next {
    /// Nobody knows yet whether it is a text.
    Unknown {
        _looking: Task<()>,
    },
    Text {
        view: Entity<EditorView>,
        _seen: Subscription,
    },
    Film {
        film: Film,
        _seen: Subscription,
    },
    Archive {
        archive: Inside,
        _seen: Subscription,
    },
    Glance {
        _seen: Subscription,
    },
}

impl Reader {
    /// Shows what was waited for.
    pub(super) fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(coming) = self.coming.take() else {
            return;
        };
        match coming {
            Next::Unknown { .. } => self.coming = Some(coming),
            Next::Glance { .. } => self.clear(window, cx),
            Next::Archive { archive, .. } => {
                let failed = archive.view.read(cx).has_failed();
                if let Some((path, category)) = self.file.clone().filter(|_| failed) {
                    // The other view shows at least its bytes.
                    self.look_at(path, category, window, cx);
                } else {
                    self.glance.update(cx, GlanceView::forget);
                    self.clear(window, cx);
                    self.archive = Some(archive);
                }
            }
            Next::Film { film, .. } => {
                self.glance.update(cx, GlanceView::forget);
                self.clear(window, cx);
                self.put_film(Some(film), window, cx);
            }
            Next::Text { view, .. } => {
                let has_failed = view.read(cx).has_failed();
                let failed = self.file.clone().filter(|_| has_failed);
                if let Some((path, category)) = failed {
                    // The other view shows at least its beginning, or its bytes.
                    self.look_at(path, category, window, cx);
                } else {
                    self.glance.update(cx, GlanceView::forget);
                    self.clear(window, cx);
                    self.put(Some(view), window, cx);
                }
            }
        }
    }

    /// Takes everything away but the glance, which lies below.
    pub(super) fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.put(None, window, cx);
        self.put_film(None, window, cx);
        self.archive = None;
    }

    /// Replaces the text on screen, but never loses one.
    pub(super) fn put(
        &mut self,
        view: Option<Entity<EditorView>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = view.map(|view| Text {
            _events: cx.subscribe_in(&view, window, Self::on_text_event),
            view,
        });
        let before = std::mem::replace(&mut self.text, next);
        if let Some(before) = before.filter(|text| text.view.read(cx).is_changed(cx)) {
            self.give_to_tab(before.view, Spot::Behind, window, cx);
        }
        cx.notify();
    }
}
