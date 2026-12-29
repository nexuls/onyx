//! [`VisitPanel`]: who else is there, and who has control, beside the slides of a guest.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, Role, SharedString, Subscription, Window, div};
use onyx_guests::talk::{GuestId, Listed, Presence, TalkState};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::Visiting;
use super::words::{deed, speaker};
use crate::Front;
use crate::card::{Card, cards};
use crate::front::{front_tabs, holder_line};
use crate::signals::signal_buttons;

/// The two tabs of a guest. The notes themselves belong to the talk.
pub struct VisitPanel {
    pub(super) visiting: Entity<Visiting>,
    _changed: Subscription,
}

impl VisitPanel {
    /// For this visit.
    pub fn new(visiting: Entity<Visiting>, cx: &mut Context<Self>) -> Self {
        Self {
            _changed: cx.observe(&visiting, |_, _, cx| cx.notify()),
            visiting,
        }
    }

    /// What the guest should know at once.
    fn trouble(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let now = cx.background_executor().now();
        let words = self.visiting.read(cx).trouble(now)?;
        let palette = cx.strata().palette();
        let line = div()
            .id("visit-trouble")
            .role(Role::Status)
            .aria_label(SharedString::from(words))
            .test_support()
            .text_sm()
            .text_color(palette.danger.hsla())
            .child(words);
        Some(line)
    }
}

/// Who has control, as the one with this number reads it.
pub(super) fn held(state: &TalkState, you: GuestId) -> String {
    let holder = state
        .guests()
        .iter()
        .find(|it| Some(it.id) == state.control());
    match holder {
        Some(guest) if guest.id == you => "You have control".to_owned(),
        Some(guest) => format!("{} has control", guest.name),
        None => format!("{} has control", speaker(state.host().as_str())),
    }
}

/// Everybody, and what was done last.
fn list(state: &TalkState, you: GuestId, cx: &Context<VisitPanel>) -> Div {
    let is_free = state.control().is_none();
    let host = Card {
        number: 0,
        name: speaker(state.host().as_str()).into(),
        state: if is_free { "Has control" } else { "Presenting" },
        has_control: is_free,
        click: None,
        button: None,
    };
    let guest = |it: &Listed| {
        let has_control = state.control() == Some(it.id);
        let name = if it.id == you {
            format!("{} (you)", it.name)
        } else {
            it.name.to_string()
        };
        Card {
            number: usize::try_from(it.id.0).unwrap_or_default(),
            name: name.into(),
            state: match (it.presence, has_control, it.asks) {
                (Presence::Away, _, _) => "Not connected",
                (Presence::Here, true, _) => "Has control",
                (Presence::Here, false, true) => "Asks for control",
                (Presence::Here, false, false) => "Watching",
            },
            has_control,
            click: None,
            button: None,
        }
    };
    let all = std::iter::once(host).chain(state.guests().iter().map(guest));
    let last = state.last().map(|it| {
        let words = SharedString::from(deed(it));
        div()
            .id("last-deed")
            .role(Role::Status)
            .aria_label(words.clone())
            .test_support()
            .text_size(text::SMALL)
            .text_color(cx.strata().palette().muted.hsla())
            .child(words)
    });
    div()
        .flex()
        .flex_col()
        .gap(space::SMALL)
        .child(cards(all.map(|it| it.draw(cx))))
        .children(last)
}

impl Render for VisitPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let visiting = self.visiting.read(cx);
        let Some((seat, state)) = visiting.seat().and_then(|it| Some((it.0, it.0.state()?))) else {
            return div().into_any_element();
        };
        let (you, front) = (seat.you(), visiting.front());
        let page = div()
            .id("visit-guests")
            .role(Role::Group)
            .aria_label("Notes and guests")
            .test_support()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .children(self.trouble(cx));
        let page = match front {
            Front::Notes => {
                let is_ours = seat.has_control();
                page.child(holder_line(held(state, you).into(), is_ours, cx))
                    .children(signal_buttons(&self.visiting, cx))
            }
            Front::Guests => page.child(list(state, you, cx)).child(self.connection(cx)),
        };
        let choose = self.visiting.clone();
        let tabs = front_tabs(cx.entity_id(), front, move |front, cx| {
            choose.update(cx, |it, cx| it.turn_to(front, cx));
        });
        div()
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .text_color(cx.strata().palette().text.hsla())
            .child(tabs)
            .child(page)
            .into_any_element()
    }
}
