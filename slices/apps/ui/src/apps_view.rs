//! [`AppsView`]: asks for the apps, and turns keys and clicks into a choice.

use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollStrategy, SharedString,
    Subscription, Task, UniformListScrollHandle, Window,
};
use onyx_apps::{App as Installed, AppList, AppService};
use onyx_core::{AbsPath, NonEmpty};

mod render;
#[cfg(test)]
mod tests;

/// What an app is chosen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// To open the files with it now.
    Open,
    /// To open all files of this type with it from now on.
    MakeUsual,
}

/// What the user decided. The app does it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppsEvent {
    /// Take this app.
    Chosen {
        /// What for.
        purpose: Purpose,
        /// The app.
        app: Installed,
        /// The files the dialog was opened for.
        files: NonEmpty<AbsPath>,
    },
    /// The user is done.
    Closed,
}

/// What there is to show.
enum Apps {
    /// The system has not answered yet.
    Asked,
    There(AppList),
    /// The reason in words.
    Unknown(SharedString),
}

/// The dialog, as long as it is open.
pub struct AppsView {
    files: NonEmpty<AbsPath>,
    purpose: Purpose,
    apps: Apps,
    search: Entity<InputState>,
    scroll: UniformListScrollHandle,
    /// All of the dialog, which keeps the keys from what lies behind it.
    focus: FocusHandle,
    _asking: Task<()>,
    _typing: Subscription,
}

impl EventEmitter<AppsEvent> for AppsView {}

impl Focusable for AppsView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

impl AppsView {
    /// Asks which apps can open these files.
    #[must_use]
    pub fn new(
        service: Arc<dyn AppService>,
        files: NonEmpty<AbsPath>,
        purpose: Purpose,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search for an app"));
        let typing = cx.subscribe(&search, |view, _, event, cx| match event {
            InputEvent::Change => view.find(cx),
            InputEvent::PressEnter { .. } => view.choose_marked(cx),
            InputEvent::Focus | InputEvent::Blur => {}
        });
        Self {
            _asking: Self::ask(service, files.clone(), cx),
            files,
            purpose,
            apps: Apps::Asked,
            search,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            _typing: typing,
        }
    }

    /// The files are looked at to learn their type. A thread of its own does it,
    /// because a drive that is gone may never answer.
    fn ask(
        service: Arc<dyn AppService>,
        files: NonEmpty<AbsPath>,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let (sender, answer) = async_channel::bounded(1);
        let thread = std::thread::Builder::new().name("apps".into());
        let asking = thread.spawn(move || {
            // Nobody listens any more if the dialog was closed.
            let _ = sender.send_blocking(service.offer(&files));
        });
        if let Err(error) = asking {
            log::warn!("nobody looks for apps: {error}");
        }
        cx.spawn(async move |view, cx| {
            let apps = match answer.recv().await {
                Ok(Ok(offer)) => Apps::There(AppList::from(offer)),
                Ok(Err(error)) => Apps::Unknown(format!("{error}.").into()),
                Err(_) => Apps::Unknown("The apps could not be listed.".into()),
            };
            // Fails when the dialog was closed.
            let _ = view.update(cx, |view, cx| {
                view.apps = apps;
                // Something may have been typed already.
                view.find(cx);
            });
        })
    }

    /// Gives the keys to the search.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |search, cx| search.focus(window, cx));
    }

    /// Whether the system has answered.
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        !matches!(self.apps, Apps::Asked)
    }

    fn list(&self) -> Option<&AppList> {
        match &self.apps {
            Apps::There(list) => Some(list),
            Apps::Asked | Apps::Unknown(_) => None,
        }
    }

    fn find(&mut self, cx: &mut Context<Self>) {
        let text = self.search.read(cx).value();
        self.change(cx, |list| list.search(&text));
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        self.change(cx, |list| list.step(by));
    }

    fn change(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut AppList)) {
        if let Apps::There(list) = &mut self.apps {
            change(list);
            let marked = list.marked();
            self.scroll.scroll_to_item(marked, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    fn choose_marked(&self, cx: &mut Context<Self>) {
        if let Some(list) = self.list() {
            self.choose(list.marked(), cx);
        }
    }

    /// The list may have become shorter since it was drawn.
    fn choose(&self, position: usize, cx: &mut Context<Self>) {
        if let Some((_, app)) = self.list().and_then(|list| list.get(position)) {
            let (app, files) = (app.clone(), self.files.clone());
            let purpose = self.purpose;
            cx.emit(AppsEvent::Chosen {
                purpose,
                app,
                files,
            });
        }
    }

    /// What the dialog is about.
    fn title(&self) -> SharedString {
        match (self.files.count(), self.files.first().name()) {
            (1, Some(name)) if self.purpose == Purpose::MakeUsual => {
                format!("Always open files like “{}” with", name.display()).into()
            }
            _ if self.purpose == Purpose::MakeUsual => "Always open such files with".into(),
            (1, Some(name)) => format!("Open “{}” with", name.display()).into(),
            (1, None) => "Open with".into(),
            (count, _) => format!("Open {count} items with").into(),
        }
    }
}
