//! [`ViewerView`]: one file that is looked at, with a row of buttons above it. It fills a
//! tab, or a card over the files, which is the quick preview (PRV-02, PRV-03).
//!
//! In a tab it finds the other pictures of the folder by itself, and notices when the file
//! changes. As a card it shows what is chosen in the folder behind it, so whoever has that
//! folder is asked for the next file.

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, SharedString, Task, Window,
};
use onyx_core::{AbsPath, Category};
use onyx_preview::{FolderWatch, Nearby, Way, seems};

pub use self::card::{CardBody, IsTyping};
pub use self::types::{Looked, Step, ViewerEvent, ViewerTool};
use crate::{GlanceEvent, GlanceView, ThumbnailModel};

#[cfg(test)]
use crate::document_view::DocumentView;

mod card;
mod render;
#[cfg(test)]
mod tests;
mod types;

/// Programs write in several steps, and often many files.
const REST: Duration = Duration::from_millis(200);

/// Shows one file.
pub struct ViewerView {
    looked: Looked,
    glance: Entity<GlanceView>,
    place: Place,
    tools: Vec<ViewerTool>,
    focus: FocusHandle,
}

enum Place {
    Tab {
        /// `None` until somebody has looked.
        nearby: Option<Nearby>,
        /// Looks again whenever something happens in the folder.
        _following: Task<()>,
    },
    Card(CardBody),
}

impl EventEmitter<ViewerEvent> for ViewerView {}

impl Focusable for ViewerView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ViewerView {
    /// Fills a tab with a picture or a document. Without `pictures` there is only an icon.
    pub fn tab(
        path: AbsPath,
        pictures: Option<Entity<ThumbnailModel>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let place = Place::Tab {
            nearby: None,
            _following: Self::follow(&path, cx),
        };
        let glance = cx.new(|_| {
            let mut glance = GlanceView::new(pictures);
            glance.make_pages_at_once();
            glance.settle_in_tab();
            glance
        });
        // On a card, whoever has the preview hears it.
        cx.subscribe(&glance, |_, _, event, cx| match event {
            GlanceEvent::TextWanted(_) => cx.emit(ViewerEvent::TextWanted),
            GlanceEvent::Talk(step) => cx.emit(ViewerEvent::Talk(*step)),
        })
        .detach();
        Self::new(looked(path), place, glance, cx)
    }

    /// The quick preview of anything.
    pub fn card(looked: Looked, body: CardBody, cx: &mut Context<Self>) -> Self {
        let glance = body.glance.clone();
        Self::new(looked, Place::Card(body), glance, cx)
    }

    fn new(
        looked: Looked,
        place: Place,
        glance: Entity<GlanceView>,
        cx: &mut Context<Self>,
    ) -> Self {
        let view = Self {
            looked,
            glance,
            place,
            tools: Vec::new(),
            focus: cx.focus_handle(),
        };
        view.look(cx);
        // Without its tab, a talk has no speaker.
        cx.on_release(|view: &mut Self, cx| {
            if let Some(document) = view.glance.read(cx).document().cloned() {
                document.update(cx, |document, cx| document.end_talk(cx));
            }
        })
        .detach();
        view
    }

    /// Adds buttons at the right.
    pub fn set_tools(&mut self, tools: Vec<ViewerTool>) {
        self.tools = tools;
    }

    /// The file on screen.
    #[must_use]
    pub const fn path(&self) -> &AbsPath {
        &self.looked.path
    }

    /// What sort of file its name promises.
    #[must_use]
    pub const fn category(&self) -> Category {
        self.looked.category
    }

    /// Whether everything that was asked for is on screen.
    #[must_use]
    pub fn is_settled(&self, cx: &App) -> bool {
        self.glance.read(cx).is_drawn(cx)
    }

    /// Whether the tab has the speaker view of a talk now.
    #[must_use]
    pub fn is_presenting(&self, cx: &App) -> bool {
        self.glance.read(cx).is_presenting(cx)
    }

    #[cfg(test)]
    pub(crate) fn document<'a>(&self, cx: &'a App) -> Option<&'a Entity<DocumentView>> {
        self.glance.read(cx).document()
    }

    #[cfg(test)]
    pub(crate) const fn glance(&self) -> &Entity<GlanceView> {
        &self.glance
    }

    /// Gives the keys to the viewer.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// Shows another file on the card, or another state of the same.
    pub fn show(&mut self, looked: Looked, cx: &mut Context<Self>) {
        if self.looked != looked {
            self.looked = looked;
            self.look(cx);
            cx.notify();
        }
    }

    /// The file of this tab has another path now, because it was moved or renamed.
    pub fn follow_to(&mut self, path: AbsPath, cx: &mut Context<Self>) {
        let place = Place::Tab {
            nearby: None,
            _following: Self::follow(&path, cx),
        };
        self.place = place;
        self.show(looked(path), cx);
        cx.emit(ViewerEvent::FileChanged);
    }

    fn look(&self, cx: &mut Context<Self>) {
        // A card is told by the app, which knows more views than there are here.
        if matches!(self.place, Place::Card(_)) {
            return;
        }
        let (path, category) = (self.looked.path.clone(), self.looked.category);
        self.glance
            .update(cx, |glance, cx| glance.show(path, category, cx));
    }

    fn step(&mut self, step: Step, cx: &mut Context<Self>) {
        let Place::Tab { nearby, .. } = &self.place else {
            cx.emit(ViewerEvent::StepWanted(step));
            return;
        };
        let way = match step {
            Step::Next | Step::Down => Way::On,
            Step::Previous | Step::Up => Way::Back,
        };
        let next = nearby.as_ref().and_then(|it| it.beside(self.path(), way));
        if let Some(next) = next {
            // The folder is the same, and what was found there still holds.
            self.show(looked(next), cx);
            cx.emit(ViewerEvent::FileChanged);
        }
    }

    /// Hands the keys on to a document or to the field for its password, once that is there.
    /// On a card they stay, to walk through the files behind it.
    fn hand_keys_on(&self, window: &mut Window, cx: &mut Context<Self>) {
        let is_tab = matches!(self.place, Place::Tab { .. });
        if !is_tab || !self.focus.is_focused(window) {
            return;
        }
        if let Some(keys) = self.glance.read(cx).keys(cx) {
            // Nobody may take the keys while a window is drawn.
            cx.defer_in(window, move |_, window, cx| window.focus(&keys, cx));
        }
    }

    /// Whether there is a file in this direction, as far as is known here.
    fn can_go(&self, way: Way) -> bool {
        match &self.place {
            Place::Tab { nearby, .. } => nearby
                .as_ref()
                .is_some_and(|nearby| nearby.beside(self.path(), way).is_some()),
            Place::Card(_) => true,
        }
    }

    /// The number of the file, and how many there are.
    fn count(&self) -> Option<SharedString> {
        let Place::Tab { nearby, .. } = &self.place else {
            return None;
        };
        let (position, count) = nearby.as_ref()?.position(self.path())?;
        Some(format!("{position} of {count}").into())
    }

    /// Looks at the folder now, and whenever something has happened in it.
    fn follow(path: &AbsPath, cx: &Context<Self>) -> Task<()> {
        let folder = path.parent();
        // One hint is as good as many.
        let (sender, hints) = async_channel::bounded(1);
        let start = cx.background_spawn(async move {
            FolderWatch::start(&folder?, move |_| {
                let _ = sender.try_send(());
            })
            // It can still be looked at, and only stays as it is.
            .inspect_err(|error| log::warn!("{error}"))
            .ok()
        });
        cx.spawn(async move |view, cx| {
            // Before the first look, so that nothing is missed. Dropping it ends the hints.
            let _watch = start.await;
            loop {
                let Ok(path) = view.read_with(cx, |view: &Self, _| view.path().clone()) else {
                    return;
                };
                let looked = path.clone();
                let nearby = cx
                    .background_spawn(async move { Nearby::read(&looked) })
                    .await;
                if view
                    .update(cx, |view, cx| view.take(&path, nearby, cx))
                    .is_err()
                    || hints.recv().await.is_err()
                {
                    return;
                }
                cx.background_executor().timer(REST).await;
            }
        })
    }

    fn take(&mut self, looked: &AbsPath, found: Nearby, cx: &mut Context<Self>) {
        let Place::Tab { nearby, .. } = &mut self.place else {
            return;
        };
        let before = nearby.replace(found);
        let has_changed = before.is_some_and(|before| {
            nearby
                .as_ref()
                .is_some_and(|now| !now.has_same_file(&before))
        });
        // One that came on screen meanwhile was read just now.
        if has_changed && self.path() == looked {
            self.look(cx);
        }
        cx.notify();
    }
}

/// In a tab, the folder tells when the file has changed.
fn looked(path: AbsPath) -> Looked {
    Looked {
        category: seems(&path),
        path,
        modified: None,
    }
}
