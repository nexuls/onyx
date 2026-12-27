//! What the app hands in about single files, since this slice does not know it: which ones
//! were cut, and how much was seen of films.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::Context;
use onyx_browse::Row;
use onyx_core::{AbsPath, Category, EntryName, SeenPart};

use super::BrowseView;

/// How much was seen of the films that were begun.
pub type Begun = Rc<HashMap<AbsPath, SeenPart>>;

impl BrowseView {
    /// Draws these files fainter, because they were cut.
    pub fn set_cut(&mut self, cut: Rc<HashSet<AbsPath>>, cx: &mut Context<Self>) {
        self.cut = cut;
        cx.notify();
    }

    pub(crate) fn is_cut(&self, name: &EntryName) -> bool {
        !self.cut.is_empty() && self.cut.contains(&self.folder().join(name))
    }

    /// Shows a bar on these films, and on no others.
    pub fn set_begun(&mut self, begun: Begun, cx: &mut Context<Self>) {
        if self.begun != begun {
            self.begun = begun;
            cx.notify();
        }
    }

    /// How much was seen of a file. Songs have no mark, although they go on as well: hardly
    /// anybody wants to finish one.
    pub(crate) fn seen(&self, row: &Row) -> Option<SeenPart> {
        if row.category != Category::Video || self.begun.is_empty() {
            return None;
        }
        self.begun.get(&self.folder().join(&row.name)).copied()
    }
}
