//! [`DocumentView`]: the pages of a PDF, one below the other (PRV-06).
//!
//! Only pages in sight and those beside them are held, so a document of a thousand pages
//! takes no more memory than one of ten. A page is drawn in the size that is on screen, and
//! stretched until a sharper picture of it is there.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::VirtualListScrollHandle;
use gpui_kit::{
    App, Context, FocusHandle, Focusable, Pixels, ScrollHandle, Size, Subscription, Window, px,
    size,
};
use onyx_core::AbsPath;
use onyx_preview::{Contents, Document, Layout, Shelf, Zoom};

use self::choice::{Choice, Held};
use self::find::Find;
use self::going::Going;
use self::panel::Panel;
use self::texts::Text;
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
mod tests;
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
    focus: FocusHandle,
    _release: Subscription,
}

impl Focusable for DocumentView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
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
            focus: cx.focus_handle(),
            _release: cx.on_release(|view: &mut Self, cx| {
                view.pages.clear(cx);
                view.strip.clear(cx);
            }),
        }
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
        cx.notify();
    }

    /// Whether the pages in sight are drawn, or cannot be.
    pub(crate) fn is_settled(&self) -> bool {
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
