//! [`TreeView`]: the state of the tree.

use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::{
    AnyWindowHandle, App, Context, EventEmitter, FocusHandle, Focusable, ScrollStrategy,
    Subscription, Task, UniformListScrollHandle, Window,
};
use onyx_core::{AbsPath, Entry, Marks, NewName, NonEmpty};
use onyx_geode::{Feed, Fold, Line, Settings, Tree};
use onyx_ui::{ActiveSettings as _, FileDrop, follow_settings};

use self::menu::FillMenu;
use self::naming::Naming;

mod head;
mod line;
mod menu;
mod moving;
mod naming;
mod render;
#[cfg(test)]
mod tests;
mod versions;

/// What the app has to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeEvent {
    /// The user wants to look at a file, maybe only for a moment. The keys stay in
    /// the tree.
    FilePeeked(AbsPath),
    /// The user opened a file to work with it.
    FileOpened(AbsPath),
    /// The user wants a new file in a folder.
    NewFileWanted(AbsPath),
    /// The user wants a new folder in a folder.
    NewFolderWanted(AbsPath),
    /// The user typed a new name.
    RenameWanted {
        /// What to rename.
        item: AbsPath,
        /// Its new name.
        name: NewName,
    },
    /// The user dropped files on a folder.
    FilesDropped {
        /// What was dropped.
        files: FileDrop,
        /// The folder that takes them.
        into: AbsPath,
    },
    /// Other folders are unfolded now.
    FoldsChanged,
    /// Back to the tabs.
    Left,
}

/// The tree of one folder.
pub struct TreeView {
    tree: Tree,
    feed: Feed,
    /// What commands act on, also while it is not to be seen.
    chosen: Option<AbsPath>,
    /// The file that is on screen beside the tree.
    current: Option<AbsPath>,
    /// Something to bring into sight once its folder has been read.
    awaited: Option<AbsPath>,
    /// Something new that gets its name as soon as it is there.
    naming_next: Option<AbsPath>,
    naming: Option<Naming>,
    menu: Option<FillMenu>,
    /// Files that wait to be moved.
    cut: Rc<HashSet<AbsPath>>,
    /// What version control says about the files, if it knows them.
    marks: Option<Marks>,
    /// Whether changed files have letters and colours. What is ignored is dimmed anyway.
    has_letters: bool,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    window: AnyWindowHandle,
    #[allow(dead_code, reason = "kept because dropping it ends the task")]
    updates: Task<()>,
    _settings: Subscription,
}

impl EventEmitter<TreeEvent> for TreeView {}

impl Focusable for TreeView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TreeView {
    /// The tree of a folder, with these folders in it unfolded.
    pub fn new(
        root: AbsPath,
        unfolded: impl IntoIterator<Item = AbsPath>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut tree = Tree::new(root, unfolded);
        tree.hide(cx.settings::<Settings>().hidden);
        let (sender, news) = async_channel::unbounded();
        let feed = Feed::start(move |news| {
            // Fails only while the view closes.
            let _ = sender.send_blocking(news);
        });
        feed.open(tree.root().clone());
        for folder in tree.unfolded() {
            feed.open(folder.clone());
        }
        let updates = cx.spawn(async move |view, cx| {
            while let Ok(first) = news.recv().await {
                let told = view.update(cx, |view, cx| {
                    let before = view.tree.unfolded().count();
                    // Everything that is there already, so that a tree with many
                    // open folders appears at once.
                    let more = std::iter::from_fn(|| news.try_recv().ok());
                    for news in std::iter::once(first).chain(more) {
                        for gone in view.tree.receive(news) {
                            view.feed.close(gone);
                        }
                    }
                    view.show_awaited(cx);
                    if view.tree.unfolded().count() != before {
                        cx.emit(TreeEvent::FoldsChanged);
                    }
                    cx.notify();
                });
                if told.is_err() {
                    return;
                }
            }
        });
        let settings = follow_settings::<Settings, _>(cx, |view, cx| {
            if view.tree.hide(cx.settings::<Settings>().hidden) {
                cx.notify();
            }
        });
        Self {
            tree,
            feed,
            chosen: None,
            current: None,
            awaited: None,
            naming_next: None,
            naming: None,
            menu: None,
            cut: Rc::default(),
            marks: None,
            has_letters: true,
            // One stop for the whole tree. The arrow keys move in it.
            focus: cx.focus_handle().tab_stop(true),
            scroll: UniformListScrollHandle::new(),
            window: window.window_handle(),
            updates,
            _settings: settings,
        }
    }

    /// The folder that is shown as a tree.
    #[must_use]
    pub const fn root(&self) -> &AbsPath {
        self.tree.root()
    }

    /// The folders in it that are unfolded.
    #[must_use]
    pub fn unfolded(&self) -> Vec<AbsPath> {
        self.tree.unfolded().cloned().collect()
    }

    /// Whether the folder has been read, or cannot be.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.tree.is_known()
    }

    /// What commands act on, if something is chosen that can be seen.
    #[must_use]
    pub fn chosen(&self) -> Option<NonEmpty<AbsPath>> {
        self.line().map(|line| NonEmpty::one(line.path.clone()))
    }

    /// The chosen file, or `None` if it is a folder.
    #[must_use]
    pub fn chosen_file(&self) -> Option<AbsPath> {
        let line = self.line().filter(|line| matches!(line.fold, Fold::Leaf));
        line.map(|line| line.path.clone())
    }

    /// What is known about what is chosen.
    #[must_use]
    pub fn chosen_entry(&self) -> Option<&Entry> {
        self.line().map(|line| &*line.entry)
    }

    /// Where something new belongs: the chosen folder, the one around the chosen
    /// file, or the one that is worked in.
    #[must_use]
    pub fn folder(&self) -> AbsPath {
        let folder = self.line().and_then(|line| match line.fold {
            Fold::Leaf => line.path.parent(),
            Fold::Folded | Fold::Unfolded | Fold::Unreadable(_) => Some(line.path.clone()),
        });
        folder.unwrap_or_else(|| self.root().clone())
    }

    /// Lists everything again, for drives that do not report changes.
    pub fn refresh(&self) {
        self.feed.refresh();
    }

    /// Marks the file that is on screen, and unfolds the tree up to it.
    pub fn set_current(&mut self, file: Option<AbsPath>, cx: &mut Context<Self>) {
        if self.current == file {
            return;
        }
        self.current.clone_from(&file);
        if let Some(file) = file {
            // The arrow keys go on from there.
            self.chosen = Some(file.clone());
            self.reveal(file, cx);
        }
        cx.notify();
    }

    /// Chooses something that has just arrived. If the user made it anew, it gets
    /// its name now.
    pub fn choose(&mut self, path: AbsPath, made: bool, cx: &mut Context<Self>) {
        if !path.is_below(self.root()) {
            return;
        }
        self.chosen = Some(path.clone());
        self.naming_next = made.then(|| path.clone());
        self.reveal(path, cx);
        cx.notify();
    }

    /// Something was moved or renamed, maybe with everything in it.
    pub fn follow_move(&mut self, from: &AbsPath, to: &AbsPath, cx: &mut Context<Self>) {
        let (old, new) = self.tree.follow_move(from, to);
        let changed = !old.is_empty();
        for folder in old {
            self.feed.close(folder);
        }
        for folder in new {
            self.feed.open(folder);
        }
        for path in [&mut self.chosen, &mut self.current, &mut self.awaited] {
            if let Some(moved) = path.as_ref().and_then(|path| path.moved_along(from, to)) {
                *path = Some(moved);
            }
        }
        if changed {
            cx.emit(TreeEvent::FoldsChanged);
        }
        cx.notify();
    }

    /// Draws these files fainter, because they were cut.
    pub fn set_cut(&mut self, cut: Rc<HashSet<AbsPath>>, cx: &mut Context<Self>) {
        self.cut = cut;
        cx.notify();
    }

    fn line(&self) -> Option<&Line> {
        let position = self.tree.position(self.chosen.as_ref()?)?;
        self.tree.lines().get(position)
    }

    /// Unfolds what is around something, and brings it into sight as soon as it
    /// is there.
    fn reveal(&mut self, path: AbsPath, cx: &mut Context<Self>) {
        let new = self.tree.reveal(&path);
        if !new.is_empty() {
            for folder in new {
                self.feed.open(folder);
            }
            cx.emit(TreeEvent::FoldsChanged);
        }
        self.awaited = Some(path);
        self.show_awaited(cx);
    }

    fn show_awaited(&mut self, cx: &mut Context<Self>) {
        let position = self.awaited.as_ref();
        if let Some(position) = position.and_then(|path| self.tree.position(path)) {
            self.awaited = None;
            self.scroll.scroll_to_item(position, ScrollStrategy::Center);
        }
        self.name_awaited(cx);
    }
}
