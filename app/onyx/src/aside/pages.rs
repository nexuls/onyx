//! What is in the tabs of the sidebar. Only the one in front is read.
//!
//! The pages about other files are made anew and wait until they have something to show.
//! Until then the old ones stay, so that nothing flashes while the user walks through a
//! folder.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    AppContext as _, Context, Entity, Focusable as _, Subscription, Task, WeakEntity, Window,
};
use onyx_core::Category;
use onyx_properties_ui::{Page, PropertiesEvent, PropertiesView};

use super::subject::{Subject, Tab};
use super::{Aside, AsideEvent};
use crate::reader::Reader;

/// After this time the old pages would be taken for the new ones.
const PATIENCE: Duration = Duration::from_millis(300);

/// Pages about some files.
pub(super) struct Pages {
    pub(super) view: Entity<PropertiesView>,
    /// What they are about.
    about: Subject,
    _events: [Subscription; 2],
}

/// Pages that are not shown yet.
pub(super) struct Coming {
    pages: Pages,
    _patience: Task<()>,
}

impl Aside {
    pub(super) fn front(&self) -> Option<Tab> {
        Some(self.subject.as_ref()?.front(self.wanted))
    }

    /// Brings a tab to the front, now and for the next files.
    pub(super) fn turn_to(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.wanted = tab;
        self.fill(window, cx);
        cx.notify();
    }

    /// Begins to read what the tab in front needs, unless it is there.
    pub(super) fn fill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(subject) = self.subject.clone() else {
            return;
        };
        match (subject.front(self.wanted), &subject) {
            (Tab::Preview, Subject::File { path, category, .. }) => {
                self.coming = None;
                // Coming back to them must not show another file, not even for a moment.
                self.pages
                    .take_if(|pages| !pages.about.is_about_the_same(&subject));
                if self.glanced.as_ref() != Some(&subject) {
                    self.reader.update(cx, |reader, cx| {
                        reader.show(path.clone(), *category, window, cx);
                    });
                    self.glanced = Some(subject);
                }
            }
            // Only files have one.
            (Tab::Preview, _) => {}
            (Tab::Properties(page), _) => {
                let glanced = self.glanced.as_ref();
                if glanced.is_some_and(|glanced| !glanced.is_about_the_same(&subject)) {
                    self.glanced = None;
                    self.reader
                        .update(cx, |reader, cx| reader.forget(window, cx));
                }
                if let (Subject::Folder { path }, Page::General) = (&subject, page) {
                    let path = path.clone();
                    self.summary
                        .update(cx, |view, cx| view.show(path, Category::Folder, cx));
                }
                self.show_pages(&subject, page, window, cx);
            }
        }
    }

    fn show_pages(
        &mut self,
        subject: &Subject,
        page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let there = self.pages.as_ref();
        if let Some(pages) = there.filter(|pages| pages.about.is_about_the_same(subject)) {
            self.coming = None;
            pages
                .view
                .update(cx, |view, cx| view.turn_to(page, window, cx));
            return;
        }
        let there = self.coming.as_ref().map(|coming| &coming.pages);
        if let Some(pages) = there.filter(|pages| pages.about.is_about_the_same(subject)) {
            pages
                .view
                .update(cx, |view, cx| view.turn_to(page, window, cx));
            return;
        }
        let Some(items) = subject.items() else {
            (self.pages, self.coming) = (None, None);
            return;
        };
        let apps = Arc::clone(&self.apps);
        let view = cx.new(|cx| PropertiesView::beside(items, page, apps, window, cx));
        if matches!(subject, Subject::Folder { .. }) {
            view.update(cx, |view, _| view.set_above(self.summary.clone().into()));
        }
        let pages = Pages {
            _events: [
                cx.subscribe_in(&view, window, |aside, _, event, window, cx| {
                    aside.pass_on(event, window, cx);
                }),
                cx.observe(&view, |aside, view, cx| {
                    if view.read(cx).is_ready(cx) {
                        aside.arrive(&view.downgrade(), cx);
                    }
                }),
            ],
            view,
            about: subject.clone(),
        };
        if self.pages.is_none() {
            // There is nothing old that could stay.
            self.pages = Some(pages);
            return;
        }
        let late = pages.view.downgrade();
        let patience = cx.spawn(async move |aside, cx| {
            cx.background_executor().timer(PATIENCE).await;
            let _ = aside.update(cx, |aside, cx| aside.arrive(&late, cx));
        });
        self.coming = Some(Coming {
            pages,
            _patience: patience,
        });
    }

    /// Shows the pages that were waited for.
    fn arrive(&mut self, view: &WeakEntity<PropertiesView>, cx: &mut Context<Self>) {
        let is_it = |coming: &mut Coming| coming.pages.view.entity_id() == view.entity_id();
        if let Some(coming) = self.coming.take_if(is_it) {
            self.pages = Some(coming.pages);
            cx.notify();
        }
    }

    /// Reads again what may have changed, but keeps what the user has set up.
    pub(crate) fn refresh(&mut self, window: &Window, cx: &mut Context<Self>) {
        let coming = self.coming.as_ref().map(|coming| &coming.pages);
        for pages in self.pages.iter().chain(coming) {
            pages.view.update(cx, |view, cx| view.refresh(window, cx));
        }
    }

    fn pass_on(&self, event: &PropertiesEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            // Nothing is closed here, but the keys go back to the files.
            PropertiesEvent::Closed => self.leave(window, cx),
            PropertiesEvent::AccessWanted { .. } | PropertiesEvent::AppWanted(_) => {
                cx.emit(AsideEvent(event.clone()));
            }
        }
    }

    /// Gives the keys back to the files.
    pub(super) fn leave(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(files) = self.files.upgrade() {
            let focus = files.focus_handle(cx);
            window.focus(&focus, cx);
        }
    }

    /// What shows the file in the first tab.
    pub(crate) const fn reader(&self) -> &Entity<Reader> {
        &self.reader
    }

    /// Whether everything about what is chosen is on screen.
    #[cfg(test)]
    pub(crate) fn is_settled(&self, cx: &gpui_kit::App) -> bool {
        let ready = |pages: &Pages| pages.view.read(cx).is_ready(cx);
        self.reading.is_none()
            && self.opening.is_none()
            && self.coming.is_none()
            && self.pages.as_ref().is_none_or(ready)
            && self.reader.read(cx).is_settled(cx)
            && self.summary.read(cx).is_settled(cx)
    }
}
