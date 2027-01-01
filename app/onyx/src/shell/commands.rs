//! Connects the commands for tabs, panes and the sidebar.
//!
//! They work wherever the focus is, so they are handled at the root of the
//! window.

use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Focusable as _, Window};
use onyx_core::AbsPath;
use onyx_editor_ui::EditText;
use onyx_git_ui::{OpenInsight, OpenRepository, ShowHistory};
use onyx_places_ui::TogglePin;
use onyx_preview_ui::TogglePreview;
use onyx_terminal::{OpenHere, Settings};
use onyx_terminal_ui::OpenShell;
use onyx_ui::ActiveSettings as _;
use onyx_workbench::{Side, Workspace};
use onyx_workbench_ui::{
    CloseTab, FocusSidebar, MoveTabBack, MoveTabForward, NewTab, NextPane, NextTab, PreviousPane,
    PreviousTab, ReopenTab, SelectTab, SplitDown, SplitRight, ToggleSidebar,
};

use super::Shell;
use crate::files::Files;
use crate::settings::{OpenSettings, Page, ShowShortcuts};
use crate::tab::TabView;
use crate::terminal::{OpenTerminal, Terminal};
use crate::usage::OpenUsage;
use crate::visiting::JoinPresentation;
use crate::web::{OpenBrowser, ViewAsPage};

type Tabs = Workspace<Entity<TabView>>;

impl Shell {
    fn close_tab(&mut self, _: &CloseTab, window: &mut Window, cx: &mut Context<Self>) {
        // Closes what is on top, not a tab hidden behind it.
        if self.has_dialog() && !self.questions.read(cx).asks() {
            self.close_dialog(window, cx);
        } else {
            self.with_files(window, cx, Files::close_current_tab);
        }
    }

    /// The chosen folder, or the one on screen.
    pub(super) fn folder_in_question(&self, window: &Window, cx: &Context<Self>) -> AbsPath {
        let files = self.files.read(cx);
        if let Some(geode) = &self.geode {
            let tree = geode.tree.read(cx);
            let in_tree = tree.focus_handle(cx).contains_focused(window, cx);
            return if in_tree {
                tree.folder()
            } else {
                tree.root().clone()
            };
        }
        let chosen = files
            .view(cx)
            .and_then(|view| view.read(cx).chosen_folder());
        chosen.unwrap_or_else(|| files.folder(cx))
    }

    /// Opens a terminal where the user wants to have them.
    fn open_shell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match cx.settings::<Settings>().open_here {
            OpenHere::Tab => {
                let folder = self.folder_in_question(window, cx);
                self.with_files(window, cx, |files, window, cx| {
                    files.open_shell(folder, window, cx);
                });
            }
            OpenHere::Other => self.open_terminal(window, cx),
        }
    }

    /// Finding and starting a program takes a moment, so it happens elsewhere.
    fn open_terminal(&mut self, window: &Window, cx: &mut Context<Self>) {
        let folder = self.folder_in_question(window, cx);
        let open: Terminal = match cx.settings::<Settings>().other_terminal {
            Some(program) => {
                Arc::new(move |folder| onyx_platform::open_terminal_with(&program, folder))
            }
            None => self.terminal.clone(),
        };
        let opened = cx.background_spawn(async move { open(&folder) });
        let transfers = self.transfers.downgrade();
        cx.spawn(async move |_, cx| {
            if let Err(error) = opened.await {
                // Fails when the window has closed.
                let _ = transfers.update(cx, |model, cx| {
                    let line = format!("{error}.");
                    model.report("The terminal could not be opened", line, cx);
                });
            }
        })
        .detach();
    }

    /// Pins the folder, or takes it away again.
    fn toggle_pin(&mut self, window: &Window, cx: &mut Context<Self>) {
        let folder = self.folder_in_question(window, cx);
        self.places
            .update(cx, |places, cx| places.toggle_pin(&folder, cx));
    }

    fn arrange(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Tabs),
    ) {
        self.with_files(window, cx, |files, window, cx| {
            files.change(window, cx, change);
        });
    }

    pub(super) fn with_commands<E: InteractiveElement>(frame: E, cx: &mut Context<Self>) -> E {
        /// Commands that only rearrange what is open.
        macro_rules! arranges {
            ($frame:expr, $($action:ident => $change:expr;)*) => {
                $frame$(.on_action(cx.listener(|shell, _: &$action, window, cx| {
                    shell.arrange(window, cx, $change);
                })))*
            };
        }
        let frame = arranges!(frame,
            NextTab => |folders| folders.focused_mut().tabs.select_next();
            PreviousTab => |folders| folders.focused_mut().tabs.select_previous();
            MoveTabForward => |folders| folders.move_current(true);
            MoveTabBack => |folders| folders.move_current(false);
            NextPane => |folders| folders.focus_step(1);
            PreviousPane => |folders| folders.focus_step(-1);
        );
        frame
            .on_action(cx.listener(Self::close_tab))
            .on_action(cx.listener(Self::choose_app))
            .on_action(cx.listener(Self::ask_for_properties))
            .on_action(cx.listener(|shell, _: &EditText, window, cx| {
                shell.edit_chosen(window, cx);
            }))
            .on_action(cx.listener(|shell, _: &ViewAsPage, window, cx| {
                shell.view_chosen_as_page(window, cx);
            }))
            .on_action(cx.listener(|shell, tab: &SelectTab, window, cx| {
                shell.arrange(window, cx, |folders| {
                    let tabs = &mut folders.focused_mut().tabs;
                    tabs.select(tab.0.unwrap_or(tabs.count() - 1));
                });
            }))
            .on_action(cx.listener(|shell, _: &NewTab, window, cx| {
                shell.with_files(window, cx, Files::new_tab);
            }))
            .on_action(cx.listener(|shell, _: &ReopenTab, window, cx| {
                shell.with_files(window, cx, Files::reopen_tab);
            }))
            .on_action(cx.listener(|shell, _: &SplitRight, window, cx| {
                shell.with_files(window, cx, |files, window, cx| {
                    files.split(Side::Right, window, cx);
                });
            }))
            .on_action(cx.listener(|shell, _: &SplitDown, window, cx| {
                shell.with_files(window, cx, |files, window, cx| {
                    files.split(Side::Bottom, window, cx);
                });
            }))
            .on_action(cx.listener(|shell, _: &OpenSettings, window, cx| {
                shell.open_settings(None, window, cx);
            }))
            .on_action(cx.listener(|shell, _: &ShowShortcuts, window, cx| {
                shell.open_settings(Some(Page::Shortcuts), window, cx);
            }))
            .on_action(cx.listener(|shell, _: &TogglePin, window, cx| {
                shell.toggle_pin(window, cx);
            }))
            .on_action(cx.listener(|shell, _: &OpenShell, window, cx| {
                shell.open_shell(window, cx);
            }))
            .on_action(cx.listener(|shell, _: &OpenRepository, window, cx| {
                shell.open_repository(window, cx);
            }))
            .on_action(cx.listener(|shell, _: &OpenInsight, window, cx| {
                shell.open_insight(window, cx);
            }))
            .on_action(cx.listener(|shell, _: &ShowHistory, window, cx| {
                shell.show_history(window, cx);
            }))
            .on_action(cx.listener(|shell, _: &JoinPresentation, window, cx| {
                shell.with_files(window, cx, Files::join_presentation);
            }))
            .on_action(cx.listener(|shell, _: &OpenBrowser, window, cx| {
                shell.with_files(window, cx, Files::open_browser);
            }))
            .on_action(cx.listener(|shell, _: &OpenUsage, window, cx| {
                shell.with_files(window, cx, Files::open_usage);
            }))
            .on_action(cx.listener(|shell, _: &OpenTerminal, window, cx| {
                shell.open_terminal(window, cx);
            }))
            .on_action(cx.listener(|shell, _: &ToggleSidebar, _, cx| shell.toggle_sidebar(cx)))
            .on_action(cx.listener(|shell, _: &TogglePreview, window, cx| {
                shell.with_files(window, cx, Files::toggle_preview);
            }))
            .on_action(cx.listener(|shell, _: &FocusSidebar, window, cx| {
                shell.focus_sidebar(window, cx);
            }))
    }
}
