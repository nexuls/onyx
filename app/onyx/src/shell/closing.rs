//! Closes tabs and the window, and lets git change files that are open, but never loses
//! anything without asking.

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Task, Window};
use onyx_transfer_ui::TransferModel;

use onyx_core::AbsPath;
use onyx_git::Action;
use onyx_updates::Restart;
use onyx_updates_ui::UpdateModel;

use super::Shell;
use super::dialog::Content;
use super::updates::AfterEnd;
use crate::closing::{ClosingAnswer, ClosingView, Occasion};
use crate::files::losses;
use crate::tab::TabView;

/// What the user wants, and what text may not survive.
#[derive(Clone)]
pub(super) enum Leaving {
    Tab(Entity<TabView>),
    /// One folder in Geode.
    Geode(AbsPath),
    Window,
    /// The window closes as soon as a new version of Onyx is in place.
    Update,
    /// It closes now, and Onyx starts again.
    Restart(Restart),
    /// Nothing closes, but git changes files in this folder.
    Files(AbsPath, Action),
}

impl Shell {
    /// Lets the desktop close the window only if nothing would be lost.
    pub(super) fn ask_before_closing(window: &Window, cx: &Context<Self>) {
        let shell = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let may_close = shell.update(cx, |shell, cx| shell.may_close(window, cx));
            may_close.unwrap_or(true)
        });
    }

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
        self.keep_texts(&leaving, window, cx);
        let losses = losses(&self.leaving_tabs(&leaving, cx), cx);
        if losses.is_empty() {
            return false;
        }
        let occasion = match leaving {
            Leaving::Tab(_)
            | Leaving::Geode(_)
            | Leaving::Window
            | Leaving::Update
            | Leaving::Restart(_) => Occasion::Closing,
            Leaving::Files(..) => Occasion::Rewriting,
        };
        let view = cx.new(|cx| ClosingView::new(losses, occasion, cx));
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

    /// Texts outside of the tabs come into some, where they are not overlooked.
    fn keep_texts(&self, leaving: &Leaving, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_text_of_card(window, cx);
        let below = match leaving {
            Leaving::Tab(_) => return,
            Leaving::Geode(_) | Leaving::Window | Leaving::Update | Leaving::Restart(_) => None,
            Leaving::Files(root, _) => Some(root),
        };
        for files in self.all_files() {
            files.update(cx, |files, cx| {
                files.keep_texts(window, cx, |path| {
                    below.is_none_or(|root| path.is_below(root))
                });
            });
        }
    }

    fn leaving_tabs(&self, leaving: &Leaving, cx: &Context<Self>) -> Vec<Entity<TabView>> {
        match leaving {
            Leaving::Tab(tab) => vec![tab.clone()],
            Leaving::Geode(folder) => {
                let files = self.files_of(folder);
                files.map_or_else(Vec::new, |files| files.read(cx).tabs(cx))
            }
            Leaving::Window | Leaving::Update | Leaving::Restart(_) => self.all_tabs(cx).collect(),
            Leaving::Files(root, _) => {
                let edited = |tab: &Entity<TabView>| {
                    let editor = tab.read(cx).editor();
                    editor.is_some_and(|editor| editor.read(cx).path().is_below(root))
                };
                self.all_tabs(cx).filter(edited).collect()
            }
        }
    }

    fn all_tabs(&self, cx: &App) -> impl Iterator<Item = Entity<TabView>> {
        let all = self.all_files().into_iter();
        all.flat_map(|files| files.read(cx).tabs(cx))
    }

    /// The user has decided.
    pub(super) fn leave(&mut self, leaving: &Leaving, window: &mut Window, cx: &mut Context<Self>) {
        match leaving {
            Leaving::Tab(tab) => {
                self.files
                    .update(cx, |files, cx| files.close_anyway(tab, window, cx));
            }
            Leaving::Geode(folder) => self.drop_geode(folder, window, cx),
            Leaving::Window => window.remove_window(),
            Leaving::Update => self.updates.model.update(cx, UpdateModel::install),
            Leaving::Restart(restart) => {
                cx.set_global(AfterEnd(restart.clone()));
                window.remove_window();
            }
            Leaving::Files(root, action) => self.repositories.update(cx, |all, cx| {
                all.change_files(root, action.clone(), cx);
            }),
        }
    }

    /// Goes on only if every text is safe. Otherwise the first that is not comes to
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
                Some(tab) => shell.show_tab(&tab, window, cx),
                None => shell.leave(&leaving, window, cx),
            });
        })
        .detach();
    }
}
