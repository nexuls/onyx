//! What stands over the changes or the history for a moment, and the bar that leads there.

use gpui_kit::assets::IconName;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyView, App, Context, Entity, FocusHandle, Focusable as _, Subscription, Window, div,
};
use onyx_git::State;
use onyx_ui::components::{Room, icon_button, word_button};
use onyx_ui::tokens::space;

use super::{RepositoryEvent, RepositoryView};
use crate::branches_view::BranchesView;
use crate::folder::Whereabouts;
use crate::repository_model::RepositoryModel;
use crate::server_buttons::server_buttons;
use crate::stashes_view::{StashesEvent, StashesView};
use crate::{Ground, Repositories, words};

/// Something else to choose from than files and commits.
pub(super) struct Over {
    view: OverView,
    _events: Subscription,
}

enum OverView {
    /// What to work on.
    Branches(Entity<BranchesView>),
    /// What was put aside.
    Stashes(Entity<StashesView>),
}

impl Over {
    pub(super) fn view(&self) -> AnyView {
        match &self.view {
            OverView::Branches(view) => view.clone().into(),
            OverView::Stashes(view) => view.clone().into(),
        }
    }

    pub(super) fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.view {
            OverView::Branches(view) => view.focus_handle(cx),
            OverView::Stashes(view) => view.focus_handle(cx),
        }
    }

    pub(super) fn is_settled(&self, cx: &App) -> bool {
        match &self.view {
            OverView::Branches(view) => view.read(cx).is_settled(),
            OverView::Stashes(view) => view.read(cx).is_settled(),
        }
    }
}

impl RepositoryView {
    /// Shows the branches, or goes back from there.
    pub fn toggle_branches(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shows_branches() {
            self.go_back(window, cx);
            return;
        }
        let Whereabouts::In(model) = self.model.read(cx).whereabouts() else {
            return;
        };
        let ground = self.ground;
        let view = cx.new(|cx| BranchesView::new(model, ground, window, cx));
        let events = cx.subscribe_in(&view, window, |view, _, _, window, cx| {
            view.go_back(window, cx);
        });
        let over = Over {
            view: OverView::Branches(view),
            _events: events,
        };
        self.put_over(over, window, cx);
    }

    /// Shows what was put aside, or goes back from there.
    pub fn toggle_stashes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shows_stashes() {
            self.go_back(window, cx);
            return;
        }
        let Whereabouts::In(model) = self.model.read(cx).whereabouts() else {
            return;
        };
        let root = model.read(cx).repository().root().clone();
        let ground = self.ground;
        let view = cx.new(|cx| StashesView::new(model, ground, window, cx));
        let events = cx.subscribe_in(
            &view,
            window,
            move |view, _, event, window, cx| match event {
                StashesEvent::Left => view.go_back(window, cx),
                StashesEvent::Chosen(id, choice) => {
                    cx.emit(RepositoryEvent::Commit(id.clone(), *choice));
                }
                StashesEvent::DropWanted(stash) => {
                    let (root, stash) = (root.clone(), stash.clone());
                    view.repositories
                        .update(cx, |_, cx| Repositories::doubt_drop(root, stash, cx));
                }
            },
        );
        let over = Over {
            view: OverView::Stashes(view),
            _events: events,
        };
        self.put_over(over, window, cx);
    }

    /// Whether what was put aside is on screen.
    pub(crate) fn shows_stashes(&self) -> bool {
        let over = self.over.as_ref();
        over.is_some_and(|over| matches!(over.view, OverView::Stashes(_)))
    }

    fn shows_branches(&self) -> bool {
        let over = self.over.as_ref();
        over.is_some_and(|over| matches!(over.view, OverView::Branches(_)))
    }

    fn put_over(&mut self, over: Over, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&over.focus_handle(cx), cx);
        self.over = Some(over);
        cx.notify();
    }

    /// The changes or the history are on screen again, and have the keys.
    pub(super) fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.over.take().is_some() {
            window.focus(&self.focus_handle(cx), cx);
            cx.notify();
        }
    }

    /// The branch, which leads to the others, the work with the server, and the way to what
    /// was put aside.
    pub(super) fn bar(
        &self,
        model: &Entity<RepositoryModel>,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let state: &State = model.read(cx).state()?;
        let room = match self.ground {
            Ground::Base => Room::Row,
            Ground::Sheet => Room::Bar,
        };
        let name = words::branch(state);
        let branch = word_button("choose-branch", words::shortened(&name), room)
            .min_w_0()
            .flex_shrink(1.0)
            .ghost()
            .icon(IconName::GitBranch)
            .selected(self.shows_branches())
            .tooltip(format!("{name}\nChoose another branch"))
            .accessibility_label(format!("On {name}, choose another branch"))
            .on_click(cx.listener(|view, _, window, cx| view.toggle_branches(window, cx)));
        let bar = div().flex_none().px(space::SMALL).pb(space::TIGHT).flex();
        let stashes = self.stashes_button(state.status.stashes, room, cx);
        let server = server_buttons(model, state, room, cx).child(stashes);
        // A long name makes room for the buttons.
        let branch = div()
            .flex_1()
            .min_w_0()
            .flex()
            .overflow_hidden()
            .child(branch);
        Some(bar.items_center().child(branch).child(server))
    }

    fn stashes_button(&self, count: usize, room: Room, cx: &Context<Self>) -> Button {
        const WHAT: &str = "Put changes aside, or get them back";
        // The number says that something waits there.
        let (button, label) = match count {
            0 => (
                icon_button("stashes", IconName::Archive, room),
                WHAT.to_owned(),
            ),
            count => {
                let button = word_button("stashes", count.to_string(), room);
                let stashes = if count == 1 { "stash" } else { "stashes" };
                let label = format!("{count} {stashes}, put changes aside or get them back");
                (button.ghost().icon(IconName::Archive), label)
            }
        };
        button
            .selected(self.shows_stashes())
            .tooltip(WHAT)
            .accessibility_label(label)
            .on_click(cx.listener(|view, _, window, cx| view.toggle_stashes(window, cx)))
    }
}
