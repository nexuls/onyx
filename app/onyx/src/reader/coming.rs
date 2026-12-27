//! Changes what is on screen once the next file is there.

use std::time::Duration;

use gpui_kit::{Context, Entity, Subscription, Task, Window};
use onyx_editor_ui::EditorView;
use onyx_preview_ui::GlanceView;

use super::playing::Film;
use super::{Reader, Text};
use crate::files::Spot;

/// After this time the old file would be taken for the new one.
const PATIENCE: Duration = Duration::from_millis(300);

/// What was on screen stays until this is ready, so that nothing flashes.
pub(super) struct Coming {
    pub(super) next: Next,
    _patience: Task<()>,
}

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
    Glance {
        _seen: Subscription,
    },
}

impl Reader {
    pub(super) fn wait_for(&mut self, next: Next, window: &mut Window, cx: &mut Context<Self>) {
        let patience = cx.spawn_in(window, async move |reader, cx| {
            cx.background_executor().timer(PATIENCE).await;
            let _ = reader.update_in(cx, |reader, window, cx| {
                let is_unknown = |coming: &Coming| matches!(coming.next, Next::Unknown { .. });
                if reader.coming.as_ref().is_some_and(is_unknown) {
                    reader.glance.update(cx, GlanceView::forget);
                    reader.put(None, window, cx);
                    reader.put_film(None, window, cx);
                } else {
                    reader.arrive(window, cx);
                }
            });
        });
        self.coming = Some(Coming {
            next,
            _patience: patience,
        });
    }

    /// Shows what was waited for.
    pub(super) fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(coming) = self.coming.take() else {
            return;
        };
        match coming.next {
            Next::Unknown { .. } => self.coming = Some(coming),
            Next::Glance { .. } => {
                self.put(None, window, cx);
                self.put_film(None, window, cx);
            }
            Next::Film { film, .. } => {
                self.glance.update(cx, GlanceView::forget);
                self.put(None, window, cx);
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
                    self.put(Some(view), window, cx);
                    self.put_film(None, window, cx);
                }
            }
        }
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
