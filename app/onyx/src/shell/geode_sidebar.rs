//! The parts of the sidebar in Geode: its files as a tree, what is not committed, and
//! the commits.
//!
//! Which one is in front belongs to the folder and is kept in the session. Commands
//! for files act on the tree only while it can be seen, so that nobody deletes what
//! was chosen in it long ago.

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable as _, StyleRefinement, Window, div,
};
use onyx_core::AbsPath;
use onyx_geode_ui::TreeView;
use onyx_git_ui::{Choice, Part, RepositoryEvent, RepositoryView};
use onyx_ui::ActiveStrata as _;
use onyx_ui::tokens::{PaneSizes as _, space};
use onyx_workbench::SidePart;

use super::Shell;
use super::geode_folder::Geode;
use super::side_menu::side_menu;
use crate::files::Files;

impl Shell {
    /// The part in front, also of a folder that was just closed.
    fn side_of(&self, geode: &Geode, cx: &App) -> SidePart {
        let geodes = &self.memory.read(cx).session().geodes;
        let mut known = geodes.open().iter().chain(geodes.left());
        let known = known.find(|known| known.folder == geode.folder);
        known.map_or_default(|known| known.side)
    }

    /// The tree, while it can be seen.
    pub(super) fn tree_in_front<'a>(&self, cx: &'a App) -> Option<&'a TreeView> {
        let geode = self.geode.as_ref()?;
        match self.side_of(geode, cx) {
            SidePart::Files => Some(geode.tree.read(cx)),
            SidePart::Changes | SidePart::History => None,
        }
    }

    /// What gets the keys of the sidebar.
    pub(super) fn focus_of(&self, geode: &Geode, cx: &Context<Self>) -> FocusHandle {
        match self.side_of(geode, cx) {
            SidePart::Files => geode.tree.focus_handle(cx),
            SidePart::Changes | SidePart::History => geode.repository.focus_handle(cx),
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
        show_part(&geode.repository, side, cx);
        self.focus_sidebar(window, cx);
        cx.notify();
    }

    /// Shows the repository: in the sidebar of Geode, or in a tab of the explorer.
    pub(super) fn open_repository(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(geode) = &self.geode {
            let side = match self.side_of(geode, cx) {
                SidePart::Files | SidePart::Changes => SidePart::Changes,
                SidePart::History => SidePart::History,
            };
            self.show_side(side, window, cx);
        } else {
            self.with_files(window, cx, Files::open_repository);
        }
    }

    /// Shows who wrote the repository, in a tab also in Geode.
    pub(super) fn open_insight(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.folder_in_question(window, cx);
        self.open_insight_of(&folder, window, cx);
    }

    pub(super) fn open_insight_of(
        &mut self,
        folder: &AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.with_files(window, cx, |files, window, cx| {
            files.open_insight(folder, window, cx);
        });
    }

    pub(super) fn on_repository_event(
        &mut self,
        view: &Entity<RepositoryView>,
        event: &RepositoryEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Only on the way through the list.
        if let RepositoryEvent::Commit(_, Choice::Moved)
        | RepositoryEvent::Change(_, _, Choice::Moved) = event
        {
            return;
        }
        if let Some(root) = view.read(cx).root(cx).cloned() {
            self.with_files(window, cx, |files, window, cx| {
                files.follow_repository(root, event, window, cx);
            });
        }
    }

    /// The name of the folder, the choice between the parts, and the one in front.
    pub(super) fn geode_sidebar(
        &self,
        geode: &Geode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let filled = StyleRefinement::default().size_full();
        let side = self.side_of(geode, cx);
        let body = match side {
            SidePart::Files => geode.tree.clone().cached(filled).into_any_element(),
            SidePart::Changes | SidePart::History => {
                geode.repository.clone().cached(filled).into_any_element()
            }
        };
        let beside = cx.strata().panes.beside_sidebar();
        let picker = self.geode_picker(&geode.folder, window, cx);
        let menu = side_menu(side, geode.tree.entity_id(), &cx.weak_entity(), window, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().flex_none().pr(beside).child(picker))
            .child(menu)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .pt(space::TIGHT)
                    .pr(beside)
                    .child(body),
            )
            .into_any_element()
    }
}

/// Prepares the view of the repository for a part of the sidebar.
pub(super) fn show_part(view: &Entity<RepositoryView>, side: SidePart, cx: &mut App) {
    let part = match side {
        SidePart::Files => return,
        SidePart::Changes => Part::Changes,
        SidePart::History => Part::History,
    };
    view.update(cx, |view, cx| view.show(part, cx));
}
