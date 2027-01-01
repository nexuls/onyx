//! One folder in Geode with its views: the parts of the sidebar, and its tabs.

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Subscription, Window};
use onyx_core::AbsPath;
use onyx_geode_ui::TreeView;
use onyx_git_ui::{Ground, RepositoryView};
use onyx_workbench::Geode as Left;

use super::geode_sidebar::show_part;
use super::{Shell, chrome};
use crate::files::{Files, Place, Supplies};
use crate::menu;
use crate::versions::Versioned;

/// A folder in Geode. Clones share everything.
#[derive(Clone)]
pub(super) struct Geode {
    pub(super) folder: AbsPath,
    pub(super) tree: Entity<TreeView>,
    pub(super) files: Entity<Files>,
    /// The changes and the history, for the other parts of the sidebar.
    pub(super) repository: Entity<RepositoryView>,
    versions: Rc<Versioned>,
    _events: Rc<[Subscription; 2]>,
}

impl Geode {
    /// It comes on screen, or the window to the front.
    pub(super) fn look_again(&self, cx: &mut App) {
        self.versions.look_again(cx);
        self.repository.update(cx, |view, cx| view.look_again(cx));
    }
}

impl Shell {
    /// Opens the views, with everything as it was left.
    pub(super) fn make_geode(
        &self,
        left: Left,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Geode {
        let Left {
            folder,
            tabs,
            unfolded,
            side,
        } = left;
        let tree = cx.new(|cx| {
            let mut tree = TreeView::new(folder.clone(), unfolded, window, cx);
            tree.set_menu(menu::fill_tree(cx.weak_entity()));
            tree.set_cut(Rc::clone(self.transfers.read(cx).cut()), cx);
            tree
        });
        let chrome = chrome::chrome(&cx.weak_entity(), Place::Geode(folder.clone()));
        let files = cx.new(|cx| {
            let supplies = Supplies {
                home: self.home.clone(),
                memory: self.memory.clone(),
                shell: self.program.clone(),
                repositories: self.repositories.clone(),
                places: self.places.clone(),
                apps: self.apps.clone(),
            };
            Files::new(
                Place::Geode(folder.clone()),
                &tabs,
                supplies,
                chrome,
                window,
                cx,
            )
        });
        let repository = cx.new(|cx| {
            let repositories = self.repositories.clone();
            RepositoryView::new(folder.clone(), repositories, Ground::Base, window, cx)
        });
        show_part(&repository, side, cx);
        Geode {
            _events: Rc::new([
                cx.subscribe_in(&tree, window, Self::on_tree_event),
                cx.subscribe_in(&repository, window, Self::on_repository_event),
            ]),
            repository,
            versions: Rc::new(Versioned::tree(&tree, &self.repositories, cx)),
            folder,
            tree,
            files,
        }
    }
}
