//! Opens files that are looked at, such as pictures, and finds the view for each file.

use gpui_kit::assets::IconName;
use gpui_kit::{App, AppContext as _, Context, Entity, Task, Window};
use onyx_apps_ui::OpenWith;
use onyx_core::AbsPath;
use onyx_player_ui::{PlayerTool, PlayerView};
use onyx_preview_ui::{TalkStep, ViewerEvent, ViewerTool, ViewerView};
use onyx_properties_ui::ShowProperties;
use onyx_web::Address;
use onyx_workbench::TabContent;

use super::web::{self, Quiet};
use super::{Files, FilesEvent};
use crate::own_app::View;
use crate::sharing;
use crate::tab::TabView;

impl Files {
    /// Opens a file as people expect: in Onyx if it has a view for it, unless the user has
    /// chosen another app, and else with that. Which it is only the disk knows.
    pub(crate) fn open_file(&mut self, file: AbsPath, window: &Window, cx: &mut Context<Self>) {
        // The first of two clicks only wanted to look.
        self.peeking = Task::ready(());
        self.with_view(
            file,
            window,
            cx,
            |files, file, view, window, cx| match view {
                Some(view) => files.open_in(view, file, window, cx),
                None => cx.open_with_system(file.as_path()),
            },
        );
    }

    /// The same in a new tab, but the one in front stays there.
    pub(super) fn open_file_behind(
        &mut self,
        file: AbsPath,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.with_view(file, window, cx, |files, file, view, window, cx| {
            let Some(view) = view else {
                return cx.open_with_system(file.as_path());
            };
            if view == View::Page && Self::uses_outside(cx) {
                return web::open_outside(&Address::File(file), cx);
            }
            if files.tab_in(view, &file, cx).is_none() {
                let mut content = files.view_of(view, file, window, cx);
                content.keep();
                let tab = cx.new(|_| content);
                files.listen(&tab, window, cx);
                files.change(window, cx, |workspace| {
                    workspace.focused_mut().tabs.open_behind(tab);
                });
            }
        });
    }

    /// Shows the tab for the talk of somebody else. There is one, which begins again when a
    /// visit is over.
    pub(crate) fn join_presentation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut tabs = self.tabs(cx).into_iter();
        if let Some(tab) = tabs.find(|tab| tab.read(cx).visit().is_some()) {
            return self.show(&tab, window, cx);
        }
        let folder = self.folder(cx);
        self.open_in_front(&TabContent::Visit(folder), window, cx);
    }

    /// Opens files in Onyx, because the user has picked it among the apps.
    pub(crate) fn open_here(
        files: impl IntoIterator<Item = AbsPath>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let files: Vec<_> = files.into_iter().collect();
        let looked = cx.background_spawn(async move {
            let with_view = |file| View::of(&file).map(|view| (view, file));
            files.into_iter().filter_map(with_view).collect::<Vec<_>>()
        });
        cx.spawn_in(window, async move |files, cx| {
            let found = looked.await;
            // Fails when the window has closed.
            let _ = files.update_in(cx, |files, window, cx| {
                for (view, file) in found {
                    let view = Self::page_or(view, &file, Quiet::No, cx);
                    files.open_in(view, file, window, cx);
                }
            });
        })
        .detach();
    }

    /// Finds the usual view of a file and goes on with that.
    fn with_view(
        &self,
        file: AbsPath,
        window: &Window,
        cx: &mut Context<Self>,
        go_on: impl FnOnce(&mut Self, AbsPath, Option<View>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let (apps, looked) = (self.apps.clone(), file.clone());
        let view = cx.background_spawn(async move { apps.usual_view(&looked) });
        cx.spawn_in(window, async move |files, cx| {
            let view = view.await;
            // Fails when the window has closed.
            let _ = files.update_in(cx, |files, window, cx| {
                let view = view.map(|view| Self::page_or(view, &file, Quiet::No, cx));
                go_on(files, file, view, window, cx);
            });
        })
        .detach();
    }

    /// Shows a file to stay: in the tab that has it, in place of one that only passes by, or
    /// in a new one.
    pub(crate) fn open_in(
        &mut self,
        view: View,
        file: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if view == View::Page && Self::uses_outside(cx) {
            return web::open_outside(&Address::File(file), cx);
        }
        // Two editors for one file would overwrite each other.
        if let Some(tab) = self.tab_in(view, &file, cx) {
            Self::keep(&tab, cx);
            self.show(&tab, window, cx);
            Self::fetch_film(&tab, cx);
        } else {
            let mut content = self.view_of(view, file, window, cx);
            content.keep();
            let player = content.player().cloned();
            self.replace_passing(content, window, cx);
            // One that is only looked at waits to be asked.
            if let Some(player) = player {
                player.update(cx, PlayerView::start);
            }
        }
    }

    /// The tab that shows a file in this way.
    pub(super) fn tab_in(&self, view: View, file: &AbsPath, cx: &App) -> Option<Entity<TabView>> {
        let has = |tab: &Entity<TabView>| {
            let tab = tab.read(cx);
            match view {
                View::Text => tab.editor().is_some_and(|it| it.read(cx).path() == file),
                View::Picture => tab.viewer().is_some_and(|it| it.read(cx).path() == file),
                View::Page => {
                    let page = tab.web();
                    page.is_some_and(|it| it.read(cx).file().as_ref() == Some(file))
                }
                View::Archive => tab.archive().is_some_and(|it| it.read(cx).path() == file),
                View::Film => tab.player().is_some_and(|it| it.read(cx).path() == file),
            }
        };
        self.tabs(cx).into_iter().find(has)
    }

    pub(super) fn on_viewer_event(
        &mut self,
        viewer: &Entity<ViewerView>,
        event: ViewerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ViewerEvent::TextWanted => {
                let file = viewer.read(cx).path().clone();
                self.open_in(View::Text, file, window, cx);
            }
            // The tab says something else now, and is remembered with it.
            ViewerEvent::FileChanged => self.workspace.update(cx, |_, cx| cx.notify()),
            ViewerEvent::Talk(step) => {
                let mut tabs = self.tabs(cx).into_iter();
                let Some(tab) = tabs.find(|tab| tab.read(cx).viewer() == Some(viewer)) else {
                    return;
                };
                match step {
                    // Nothing may take its place now.
                    TalkStep::Began => {
                        Self::keep(&tab, cx);
                        if let Some(talk) = viewer.read(cx).talk(cx) {
                            sharing::follow(talk, cx);
                        }
                    }
                    TalkStep::SpeakerWanted => cx.emit(FilesEvent::TabWanted(tab)),
                    TalkStep::Ended => {}
                }
                self.workspace.update(cx, |_, cx| cx.notify());
            }
            // Those come from the quick preview, which is in no tab.
            ViewerEvent::StepWanted(_) | ViewerEvent::OpenWanted | ViewerEvent::Closed => {}
        }
    }
}

/// Lets the user choose an app, where the system lists them.
pub(crate) fn open_with() -> Option<ViewerTool> {
    onyx_apps::CAN_BE_LISTED.then(|| ViewerTool {
        icon: IconName::AppWindow,
        words: "Open with…",
        action: Box::new(OpenWith),
    })
}

/// The same buttons for the player.
pub(crate) fn player_tools() -> Vec<PlayerTool> {
    let tools = viewer_tools().into_iter().map(|tool| PlayerTool {
        icon: tool.icon,
        words: tool.words,
        action: tool.action,
    });
    tools.collect()
}

/// The buttons of a viewer that belong to other slices.
pub(crate) fn viewer_tools() -> Vec<ViewerTool> {
    let with = open_with();
    let properties = ViewerTool {
        icon: IconName::Info,
        words: "Properties",
        action: Box::new(ShowProperties),
    };
    with.into_iter().chain([properties]).collect()
}
