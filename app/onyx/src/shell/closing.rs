//! Closes tabs and the window, but never loses anything without asking.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Task, Window};
use onyx_transfer_ui::TransferModel;

use super::Shell;
use super::dialog::Content;
use crate::closing::{ClosingAnswer, ClosingView};
use crate::files::losses;
use crate::tab::TabView;

/// What the user wants to close.
#[derive(Clone)]
pub(super) enum Leaving {
    Tab(Entity<TabView>),
    /// Back to the explorer.
    Geode,
    Window,
}

impl Shell {
    /// Closes the window, unless something would be lost. Then the user is asked.
    pub(super) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close(window, cx) {
            window.remove_window();
        }
    }

    /// Whether the window can close now. If not, it asks.
    pub(super) fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // The jobs come first, since they go on while the user thinks.
        if self.transfers.read(cx).is_busy() {
            self.transfers.update(cx, TransferModel::leave);
            return false;
        }
        !self.ask_before(Leaving::Window, window, cx)
    }

    /// Asks if something would be lost. Tells whether it does.
    pub(super) fn ask_before(
        &mut self,
        leaving: Leaving,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let losses = losses(&self.leaving_tabs(&leaving, cx), cx);
        if losses.is_empty() {
            return false;
        }
        let view = cx.new(|cx| ClosingView::new(losses, cx));
        view.update(cx, |view, cx| view.focus(window, cx));
        let events = cx.subscribe_in(&view, window, move |shell, _, answer, window, cx| {
            shell.close_dialog(window, cx);
            match answer {
                ClosingAnswer::Stay => {}
                ClosingAnswer::Lose => shell.leave(&leaving, window, cx),
                ClosingAnswer::Save => shell.save_and_leave(leaving.clone(), window, cx),
            }
        });
        self.show_dialog(Content::Closing(view), events, window, cx);
        true
    }

    fn leaving_tabs(&self, leaving: &Leaving, cx: &Context<Self>) -> Vec<Entity<TabView>> {
        match leaving {
            Leaving::Tab(tab) => vec![tab.clone()],
            Leaving::Geode => self.files.read(cx).tabs(cx),
            Leaving::Window => {
                let all = self.all_files().into_iter();
                all.flat_map(|files| files.read(cx).tabs(cx)).collect()
            }
        }
    }

    /// The user has decided.
    fn leave(&mut self, leaving: &Leaving, window: &mut Window, cx: &mut Context<Self>) {
        match leaving {
            Leaving::Tab(tab) => {
                self.files
                    .update(cx, |files, cx| files.close_anyway(tab, window, cx));
            }
            Leaving::Geode => self.leave_geode(window, cx),
            Leaving::Window => window.remove_window(),
        }
    }

    /// Closes only if every text is safe. Otherwise the first that is not comes to
    /// the front, and says why.
    fn save_and_leave(&self, leaving: Leaving, window: &mut Window, cx: &mut Context<Self>) {
        let tabs = self.leaving_tabs(&leaving, cx);
        let editors = tabs.into_iter().filter_map(|tab| {
            let editor = tab.read(cx).editor()?.clone();
            editor.read(cx).is_unsaved(cx).then_some((tab, editor))
        });
        let editors: Vec<_> = editors.collect();
        let saving: Vec<(Entity<TabView>, Task<bool>)> = editors
            .into_iter()
            .map(|(tab, editor)| {
                let saving = editor.update(cx, |editor, cx| editor.save(window, cx));
                (tab, saving)
            })
            .collect();
        cx.spawn_in(window, async move |shell, cx| {
            let mut stuck = None;
            for (tab, saving) in saving {
                if !saving.await {
                    stuck.get_or_insert(tab);
                }
            }
            // Fails when the window has closed.
            let _ = shell.update_in(cx, |shell, window, cx| match stuck {
                Some(tab) => {
                    // The texts of Geode are saved by now, or one of them would be
                    // the first.
                    if !shell.files.read(cx).tabs(cx).contains(&tab) {
                        shell.leave_geode(window, cx);
                    }
                    let files = shell.files.clone();
                    files.update(cx, |files, cx| files.show(&tab, window, cx));
                }
                None => shell.leave(&leaving, window, cx),
            });
        })
        .detach();
    }
}
