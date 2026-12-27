//! Office documents, whose pages another program has to make first.

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity};
use onyx_core::AbsPath;
use onyx_preview::Pages;

use super::{GlanceView, Shown};
use crate::office_view::{Making, OfficeView};
use crate::{ThumbnailModel, ViewerTool};

impl GlanceView {
    /// Has the pages of office documents made without being asked, since the user opens
    /// files here to read them.
    pub const fn make_pages_at_once(&mut self) {
        self.making = Making::AtOnce;
    }

    /// Adds a button for documents that cannot be shown. It should let another app open them.
    pub fn set_elsewhere(&mut self, tool: ViewerTool) {
        self.elsewhere = Some(Rc::new(tool));
    }

    pub(crate) fn elsewhere(&self) -> Option<Rc<ViewerTool>> {
        self.elsewhere.clone()
    }

    pub(crate) fn pictures(&self) -> Option<Entity<ThumbnailModel>> {
        self.pictures.clone()
    }

    /// Whether it is a document without its pages.
    pub(crate) const fn is_office(&self) -> bool {
        matches!(self.shown, Shown::Office(_))
    }

    /// Whether its pages are there, or are wanted again because the user sees older ones.
    pub(super) fn has_pages_of(&self, path: &AbsPath, pages: Pages, cx: &App) -> bool {
        let is_shown = || {
            let document = self.document();
            document.is_some_and(|it| it.read(cx).path() == path)
        };
        match pages {
            Pages::Kept => true,
            Pages::ToMake => is_shown(),
            Pages::NoProgram => false,
        }
    }

    pub(super) fn show_office(&mut self, path: AbsPath, pages: Pages, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        let making = self.making;
        let view = cx.new(|cx| OfficeView::new(path, pages, making, self, this, cx));
        self.settle(Shown::Office(view), cx);
    }
}
