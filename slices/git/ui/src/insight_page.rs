//! [`InsightPage`]: what the commits of a repository tell about it, in a tab (GIT-15).
//!
//! It only looks. Everything is read once for a commit and then counted from memory, off
//! this thread. When there are new commits, the old numbers stay until the new ones are
//! known.

use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollHandle, SharedString,
    Subscription, Task, UniformListScrollHandle, Window,
};
use onyx_core::AbsPath;
use onyx_git::{CommitId, Gathering, Insight, Project, Report, Repository};

use crate::folder::Whereabouts;
use crate::{FolderModel, Repositories};

mod activity;
mod charts;
mod contributors;
mod languages;
mod overview;
mod person;
mod pieces;
mod reading;
mod render;
#[cfg(test)]
mod tests;
mod words;

use charts::Charts;

/// What the page cannot do itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InsightEvent {
    /// The user wants to see the commits of a file.
    HistoryWanted(AbsPath),
}

/// A part of the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InsightPart {
    /// The most important of all others.
    #[default]
    Overview,
    /// Who wrote it.
    Contributors,
    /// What it is written in.
    Languages,
    /// When it was written, and where in it.
    Activity,
}

/// Which time counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Period {
    #[default]
    All,
    Year,
    Quarter,
    Month,
}

impl Period {
    /// How many days it goes back.
    const fn days(self) -> Option<i32> {
        match self {
            Self::All => None,
            Self::Year => Some(364),
            Self::Quarter => Some(89),
            Self::Month => Some(29),
        }
    }
}

/// By what people are ordered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Order {
    #[default]
    Commits,
    Lines,
    Latest,
}

/// How far the reading is.
#[derive(Debug, Default)]
enum Progress {
    /// Not long enough to say so.
    #[default]
    Quietly,
    /// So many commits, of all.
    Reading(usize, usize),
    Done,
    /// There is no commit yet.
    Empty,
    Failed(SharedString),
}

/// What is counted from.
struct Data {
    insight: Arc<Insight>,
    /// About everybody.
    report: Arc<Report>,
    /// About the one who is chosen among the contributors.
    person: Option<Arc<Report>>,
}

/// The overview, the people, the languages and the activity of a repository.
pub struct InsightPage {
    path: AbsPath,
    folder: Entity<FolderModel>,
    part: InsightPart,
    period: Period,
    progress: Progress,
    /// The commit that is read, or was.
    tip: Option<CommitId>,
    gathering: Option<(Gathering, Task<()>)>,
    counting: Option<Task<()>>,
    data: Option<Data>,
    project: Option<Project>,
    /// The address of who is chosen. Their place is another one after new commits.
    chosen: Option<Arc<str>>,
    order: Order,
    search: Entity<InputState>,
    people: UniformListScrollHandle,
    /// One for each part, so that each stays where it was.
    scrolls: [ScrollHandle; 5],
    charts: Charts,
    focus: FocusHandle,
    list_focus: FocusHandle,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<InsightEvent> for InsightPage {}

impl Focusable for InsightPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl InsightPage {
    /// About the repository around a folder, if there is one.
    pub fn new(
        path: AbsPath,
        repositories: Entity<Repositories>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let folder = cx.new(|cx| FolderModel::new(path.clone(), repositories, cx));
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        Self {
            _subscriptions: [
                cx.observe(&folder, |_, _, cx| cx.notify()),
                cx.subscribe_in(&search, window, |page, _, event, window, cx| match event {
                    InputEvent::Change => {
                        page.people.scroll_to_item(0, gpui_kit::ScrollStrategy::Top);
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => {
                        window.focus(&page.list_focus, cx);
                        page.step(0, cx);
                    }
                    InputEvent::Focus | InputEvent::Blur => {}
                }),
            ],
            path,
            folder,
            part: InsightPart::default(),
            period: Period::default(),
            progress: Progress::default(),
            tip: None,
            gathering: None,
            counting: None,
            data: None,
            project: None,
            chosen: None,
            order: Order::default(),
            search,
            people: UniformListScrollHandle::new(),
            scrolls: Default::default(),
            charts: Charts::new(cx),
            focus: cx.focus_handle(),
            list_focus: cx.focus_handle().tab_stop(true),
        }
    }

    /// The folder it was opened for.
    #[must_use]
    pub const fn folder(&self) -> &AbsPath {
        &self.path
    }

    /// The top folder of the repository, once it is found.
    #[must_use]
    pub fn root<'a>(&self, cx: &'a App) -> Option<&'a AbsPath> {
        self.folder.read(cx).root(cx)
    }

    /// Shows a part of it.
    pub fn show(&mut self, part: InsightPart, cx: &mut Context<Self>) {
        self.part = part;
        cx.notify();
    }

    /// Reads everything again. For when the user asks for it.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.folder.update(cx, FolderModel::refresh);
        self.tip = None;
        cx.notify();
    }

    /// It comes on screen, or the window to the front.
    pub fn look_again(&self, cx: &mut Context<Self>) {
        self.folder.update(cx, FolderModel::look_again);
    }

    /// Whether everything is on screen that will be, other than pictures of people.
    #[must_use]
    pub fn is_settled(&self, cx: &App) -> bool {
        match self.folder.read(cx).whereabouts() {
            Whereabouts::Unknown => false,
            Whereabouts::Nowhere => true,
            Whereabouts::In(_) => match self.progress {
                Progress::Quietly | Progress::Reading(..) => false,
                Progress::Done => self.counting.is_none() && self.data.is_some(),
                Progress::Empty | Progress::Failed(_) => true,
            },
        }
    }

    fn repository(&self, cx: &App) -> Option<Repository> {
        match self.folder.read(cx).whereabouts() {
            Whereabouts::In(model) => Some(model.read(cx).repository().clone()),
            Whereabouts::Unknown | Whereabouts::Nowhere => None,
        }
    }
}
