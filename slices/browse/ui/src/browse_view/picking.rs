//! Choosing files for another program, instead of working with them.
//!
//! The same view then only walks and chooses: nothing can be renamed, dropped or carried
//! away, and a single click never decides anything.

use gpui_kit::Context;
use onyx_browse::{Click, Habits, Kinds, Opening, Row};
use onyx_ui::ActiveSettings as _;

use super::BrowseView;

/// What can be chosen for the other program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picking {
    /// One file.
    File,
    /// Any number of files.
    Files,
    /// One folder. Files only help to recognise it.
    Folder,
    /// Any number of folders.
    Folders,
}

impl BrowseView {
    /// Only chooses from now on.
    pub fn pick(&mut self, picking: Picking, cx: &mut Context<Self>) {
        self.picking = Some(picking);
        cx.notify();
    }

    /// Shows only these files. Folders stay, since the way may lead through them.
    pub fn show_only(&mut self, kinds: Kinds, cx: &mut Context<Self>) {
        self.options.kinds = kinds;
        self.feed.set_options(self.options.clone());
        cx.notify();
    }

    /// Whether files can only be chosen here.
    pub(crate) const fn only_picks(&self) -> bool {
        self.picking.is_some()
    }

    /// Whether no more than one can be chosen.
    pub(super) const fn picks_one(&self) -> bool {
        matches!(self.picking, Some(Picking::File | Picking::Folder))
    }

    /// What a click or a step may do with the choice.
    pub(super) const fn within_reach(&self, click: Click) -> Click {
        if self.picks_one() { Click::Only } else { click }
    }

    /// Whether this cannot be what is wanted.
    pub(crate) fn is_out_of_reach(&self, row: &Row) -> bool {
        let wants_folders = matches!(self.picking, Some(Picking::Folder | Picking::Folders));
        wants_folders && !row.kind.opens_as_folder()
    }

    /// How many clicks open what was clicked last. A file that is opened ends the whole
    /// dialog, so here that always takes two.
    pub(super) fn opening(&self, cx: &Context<Self>) -> Opening {
        let on_folder = self
            .selection
            .cursor()
            .is_some_and(|row| row.kind.opens_as_folder());
        if self.only_picks() && !on_folder {
            Opening::DoubleClick
        } else {
            cx.settings::<Habits>().opening
        }
    }
}
