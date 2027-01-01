//! Shows files for a moment, while the user looks through a tree.
//!
//! Such a file takes the place of the one before, so that looking at ten files
//! does not leave ten tabs. It stays once it is opened with two clicks, its tab is
//! pressed twice, or its text is changed.

use gpui_kit::{App, AppContext as _, Context, Entity, Window};
use onyx_core::AbsPath;

use super::Files;
use super::web::Quiet;
use crate::own_app::View;
use crate::tab::TabView;

impl Files {
    /// Shows a text or a picture in a tab for the moment. Nothing happens for other files, since
    /// one click must not start an app.
    pub(crate) fn peek(&mut self, file: AbsPath, window: &Window, cx: &mut Context<Self>) {
        let looked = file.clone();
        let view = cx.background_spawn(async move { View::of(&looked) });
        // Only the last file counts when the user clicks through many.
        self.peeking = cx.spawn_in(window, async move |files, cx| {
            if let Some(view) = view.await {
                // Fails when the window has closed.
                let _ = files.update_in(cx, |files, window, cx| {
                    let view = Self::page_or(view, &file, Quiet::Yes, cx);
                    files.show_passing(view, file, window, cx);
                });
            }
        });
    }

    fn show_passing(
        &mut self,
        view: View,
        file: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The keys stay where they are, usually in the tree.
        let keys = window.focused(cx);
        if let Some(tab) = self.tab_in(view, &file, cx) {
            self.show(&tab, window, cx);
        } else {
            let content = TabView::passing(view, file, self.place.around(), window, cx);
            self.replace_passing(content, window, cx);
        }
        if let Some(keys) = keys {
            window.focus(&keys, cx);
        }
    }

    /// Shows a file in place of the one that is only passing by, if there is one in
    /// the pane.
    pub(super) fn replace_passing(
        &mut self,
        content: TabView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pane = self.workspace.read(cx).workspace().focused();
        let is_passing = |tab: &&Entity<TabView>| tab.read(cx).is_passing(cx);
        let before = pane.tabs.iter().find(is_passing).cloned();
        if let Some(tab) = before {
            // The same tab with something else in it, so that nothing moves.
            tab.update(cx, |tab, cx| {
                *tab = content;
                cx.notify();
            });
            self.listen(&tab, window, cx);
            self.show(&tab, window, cx);
        } else {
            let tab = cx.new(|_| content);
            self.listen(&tab, window, cx);
            self.show_new(tab, window, cx);
        }
    }

    /// The file in this tab stays from now on.
    pub(super) fn keep(tab: &Entity<TabView>, cx: &mut App) {
        tab.update(cx, |tab, cx| {
            tab.keep();
            cx.notify();
        });
    }
}
