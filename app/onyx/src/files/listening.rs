//! Connects what is in a tab with everything around it.

use std::rc::Rc;

use gpui_kit::{AppContext as _, Context, Entity, SharedString, Window};
use onyx_core::AbsPath;

use super::tools::folder_tools;
use super::{Files, FilesEvent, Links, Place, player_tools, viewer_tools};
use crate::aside::{Aside, AsideEvent};
use crate::tab::{TabView, name_of};
use crate::versions::Versioned;
use crate::visiting::TitleChanged;
use crate::{begun, menu, thumbnails};

impl Files {
    /// Connects the view in a tab with everything else.
    pub(super) fn listen(
        &mut self,
        tab: &Entity<TabView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (mut versions, mut aside) = (None, None);
        let events = match tab.read(cx) {
            TabView::Folder(view) => {
                let view = view.clone();
                let (memory, cut) = (self.memory.clone(), Rc::clone(&self.cut));
                view.update(cx, |view, cx| {
                    view.set_menu(menu::fill(cx.weak_entity(), memory));
                    view.set_cut(cut, cx);
                    view.set_tools(folder_tools());
                    view.set_pictures(thumbnails::source(cx), cx);
                });
                begun::follow(&view, cx);
                versions = Some(Versioned::files(&view, &self.repositories, cx));
                let apps = self.apps.service();
                let tabs = cx.weak_entity();
                let beside = cx.new(|cx| Aside::new(&view, tabs, apps, window, cx));
                cx.subscribe(&beside, |_, _, AsideEvent(wanted), cx| {
                    cx.emit(FilesEvent::PropertiesWanted(wanted.clone()));
                })
                .detach();
                aside = Some(beside);
                cx.subscribe_in(&view, window, Self::on_browse_event)
            }
            TabView::File { view, .. } => {
                let view = view.clone();
                let start = self.way_start();
                view.update(cx, |view, _| match start {
                    Some((folder, name)) => view.start_way_at(folder, name),
                    None => view.stand_alone(),
                });
                cx.subscribe_in(&view, window, Self::on_editor_event)
            }
            TabView::Viewer { view, .. } => {
                let view = view.clone();
                view.update(cx, |view, _| view.set_tools(viewer_tools()));
                cx.subscribe_in(&view, window, |files, view, event, window, cx| {
                    files.on_viewer_event(view, *event, window, cx);
                })
            }
            TabView::Player { view, .. } => {
                let view = view.clone();
                view.update(cx, |view, cx| {
                    view.set_tools(player_tools());
                    view.walk_through_folder(cx);
                });
                cx.subscribe_in(&view, window, |files, view, event, _, cx| {
                    files.on_player_event(view, *event, cx);
                })
            }
            TabView::Archive { view, .. } => {
                let view = view.clone();
                cx.subscribe_in(&view, window, Self::on_archive_event)
            }
            TabView::Web { view, .. } => {
                let view = view.clone();
                cx.subscribe_in(&view, window, Self::on_web_event)
            }
            TabView::Terminal(view) => {
                let view = view.clone();
                cx.subscribe_in(&view, window, Self::on_terminal_event)
            }
            TabView::Repository(view) => {
                let view = view.clone();
                // It is only a way to a file, as the diffs in other tabs are.
                cx.subscribe_in(&view, window, Self::on_file_wanted)
                    .detach();
                cx.subscribe_in(&view, window, Self::on_page_event)
            }
            TabView::History(view) => {
                let view = view.clone();
                cx.subscribe_in(&view, window, Self::on_file_wanted)
                    .detach();
                cx.subscribe_in(&view, window, Self::on_history_event)
            }
            TabView::Insight(view) => {
                let view = view.clone();
                cx.subscribe_in(&view, window, Self::on_insight_event)
            }
            TabView::Usage { view, .. } => {
                let view = view.clone();
                self.follow_drives(&view, cx);
                cx.subscribe_in(&view, window, Self::on_usage_event)
            }
            TabView::Changes { view, .. } => {
                let view = view.clone();
                cx.subscribe_in(&view, window, Self::on_changes_event)
            }
            TabView::Visit(view) => {
                let view = view.clone();
                cx.subscribe(&view, |files, _, TitleChanged, cx| {
                    files.workspace.update(cx, |_, cx| cx.notify());
                })
            }
            // Its buttons are commands, which the window hears.
            TabView::Start(_) => return,
        };
        let links = Links {
            _events: events,
            versions,
            aside,
        };
        self.links.insert(tab.entity_id(), links);
    }

    /// Where the way to a file begins, and what that place is called.
    fn way_start(&self) -> Option<(AbsPath, SharedString)> {
        match &self.place {
            Place::Explorer => self.home.clone().map(|home| (home, "Home".into())),
            Place::Geode(folder) => Some((folder.clone(), name_of(folder))),
        }
    }
}
