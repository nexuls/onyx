//! [`StashesView`]: puts changes aside, and gets them back.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollStrategy, SharedString,
    Subscription, UniformListScrollHandle, Window,
};
use onyx_git::{Action, CommitId, Message, Stash};

use crate::repository_model::RepositoryModel;
use crate::{Choice, Ground, words};

mod render;

/// What the user did here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StashesEvent {
    /// They want back to the changes.
    Left,
    /// They look at one. It is a commit like any other.
    Chosen(CommitId, Choice),
    /// They want to lose one.
    DropWanted(Stash),
}

pub(crate) struct StashesView {
    model: Entity<RepositoryModel>,
    /// `None` until they are read.
    stashes: Option<Result<Vec<Stash>, SharedString>>,
    /// They were read when there were so many.
    known: Option<usize>,
    message: Entity<InputState>,
    chosen: Option<CommitId>,
    scroll: UniformListScrollHandle,
    /// The list, without the field.
    focus: FocusHandle,
    ground: Ground,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<StashesEvent> for StashesView {}

impl Focusable for StashesView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.changes(cx) > 0 {
            self.message.focus_handle(cx)
        } else {
            self.focus.clone()
        }
    }
}

impl StashesView {
    pub(crate) fn new(
        model: Entity<RepositoryModel>,
        ground: Ground,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let message = cx.new(|cx| InputState::new(window, cx).placeholder("What the changes are"));
        let mut view = Self {
            _subscriptions: [
                cx.observe_in(&model, window, |view, _, window, cx| {
                    view.follow(window, cx);
                }),
                cx.subscribe(&message, |view, _, event, cx| match event {
                    InputEvent::PressEnter { .. } => view.put_aside(cx),
                    InputEvent::Change | InputEvent::Focus | InputEvent::Blur => {}
                }),
            ],
            model,
            stashes: None,
            known: None,
            message,
            chosen: None,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle().tab_stop(true),
            ground,
        };
        view.follow(window, cx);
        view
    }

    pub(crate) const fn is_settled(&self) -> bool {
        self.stashes.is_some()
    }

    /// Reads them again if there are more or fewer.
    fn follow(&mut self, window: &Window, cx: &mut Context<Self>) {
        cx.notify();
        let model = self.model.read(cx);
        let count = model.state().map(|state| state.status.stashes);
        if count.is_none() || self.known == count {
            return;
        }
        self.known = count;
        let (sender, news) = async_channel::bounded(1);
        // Fails only when the view is gone.
        Stash::read(model.repository().clone(), move |stashes| {
            _ = sender.send_blocking(stashes);
        });
        cx.spawn_in(window, async move |view, cx| {
            let Ok(stashes) = news.recv().await else {
                return;
            };
            let _ = view.update_in(cx, |view, window, cx| {
                // Otherwise a newer answer is on its way.
                if view.known == count {
                    let stashes = stashes.map_err(|error| words::reason(&error.into()).into());
                    view.take(stashes, window, cx);
                }
            });
        })
        .detach();
    }

    fn take(
        &mut self,
        stashes: Result<Vec<Stash>, SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let grown = self.count().is_some_and(|before| {
            let now = stashes.as_ref().map_or(0, Vec::len);
            now > before
        });
        if grown {
            // The message belongs to the new one, and a failure would have kept it.
            self.message
                .update(cx, |message, cx| message.set_value("", window, cx));
        }
        self.stashes = Some(stashes);
        cx.notify();
    }

    fn all(&self) -> &[Stash] {
        match &self.stashes {
            Some(Ok(stashes)) => stashes,
            Some(Err(_)) | None => &[],
        }
    }

    fn count(&self) -> Option<usize> {
        self.stashes.as_ref().map(|_| self.all().len())
    }

    /// How many files would be put aside.
    fn changes(&self, cx: &App) -> usize {
        let state = self.model.read(cx).state();
        state.map_or(0, |state| state.status.changes.len())
    }

    fn put_aside(&self, cx: &mut Context<Self>) {
        if self.changes(cx) > 0 {
            let message = Message::parse(&self.message.read(cx).value());
            self.act(Action::Stash(message), cx);
        }
    }

    fn act(&self, action: Action, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| model.act(action, cx));
    }

    /// The files are changed again, so they are shown.
    fn apply(&self, id: CommitId, cx: &mut Context<Self>) {
        self.act(Action::ApplyStash(id), cx);
        cx.emit(StashesEvent::Left);
    }

    fn position(&self) -> Option<usize> {
        let chosen = self.chosen.as_ref()?;
        self.all().iter().position(|stash| stash.id == *chosen)
    }

    fn choose(&mut self, id: CommitId, choice: Choice, cx: &mut Context<Self>) {
        self.chosen = Some(id.clone());
        if let Some(place) = self.position() {
            self.scroll.scroll_to_item(place, ScrollStrategy::Nearest);
        }
        cx.emit(StashesEvent::Chosen(id, choice));
        cx.notify();
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let next = self
            .position()
            .map_or(0, |now| now.saturating_add_signed(by));
        let next = next.min(self.all().len().saturating_sub(1));
        if let Some(id) = self.all().get(next).map(|stash| stash.id.clone()) {
            self.choose(id, Choice::Moved, cx);
        }
    }

    fn open_chosen(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.chosen.clone().filter(|_| self.position().is_some()) {
            self.choose(id, Choice::Opened, cx);
        }
    }
}
