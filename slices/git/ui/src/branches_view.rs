//! [`BranchesView`]: chooses what to work on.
//!
//! The field above the list finds a branch. If there is none with that name, it can be made.
//! The keys stay in the field, and go through the list from there.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollStrategy, SharedString,
    Subscription, UniformListScrollHandle, Window,
};
use onyx_git::{
    Action, Branch, BranchDeletion, BranchName, Branches, Place, References, RemoteBranch,
    SwitchTo, Tag,
};

use crate::repository_model::RepositoryModel;
use crate::{Ground, words};

mod lines;
mod render;

use lines::Line;

/// What was chosen is on its way, or nothing was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Left;

pub(crate) struct BranchesView {
    model: Entity<RepositoryModel>,
    /// `None` until they are read.
    branches: Option<Result<Branches, SharedString>>,
    /// They were read for these.
    known: Option<References>,
    field: Entity<InputState>,
    typing: Typing,
    lines: Vec<Line>,
    /// The place of a line that can be chosen.
    chosen: usize,
    scroll: UniformListScrollHandle,
    ground: Ground,
    _subscriptions: [Subscription; 2],
}

/// What the field is for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Typing {
    /// To find a branch, or to name a new one.
    Search,
    /// Another name for this one.
    Rename(BranchName),
}

impl EventEmitter<Left> for BranchesView {}

impl Focusable for BranchesView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl BranchesView {
    pub(crate) fn new(
        model: Entity<RepositoryModel>,
        ground: Ground,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH));
        let mut view = Self {
            _subscriptions: [
                cx.observe(&model, |view, _, cx| view.follow(cx)),
                cx.subscribe_in(&field, window, |view, _, event, window, cx| match event {
                    InputEvent::Change => view.arrange(cx),
                    InputEvent::PressEnter { .. } => view.enter(window, cx),
                    InputEvent::Focus | InputEvent::Blur => {}
                }),
            ],
            model,
            branches: None,
            known: None,
            field,
            typing: Typing::Search,
            lines: Vec::new(),
            chosen: 0,
            scroll: UniformListScrollHandle::new(),
            ground,
        };
        view.follow(cx);
        view
    }

    pub(crate) const fn is_settled(&self) -> bool {
        self.branches.is_some()
    }

    /// Reads the branches again if one of them has moved.
    fn follow(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let model = self.model.read(cx);
        let Some(references) = model.state().map(|state| &state.references) else {
            return;
        };
        if self.known.as_ref() == Some(references) {
            return;
        }
        let references = references.clone();
        self.known = Some(references.clone());
        let (sender, news) = async_channel::bounded(1);
        // Fails only when the view is gone.
        Branches::read(model.repository().clone(), move |branches| {
            _ = sender.send_blocking(branches);
        });
        cx.spawn(async move |view, cx| {
            let Ok(branches) = news.recv().await else {
                return;
            };
            let _ = view.update(cx, |view, cx| {
                // Otherwise a newer answer is on its way.
                if view.known.as_ref() == Some(&references) {
                    let branches = branches.map_err(|error| words::reason(&error.into()).into());
                    view.branches = Some(branches);
                    view.arrange(cx);
                }
            });
        })
        .detach();
    }

    /// Lists what fits to the field.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        let typed = match self.typing {
            Typing::Search => self.field.read(cx).value().to_string(),
            // The list stays while a name is written.
            Typing::Rename(_) => String::new(),
        };
        self.lines = match &self.branches {
            Some(Ok(branches)) => lines::lines(branches, &typed),
            Some(Err(_)) | None => Vec::new(),
        };
        self.chosen = 0;
        self.step(0, cx);
    }

    /// Goes on by so many lines, past those that only are a heading.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let places: Vec<_> = (0..self.lines.len())
            .filter(|place| !matches!(self.lines[*place], Line::Heading(..)))
            .collect();
        let now = places.iter().position(|place| *place == self.chosen);
        let next = now.map_or(0, |now| now.saturating_add_signed(by));
        let next = next.min(places.len().saturating_sub(1));
        self.chosen = places.get(next).copied().unwrap_or_default();
        self.scroll
            .scroll_to_item(self.chosen, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.typing.clone() {
            Typing::Search => self.take(self.chosen, cx),
            Typing::Rename(from) => {
                if let Some(to) = self.new_name(cx) {
                    self.act(Action::RenameBranch { from, to }, cx);
                    self.search_again(window, cx);
                }
            }
        }
    }

    /// Checks out what this line stands for, and goes back.
    fn take(&self, place: usize, cx: &mut Context<Self>) {
        let to = match self.lines.get(place) {
            None | Some(Line::Heading(..)) => return,
            // It is there already.
            Some(Line::Branch(Branch {
                place: Place::Here, ..
            })) => {
                cx.emit(Left);
                return;
            }
            Some(Line::Branch(branch)) => SwitchTo::Branch(branch.name.clone()),
            Some(Line::New(name)) => SwitchTo::New(name.clone()),
            Some(Line::Remote(remote)) => SwitchTo::Remote(RemoteBranch::clone(remote)),
            Some(Line::Tag(Tag { name, .. })) => SwitchTo::Tag(name.clone()),
        };
        self.act(Action::Switch(to), cx);
        cx.emit(Left);
    }

    fn act(&self, action: Action, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| model.act(action, cx));
    }

    /// Commits that only this branch has are asked about on the way.
    fn delete(&self, branch: &Branch, cx: &mut Context<Self>) {
        let deletion = BranchDeletion::new(branch.name.clone(), branch.tip.clone());
        self.act(Action::DeleteBranch(deletion), cx);
    }

    fn rename(&mut self, name: BranchName, window: &mut Window, cx: &mut Context<Self>) {
        let old = name.to_string();
        self.typing = Typing::Rename(name);
        self.field.update(cx, |field, cx| {
            field.set_placeholder("New name", window, cx);
            field.set_value(old, window, cx);
            field.focus(window, cx);
        });
        self.arrange(cx);
    }

    fn rename_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Line::Branch(branch)) = self.lines.get(self.chosen) {
            self.rename(branch.name.clone(), window, cx);
        }
    }

    /// The name in the field, if a branch can have it.
    fn new_name(&self, cx: &App) -> Option<BranchName> {
        BranchName::parse(self.field.read(cx).value().trim()).ok()
    }

    fn search_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.typing = Typing::Search;
        self.field.update(cx, |field, cx| {
            field.set_placeholder(SEARCH, window, cx);
            field.set_value("", window, cx);
        });
        self.arrange(cx);
    }

    /// One step back: out of a new name, out of a search, or out of here.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let searches = !self.field.read(cx).value().is_empty();
        if searches || self.typing != Typing::Search {
            self.search_again(window, cx);
        } else {
            cx.emit(Left);
        }
    }
}

const SEARCH: &str = "Find a branch, or name a new one";
