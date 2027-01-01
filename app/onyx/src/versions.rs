//! Brings what git knows to the views that show files.
//!
//! The `git` slice follows repositories, and the views draw marks. Neither knows the
//! other, and no view waits: it shows its files, and is told about them later.

use std::rc::Rc;

use gpui_kit::{App, AppContext as _, Entity, Subscription};
use onyx_browse_ui::BrowseView;
use onyx_core::{AbsPath, Marks};
use onyx_geode_ui::TreeView;
use onyx_git::Looks;
use onyx_git_ui::{FolderModel, Repositories};
use onyx_ui::{ActiveSettings as _, follow_settings_everywhere};

/// Keeps the marks of one view current, for as long as this is kept.
pub(crate) struct Versioned {
    folder: Entity<FolderModel>,
    _changes: [Subscription; 2],
}

impl Versioned {
    /// For the files in a tab.
    pub(crate) fn files(
        view: &Entity<BrowseView>,
        repositories: &Entity<Repositories>,
        cx: &mut App,
    ) -> Self {
        let folder = view.read(cx).folder().clone();
        let view = view.downgrade();
        Self::follow(folder, repositories, cx, move |marks, are_wanted, cx| {
            let marks = marks.filter(|_| are_wanted);
            // Fails only while the tab closes.
            let _ = view.update(cx, |view, cx| view.set_marks(marks, cx));
        })
    }

    /// For the tree of Geode, which shows what is ignored even without marks.
    pub(crate) fn tree(
        view: &Entity<TreeView>,
        repositories: &Entity<Repositories>,
        cx: &mut App,
    ) -> Self {
        let folder = view.read(cx).root().clone();
        let view = view.downgrade();
        Self::follow(folder, repositories, cx, move |marks, are_wanted, cx| {
            // Fails only while Geode closes.
            let _ = view.update(cx, |view, cx| view.set_marks(marks, are_wanted, cx));
        })
    }

    fn follow(
        folder: AbsPath,
        repositories: &Entity<Repositories>,
        cx: &mut App,
        show: impl Fn(Option<Marks>, bool, &mut App) + 'static,
    ) -> Self {
        let repositories = repositories.clone();
        let folder = cx.new(|cx| FolderModel::new(folder, repositories, cx));
        let show = Rc::new(show);
        let show_now = move |folder: &Entity<FolderModel>, cx: &mut App| {
            let are_wanted = cx.settings::<Looks>().marks;
            let marks = folder.read(cx).marks(cx);
            show(marks, are_wanted, cx);
        };
        let (again, model) = (show_now.clone(), folder.downgrade());
        let changes = [
            cx.observe(&folder, move |folder, cx| show_now(&folder, cx)),
            follow_settings_everywhere::<Looks>(cx, move |_, cx| {
                if let Some(folder) = model.upgrade() {
                    again(&folder, cx);
                }
            }),
        ];
        Self {
            folder,
            _changes: changes,
        }
    }

    /// The view shows another folder now.
    pub(crate) fn go_to(&self, folder: AbsPath, cx: &mut App) {
        self.folder.update(cx, |model, cx| model.go_to(folder, cx));
    }

    /// The top folder of the repository, if there is one.
    pub(crate) fn root(&self, cx: &App) -> Option<AbsPath> {
        self.folder.read(cx).root(cx).cloned()
    }

    /// The user asked to look again.
    pub(crate) fn refresh(&self, cx: &mut App) {
        self.folder.update(cx, FolderModel::refresh);
    }

    /// The view comes on screen, or the window to the front. A repository may have
    /// been made meanwhile.
    pub(crate) fn look_again(&self, cx: &mut App) {
        self.folder.update(cx, FolderModel::look_again);
    }
}
