//! [`DocumentView`]: the pages of a PDF, one below the other (PRV-06).
//!
//! Only pages in sight and those beside them are held, so a document of a thousand pages
//! takes no more memory than one of ten. A page is drawn in the size that is on screen, and
//! stretched until a sharper picture of it is there.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::VirtualListScrollHandle;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, ScrollHandle, Size,
    Subscription, Window, px, size,
};
use onyx_core::AbsPath;
use onyx_preview::{Contents, Deck, Document, Ink, Layout, Shelf, Zoom};

use self::choice::{Choice, Held};
use self::find::Find;
use self::going::Going;
use self::panel::Panel;
use self::texts::Text;
use crate::presenting::{Presentation, TalkStep, TalkView};
use crate::sheets::Sheets;
use crate::turning::Turning;

mod bar;
mod choice;
mod find;
mod going;
mod moves;
mod page;
mod panel;
mod render;
#[cfg(test)]
pub(crate) mod tests;
mod texts;
mod turning;

/// Shows an open document in all the room it gets.
pub(crate) struct DocumentView {
    path: AbsPath,
    /// To read it again when the file changes.
    password: String,
    document: Rc<Document>,
    layout: Layout,
    zoom: Zoom,
    shelf: Shelf,
    /// How far the wheel has turned towards the next page.
    turning: Turning,
    /// What the whole view got last, and the pages in it.
    whole: Size<Pixels>,
    room: Size<Pixels>,
    /// Pixels of the screen for each of ours.
    density: f32,
    scroll: ScrollHandle,
    pages: Sheets,
    texts: BTreeMap<usize, Text>,
    panel: Option<Panel>,
    /// Small pages in the panel.
    strip: Sheets,
    strip_scroll: VirtualListScrollHandle,
    /// The page that the strip has moved to.
    strip_page: usize,
    choice: Option<Choice>,
    held: Option<Held>,
    /// Whether the pointer is above letters.
    is_over_text: bool,
    find: Option<Find>,
    /// The field for the number of a page.
    going: Option<Going>,
    /// Whether a talk can be started here. It needs a tab, which then has the speaker view.
    is_in_tab: bool,
    /// The talk that was started here, until it ends.
    talk: Option<Talk>,
    /// What was drawn during talks. It is kept as long as the document is open.
    ink: Ink,
    focus: FocusHandle,
    _release: Subscription,
}

/// A talk that goes on in place of the document.
struct Talk {
    model: Entity<Presentation>,
    speaker: Entity<TalkView>,
    _steps: Subscription,
}

impl EventEmitter<TalkStep> for DocumentView {}

impl Focusable for DocumentView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.talk {
            Some(talk) => talk.speaker.read(cx).focus().clone(),
            None => self.focus.clone(),
        }
    }
}

impl DocumentView {
    pub(crate) fn new(
        path: AbsPath,
        password: String,
        document: Document,
        cx: &mut Context<Self>,
    ) -> Self {
        let (layout, zoom) = (Layout::default(), Zoom::default());
        Self {
            path,
            password,
            shelf: Shelf::new(&document.contents().pages, (layout, 0), zoom, (0.0, 0.0)),
            document: Rc::new(document),
            layout,
            zoom,
            turning: Turning::default(),
            whole: Size::default(),
            room: Size::default(),
            density: 1.0,
            scroll: ScrollHandle::new(),
            pages: Sheets::default(),
            texts: BTreeMap::new(),
            panel: None,
            strip: Sheets::default(),
            strip_scroll: VirtualListScrollHandle::new(),
            strip_page: 0,
            choice: None,
            held: None,
            is_over_text: false,
            find: None,
            going: None,
            is_in_tab: false,
            talk: None,
            ink: Ink::default(),
            focus: cx.focus_handle(),
            _release: cx.on_release(|view: &mut Self, cx| {
                view.pages.clear(cx);
                view.strip.clear(cx);
            }),
        }
    }

    /// The talk about the document, while it goes on.
    pub(crate) fn talk(&self) -> Option<Entity<Presentation>> {
        self.talk.as_ref().map(|talk| talk.model.clone())
    }

    /// Offers talks from now on.
    pub(crate) const fn settle_in_tab(&mut self) {
        self.is_in_tab = true;
    }

    /// The view of the speaker, which stands in place of the pages during a talk.
    pub(crate) fn speaker(&self) -> Option<&Entity<TalkView>> {
        self.talk.as_ref().map(|talk| &talk.speaker)
    }

    pub(crate) const fn path(&self) -> &AbsPath {
        &self.path
    }

    pub(crate) fn password(&self) -> &str {
        &self.password
    }

    fn contents(&self) -> &Arc<Contents> {
        self.document.contents()
    }

    fn count(&self) -> usize {
        self.contents().pages.len()
    }

    /// Shows another state of the same file at the same place. The old pages stay on screen
    /// until the new ones are drawn.
    pub(crate) fn renew(&mut self, document: Document, cx: &mut Context<Self>) {
        let page = self.current();
        self.document = Rc::new(document);
        self.pages.grow_old();
        self.strip.grow_old();
        self.texts.clear();
        (self.choice, self.held) = (None, None);
        self.shelf = self.lay(page, self.zoom);
        self.search(cx);
        if let Some(talk) = &self.talk {
            let deck = Deck::from(&self.document);
            talk.model.update(cx, |talk, cx| talk.renew(deck, cx));
        }
        cx.notify();
    }

    /// Shows the pages as slides, beginning with the one in sight.
    pub(crate) fn present(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_in_tab {
            return;
        }
        if let Some(talk) = &self.talk {
            return talk.model.update(cx, |talk, cx| talk.show_slides(cx));
        }
        let name = self.path.name().map(|name| name.display().to_string());
        let (name, deck) = (name.unwrap_or_default(), Deck::from(&self.document));
        let model = Presentation::start(
            name.into(),
            deck,
            self.ink.clone(),
            self.current(),
            window,
            cx,
        );
        let steps = cx.subscribe_in(&model, window, |view, model, step, window, cx| {
            if *step == TalkStep::Ended {
                view.finish(model, window, cx);
            }
            cx.emit(*step);
        });
        let speaker = cx.new(|cx| TalkView::for_speaker(model.clone(), cx));
        let keys = speaker.read(cx).focus().clone();
        window.focus(&keys, cx);
        self.talk = Some(Talk {
            model,
            speaker,
            _steps: steps,
        });
        cx.emit(TalkStep::Began);
        cx.notify();
    }

    /// Ends the talk, if there is one.
    pub(crate) fn end_talk(&self, cx: &mut App) {
        if let Some(talk) = &self.talk {
            talk.model.update(cx, Presentation::end);
        }
    }

    /// Where the talk has ended, reading goes on.
    fn finish(
        &mut self,
        model: &Entity<Presentation>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(talk) = self.talk.take() {
            let had_keys = talk.speaker.read(cx).focus().contains_focused(window, cx);
            if had_keys {
                window.focus(&self.focus, cx);
            }
        }
        let talk = model.read(cx);
        let slide = talk.slide();
        self.ink = talk.ink();
        self.go_to_page(slide, cx);
        cx.notify();
    }

    /// Whether the pages in sight are drawn, or cannot be.
    pub(crate) fn is_settled(&self) -> bool {
        // The pages are drawn again when the talk is over.
        if self.talk.is_some() {
            return true;
        }
        let is_there = |page| self.pages.is_settled(page);
        self.room != size(px(0.0), px(0.0)) && self.visible().all(is_there)
    }

    /// Whether letters go into a field.
    pub(crate) fn is_typing(&self, window: &Window, cx: &App) -> bool {
        let has_keys = |field: &FocusHandle| field.is_focused(window);
        self.find.as_ref().is_some_and(|it| has_keys(&it.focus(cx)))
            || self
                .going
                .as_ref()
                .is_some_and(|it| has_keys(&it.focus(cx)))
    }
}
