//! The buttons to fetch, pull and push. They are in the status bar of a pane, and above the
//! changes and the history.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Entity, div};
use onyx_git::{Action, Distance, Head, State};
use onyx_ui::components::{Available as _, Room, icon_button};

use crate::repository_model::RepositoryModel;
use crate::words;

/// How many commits only one of the two sides has. `None` if there is no other side.
pub(crate) fn distance(state: &State) -> Option<Distance> {
    match &state.status.head {
        Head::Branch { upstream, .. } => upstream.as_ref()?.distance,
        Head::Detached(_) => None,
    }
}

/// One of the buttons.
struct Offer {
    id: &'static str,
    icon: IconName,
    /// Its name.
    label: &'static str,
    /// The name, and how much there is to do.
    tooltip: String,
    enabled: bool,
    action: Action,
}

fn offers(state: &State) -> [Offer; 3] {
    let (on_branch, followed) = match &state.status.head {
        Head::Branch { upstream, tip, .. } => (tip.is_some(), upstream.is_some()),
        Head::Detached(_) => (false, false),
    };
    let distance = distance(state);
    let (push, may_push) = match (followed, distance) {
        // The server does not know the branch yet, or no longer.
        (false, _) | (true, None) => ("Publish the branch", on_branch),
        (true, Some(distance)) => ("Push", distance.ahead > 0),
    };
    let Distance { ahead, behind } = distance.unwrap_or_default();
    // Git takes nothing on top of a merge that is not finished.
    let may_pull = state.unfinished.is_none() && behind > 0;
    let with_count = |name: &str, count| match count {
        0 => name.to_owned(),
        1 => format!("{name} 1 commit"),
        _ => format!("{name} {count} commits"),
    };
    [
        Offer {
            id: "fetch",
            icon: IconName::RefreshCw,
            label: "Fetch",
            tooltip: "Fetch".into(),
            enabled: true,
            action: Action::Fetch,
        },
        Offer {
            id: "pull",
            icon: IconName::ArrowDown,
            label: "Pull",
            tooltip: with_count("Pull", behind),
            enabled: may_pull,
            action: Action::Pull,
        },
        Offer {
            id: "push",
            icon: IconName::ArrowUp,
            label: push,
            tooltip: with_count(push, ahead),
            enabled: may_push,
            action: Action::Push,
        },
    ]
}

/// The three buttons. While git works with the server, the one that began it stops it, and
/// the others wait.
pub(crate) fn server_buttons(
    model: &Entity<RepositoryModel>,
    state: &State,
    room: Room,
    cx: &App,
) -> Div {
    let work = model.read(cx).remote_work().map(|(action, _)| action);
    // Publishing is a push that was asked about.
    let is_running = |offered: &Action| match work {
        Some(Action::Publish(_)) => *offered == Action::Push,
        work => work == Some(offered),
    };
    let buttons = offers(state).map(|offer| {
        if is_running(&offer.action) {
            stop_button(model, words::doing(&offer.action), room)
        } else {
            let enabled = offer.enabled && work.is_none();
            let model = model.clone();
            icon_button(offer.id, offer.icon, room)
                .available(enabled)
                .tooltip(offer.tooltip)
                .accessibility_label(offer.label)
                .on_click(move |_, _, cx| {
                    model.update(cx, |model, cx| model.act(offer.action.clone(), cx));
                })
        }
    });
    div().flex_none().flex().children(buttons)
}

fn stop_button(model: &Entity<RepositoryModel>, doing: &str, room: Room) -> Button {
    let model = model.clone();
    icon_button("stop", IconName::Close, room)
        .tooltip(format!("{doing}\nStop"))
        .accessibility_label("Stop")
        .on_click(move |_, _, cx| model.read(cx).stop_remote_work())
}
