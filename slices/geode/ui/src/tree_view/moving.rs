//! What keys and clicks do in the tree.

use gpui_kit::{Context, ScrollStrategy, Window};
use onyx_core::AbsPath;
use onyx_geode::Fold;
use onyx_ui::let_go_of_files;

use super::{TreeEvent, TreeView};

impl TreeView {
    /// Goes some lines up or down, at most to either end.
    pub(super) fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(last) = self.tree.lines().len().checked_sub(1) else {
            return;
        };
        let now = self.chosen.as_ref();
        let now = now.and_then(|path| self.tree.position(path));
        // The first step lands on the first line.
        let next = now.map_or(0, |now| now.saturating_add_signed(by).min(last));
        self.go_to(next, cx);
    }

    pub(super) fn go_to_end(&mut self, cx: &mut Context<Self>) {
        self.go_to(self.tree.lines().len().saturating_sub(1), cx);
    }

    pub(super) fn go_to(&mut self, position: usize, cx: &mut Context<Self>) {
        if let Some(line) = self.tree.lines().get(position) {
            self.chosen = Some(line.path.clone());
            self.scroll.scroll_to_item(position, ScrollStrategy::Top);
            cx.notify();
        }
    }

    /// How many lines fit, less one that stays in sight.
    pub(super) fn page(&self, cx: &Context<Self>) -> isize {
        let height = self.scroll.0.borrow().base_handle.bounds().size.height;
        #[allow(clippy::cast_possible_truncation, reason = "no screen is that high")]
        let lines = (height / super::line::height(cx)) as isize;
        (lines - 1).max(1)
    }

    pub(super) fn go_inside(&mut self, cx: &mut Context<Self>) {
        let Some(line) = self.line() else {
            return self.go_to(0, cx);
        };
        match line.fold {
            Fold::Leaf => {}
            Fold::Folded => self.toggle(&line.path.clone(), cx),
            Fold::Unfolded | Fold::Unreadable(_) => {
                let (path, below) = (line.path.clone(), self.tree.position(&line.path));
                let below = below.map(|position| position + 1).filter(|below| {
                    let line = self.tree.lines().get(*below);
                    line.is_some_and(|line| line.path.is_below(&path))
                });
                if let Some(below) = below {
                    self.go_to(below, cx);
                }
            }
        }
    }

    pub(super) fn go_outside(&mut self, cx: &mut Context<Self>) {
        let Some(line) = self.line() else {
            return;
        };
        let path = line.path.clone();
        if line.fold.is_open() {
            self.toggle(&path, cx);
        } else if let Some(around) = path.parent()
            && let Some(position) = self.tree.position(&around)
        {
            self.go_to(position, cx);
        }
    }

    /// Folds or unfolds a folder.
    pub(super) fn toggle(&mut self, folder: &AbsPath, cx: &mut Context<Self>) {
        if self.tree.fold(folder) {
            self.feed.close(folder.clone());
            // The keys must not act on something that is out of sight.
            if self
                .chosen
                .as_ref()
                .is_some_and(|path| path.is_below(folder))
            {
                self.chosen = Some(folder.clone());
            }
        } else if self.tree.unfold(folder) {
            self.feed.open(folder.clone());
        }
        cx.emit(TreeEvent::FoldsChanged);
        cx.notify();
    }

    pub(super) fn fold_all(&mut self, cx: &mut Context<Self>) {
        for folder in self.tree.fold_all() {
            self.feed.close(folder);
        }
        if self.line().is_none() {
            self.chosen = None;
        }
        cx.emit(TreeEvent::FoldsChanged);
        cx.notify();
    }

    /// Shows a file without leaving the tree, or unfolds a folder.
    pub(super) fn peek_chosen(&mut self, cx: &mut Context<Self>) {
        match self.chosen_file() {
            Some(file) => cx.emit(TreeEvent::FilePeeked(file)),
            None => self.open_chosen(cx),
        }
    }

    /// Opens a file, or unfolds a folder.
    pub(super) fn open_chosen(&mut self, cx: &mut Context<Self>) {
        let Some(line) = self.line() else {
            return;
        };
        let path = line.path.clone();
        match line.fold {
            Fold::Leaf => cx.emit(TreeEvent::FileOpened(path)),
            Fold::Folded | Fold::Unfolded | Fold::Unreadable(_) => self.toggle(&path, cx),
        }
    }

    /// One click shows a file, and a second one opens it. For a folder the second
    /// one does nothing, or it would undo the first.
    pub(super) fn click(
        &mut self,
        path: AbsPath,
        count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.chosen = Some(path);
        match count {
            0 | 1 => self.peek_chosen(cx),
            2 if self.chosen_file().is_some() => self.open_chosen(cx),
            _ => {}
        }
        cx.notify();
    }

    /// Escape: lets go of files, then gives up a new name, then goes back to the
    /// tabs.
    pub(super) fn step_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !let_go_of_files(window, cx) && !self.cancel_naming(window, cx) {
            cx.emit(TreeEvent::Left);
        }
    }
}
