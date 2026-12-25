//! One folder in Geode with its views: its tree in the sidebar, and its tabs.

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Subscription, Window};
use onyx_core::AbsPath;
use onyx_geode_ui::TreeView;
use onyx_workbench::Geode as Left;

use super::{Shell, chrome};
use crate::files::{Files, Place};
use crate::menu;
use crate::versions::Versioned;

/// A folder in Geode. Clones share everything.
#[derive(Clone)]
pub(super) struct Geode {
    pub(super) folder: AbsPath,
    pub(super) tree: Entity<TreeView>,
    pub(super) files: Entity<Files>,
    versions: Rc<Versioned>,
    _events: Rc<Subscription>,
}

impl Geode {
    /// It comes on screen, or the window to the front.
    pub(super) fn look_again(&self, cx: &mut App) {
        self.versions.look_again(cx);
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
        } = left;
        let tree = cx.new(|cx| {
            let mut tree = TreeView::new(folder.clone(), unfolded, window, cx);
            tree.set_menu(menu::fill_tree(cx.weak_entity()));
            tree.set_cut(Rc::clone(self.transfers.read(cx).cut()), cx);
            tree
        });
        let chrome = chrome::chrome(&cx.weak_entity());
        let files = cx.new(|cx| {
            let (home, program) = (self.home.clone(), self.program.clone());
            let (place, memory) = (Place::Geode(folder.clone()), self.memory.clone());
            let repositories = self.repositories.clone();
            Files::new(
                place,
                &tabs,
                home,
                memory,
                program,
                repositories,
                chrome,
                window,
                cx,
            )
        });
        Geode {
            _events: Rc::new(cx.subscribe_in(&tree, window, Self::on_tree_event)),
            versions: Rc::new(Versioned::tree(&tree, &self.repositories, cx)),
            folder,
            tree,
            files,
        }
    }
}
