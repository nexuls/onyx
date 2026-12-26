//! What stands over the changes or the history for a moment, and the bar that leads there.

use gpui_kit::assets::IconName;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyView, App, Context, Entity, FocusHandle, Focusable as _, Subscription, Window, div,
};
use onyx_git::State;
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::space;

use super::RepositoryView;
use crate::branches_view::BranchesView;
use crate::folder::Whereabouts;
use crate::repository_model::RepositoryModel;
use crate::{Ground, words};

/// Something else to choose from than files and commits.
pub(super) struct Over {
    view: OverView,
    _events: Subscription,
}

enum OverView {
    /// What to work on.
    Branches(Entity<BranchesView>),
}

impl Over {
    pub(super) fn view(&self) -> AnyView {
        match &self.view {
            OverView::Branches(view) => view.clone().into(),
        }
    }

    pub(super) fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.view {
            OverView::Branches(view) => view.focus_handle(cx),
        }
    }

    pub(super) fn is_settled(&self, cx: &App) -> bool {
        match &self.view {
            OverView::Branches(view) => view.read(cx).is_settled(),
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

    /// The branch, which leads to the others.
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
            .ghost()
            .icon(IconName::GitBranch)
            .selected(self.shows_branches())
            .tooltip(format!("{name}\nChoose another branch"))
            .accessibility_label(format!("On {name}, choose another branch"))
            .on_click(cx.listener(|view, _, window, cx| view.toggle_branches(window, cx)));
        let bar = div().flex_none().px(space::SMALL).pb(space::TIGHT).flex();
        Some(bar.items_center().child(branch))
    }
}
