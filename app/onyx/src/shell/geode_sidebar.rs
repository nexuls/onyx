//! The two parts of the sidebar in Geode: its files as a tree, and what git knows
//! about them.
//!
//! Which one is in front belongs to the folder and is kept in the session. Commands
//! for files act on the tree only while it can be seen, so that nobody deletes what
//! was chosen in it long ago.

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, FocusHandle, Focusable as _, StyleRefinement, Window, div,
};
use onyx_geode_ui::TreeView;
use onyx_git_ui::{RepositoryEvent, RepositoryView};
use onyx_ui::components::Segments;
use onyx_ui::tokens::space;
use onyx_workbench::SidePart;

use super::Shell;
use super::geode_folder::Geode;
use crate::files::Files;

impl Shell {
    /// The part in front, or the last one while the explorer is there.
    fn side(&self, cx: &Context<Self>) -> SidePart {
        let geodes = &self.memory.read(cx).session().geodes;
        geodes.last().map_or_default(|geode| geode.side)
    }

    /// The tree, while it can be seen.
    pub(super) fn tree_in_front<'a>(&self, cx: &'a Context<Self>) -> Option<&'a TreeView> {
        let geode = self.geode.as_ref()?;
        match self.side(cx) {
            SidePart::Files => Some(geode.tree.read(cx)),
            SidePart::Git => None,
        }
    }

    /// What gets the keys of the sidebar.
    pub(super) fn focus_of(&self, geode: &Geode, cx: &Context<Self>) -> FocusHandle {
        match self.side(cx) {
            SidePart::Files => geode.tree.focus_handle(cx),
            SidePart::Git => geode.repository.focus_handle(cx),
        }
    }

    /// Brings a part to the front and gives it the keys, also out of a closed
    /// sidebar.
    pub(super) fn show_side(
        &mut self,
        side: SidePart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(geode) = &self.geode else {
            return;
        };
        if self.questions.read(cx).asks() {
            return;
        }
        let folder = geode.folder.clone();
        self.memory
            .update(cx, |memory, cx| memory.remember_side(&folder, side, cx));
        self.focus_sidebar(window, cx);
        cx.notify();
    }

    /// Shows the repository: in the sidebar of Geode, or in a tab of the explorer.
    pub(super) fn open_repository(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.geode.is_some() {
            self.show_side(SidePart::Git, window, cx);
        } else {
            self.with_files(window, cx, Files::open_repository);
        }
    }

    pub(super) fn on_repository_event(
        &mut self,
        view: &Entity<RepositoryView>,
        event: &RepositoryEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.with_files(window, cx, |files, window, cx| {
            files.follow_repository(view, event, window, cx);
        });
    }

    /// The part in front, below the choice between the two.
    pub(super) fn geode_sidebar(&self, geode: &Geode, cx: &Context<Self>) -> AnyElement {
        let filled = StyleRefinement::default().size_full();
        let side = self.side(cx);
        let body = match side {
            SidePart::Files => geode.tree.clone().cached(filled).into_any_element(),
            SidePart::Git => geode.repository.clone().cached(filled).into_any_element(),
        };
        let options = [(SidePart::Files, "Files"), (SidePart::Git, "Git")];
        let shell = cx.weak_entity();
        let choice = Segments::new("Shown in the sidebar", side, options, {
            move |side, window, cx| {
                // Fails only while the window closes.
                let _ = shell.update(cx, |shell, cx| shell.show_side(side, window, cx));
            }
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .pl(space::SMALL)
                    .pb(space::SMALL)
                    .child(choice),
            )
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}
