//! [`StatusLine`]: the branch, how it stands to its server, and what can be done about
//! that. For the bar at the bottom of a pane, which decides what there is room for.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, Role, SharedString, div, px};
use onyx_core::AbsPath;
use onyx_git::{Action, Distance, Head, State};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::folder::Whereabouts;
use crate::repository_model::RepositoryModel;
use crate::{FolderModel, OpenRepository, Repositories, words};

/// Follows the repository of the folder on screen, and draws what git says about it.
pub struct StatusLine {
    folder: Option<Entity<FolderModel>>,
    repositories: Entity<Repositories>,
}

/// The parts of the line, from left to right.
pub struct StatusParts {
    /// The branch, which leads to the changes and the history.
    pub branch: AnyElement,
    /// How many files are changed, and how far the branch is from its server.
    pub counts: AnyElement,
    /// About the server.
    pub remote: Remote,
}

/// What happens with the server, or could.
pub enum Remote {
    /// Buttons to fetch, pull and push.
    Offered(AnyElement),
    /// What is done right now, and a button to stop it.
    Working(AnyElement),
}

impl StatusLine {
    /// A line that waits for a folder.
    #[must_use]
    pub const fn new(repositories: Entity<Repositories>) -> Self {
        Self {
            folder: None,
            repositories,
        }
    }

    /// Another folder is on screen, or still the same.
    pub fn go_to(&mut self, folder: AbsPath, cx: &mut Context<Self>) {
        if let Some(model) = &self.folder {
            model.update(cx, |model, cx| model.go_to(folder, cx));
            return;
        }
        let model = cx.new(|cx| FolderModel::new(folder, self.repositories.clone(), cx));
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        self.folder = Some(model);
        cx.notify();
    }

    /// What there is to say now. `None` where there is no repository.
    #[must_use]
    pub fn parts(&self, cx: &App) -> Option<StatusParts> {
        let model = self.model(cx)?;
        let known = model.read(cx);
        let state = known.state()?;
        Some(StatusParts {
            branch: branch(state).into_any_element(),
            counts: status(state, cx),
            remote: match known.remote_work() {
                Some((action, says)) => Remote::Working(progress(&model, action, says)),
                None => Remote::Offered(actions(&model, state)),
            },
        })
    }

    fn model(&self, cx: &App) -> Option<Entity<RepositoryModel>> {
        match self.folder.as_ref()?.read(cx).whereabouts() {
            Whereabouts::In(model) => Some(model),
            Whereabouts::Unknown | Whereabouts::Nowhere => None,
        }
    }
}

/// The branch. A click shows the repository.
fn branch(state: &State) -> impl IntoElement + use<> {
    let words = SharedString::from(words::branch(state));
    let label = format!("Branch: {words}");
    let short = SharedString::from(shortened(&words));
    Button::new("branch")
        .ghost()
        .xsmall()
        .icon(IconName::GitBranch)
        .label(short)
        .tooltip(format!("{words}\nShow the changes and the history"))
        .accessibility_label(label)
        .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenRepository), cx))
}

/// Keeps both ends of a long name: the kind of branch is in one, and what tells it from
/// others often in the other.
fn shortened(name: &str) -> String {
    const END: usize = 15;
    let count = name.chars().count();
    if count <= 2 * END + 2 {
        return name.to_owned();
    }
    let start: String = name.chars().take(END).collect();
    let end: String = name.chars().skip(count - END).collect();
    format!("{start}…{end}")
}

/// What is not committed, and which commits only one of the two sides has.
fn status(state: &State, cx: &App) -> AnyElement {
    let changed = state.status.changes.len();
    let distance = distance(state).unwrap_or_default();
    let local = match changed {
        0 => "No changes".into(),
        _ => format!("{changed} changed"),
    };
    let arrows = [("↑", distance.ahead), ("↓", distance.behind)];
    let arrows = arrows.into_iter().filter(|(_, count)| *count > 0);
    let arrows = arrows.map(|(arrow, count)| div().child(format!("{arrow}{count}")));
    div()
        .id("git-counts")
        .role(Role::Status)
        .aria_label(words::counts(state))
        .test_support()
        .flex_none()
        .px(space::TIGHT)
        .flex()
        .gap(space::SMALL)
        .text_color(cx.strata().palette().muted.hsla())
        .child(local)
        .children(arrows)
        .into_any_element()
}

fn distance(state: &State) -> Option<Distance> {
    match &state.status.head {
        Head::Branch { upstream, .. } => upstream.as_ref()?.distance,
        Head::Detached(_) => None,
    }
}

fn actions(model: &Entity<RepositoryModel>, state: &State) -> AnyElement {
    let (on_branch, followed) = match &state.status.head {
        Head::Branch { upstream, tip, .. } => (tip.is_some(), upstream.is_some()),
        Head::Detached(_) => (false, false),
    };
    let distance = distance(state);
    let push = match (followed, distance) {
        // The server does not know the branch yet, or no longer.
        (false, _) | (true, None) => ("Publish the branch", on_branch),
        (true, Some(distance)) => ("Push", distance.ahead > 0),
    };
    let button = |id, icon, (words, enabled): (&'static str, bool), action: Action| {
        let model = model.clone();
        Button::new(id)
            .ghost()
            .xsmall()
            .icon(icon)
            .disabled(!enabled)
            .tooltip(words)
            .accessibility_label(words)
            .on_click(move |_, _, cx| {
                model.update(cx, |model, cx| model.act(action.clone(), cx));
            })
    };
    let behind = distance.is_some_and(|distance| distance.behind > 0);
    div()
        .flex_none()
        .flex()
        .child(button(
            "fetch",
            IconName::RefreshCw,
            ("Fetch", true),
            Action::Fetch,
        ))
        .child(button(
            "pull",
            IconName::ArrowDown,
            ("Pull", behind),
            Action::Pull,
        ))
        .child(button("push", IconName::ArrowUp, push, Action::Push))
        .into_any_element()
}

/// What is done with the server right now, in place of what could be done.
fn progress(model: &Entity<RepositoryModel>, action: &Action, says: &SharedString) -> AnyElement {
    let what = words::doing(action);
    let words = if says.is_empty() {
        what.into()
    } else {
        says.clone()
    };
    let model = model.clone();
    let stop = Button::new("stop")
        .ghost()
        .xsmall()
        .icon(IconName::Close)
        .tooltip("Stop")
        .accessibility_label("Stop")
        .on_click(move |_, _, cx| model.read(cx).stop_remote_work());
    div()
        .id("git-progress")
        .role(Role::Status)
        .aria_label(what)
        .test_support()
        .min_w_0()
        .flex()
        .items_center()
        .gap(space::TIGHT)
        .child(Icon::new(IconName::RefreshCw).with_size(px(12.0)))
        .child(div().min_w_0().max_w(px(280.0)).truncate().child(words))
        .child(stop)
        .into_any_element()
}

#[cfg(test)]
mod tests;
