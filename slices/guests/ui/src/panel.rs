//! [`GuestsPanel`]: everything about guests, beside the slides in the speaker view.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Entity, Role, SharedString, Subscription, Window, div};
use onyx_guests::{NotMet, Person, Settings};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, follow_settings};

use crate::naming::Naming;
use crate::sharing::{Meeting, Trouble};
use crate::{Front, Sharing};

/// The list of guests, and how others can join.
pub struct GuestsPanel {
    pub(crate) sharing: Entity<Sharing>,
    /// Whether the code is shown. Until the speaker says so, it goes when somebody is in.
    pub(crate) shows_code: Option<bool>,
    pub(crate) naming: Option<Naming>,
    _changed: [Subscription; 2],
}

impl GuestsPanel {
    /// For this talk.
    pub fn new(sharing: Entity<Sharing>, cx: &mut Context<Self>) -> Self {
        Self {
            shows_code: None,
            naming: None,
            _changed: [
                cx.observe(&sharing, |_, _, cx| cx.notify()),
                follow_settings::<Settings, _>(cx, |panel, cx| {
                    panel.sharing.update(cx, Sharing::take_settings);
                    cx.notify();
                }),
            ],
            sharing,
        }
    }

    /// Whether anybody was let in.
    pub(crate) fn has_guests(&self, cx: &Context<Self>) -> bool {
        let host = self.sharing.read(cx).host();
        host.is_some_and(|host| host.people().iter().any(Person::is_in))
    }

    /// Says what is wrong, or that guests can join.
    fn state(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let sharing = self.sharing.read(cx);
        let (words, is_bad) = match (sharing.trouble(), sharing.meeting()) {
            (Some(Trouble::NoMeetingPoint), _) => (
                "No meeting point is set. Guests find you through it. Enter its address in the \
                 settings, under Preview.",
                true,
            ),
            (Some(Trouble::NoNetwork), _) => {
                ("The system does not let Onyx use the network.", true)
            }
            (None, Some(Meeting::Calling)) => ("Calling the meeting point", false),
            (None, Some(Meeting::Away(why))) => (away(why), true),
            (None, Some(Meeting::Open) | None) => return None,
        };
        let palette = cx.strata().palette();
        let color = if is_bad {
            palette.danger
        } else {
            palette.muted
        };
        let line = div()
            .id("meeting-point")
            .role(Role::Status)
            .aria_label(SharedString::from(words))
            .test_support()
            .text_size(text::SMALL)
            .text_color(color.hsla())
            .child(words);
        Some(line.into_any_element())
    }

    /// The end of sharing, below everything else.
    fn stop(&self) -> Div {
        let sharing = self.sharing.clone();
        let stop = word_button("stop-sharing", "Stop remote control", Room::Bar)
            .tooltip("Ends the visit of all guests. The presentation goes on.")
            .on_click(move |_, _, cx| {
                sharing.update(cx, |sharing, cx| {
                    sharing.stop(cx);
                    sharing.toggle_panel(cx);
                });
            });
        div().flex().child(stop)
    }
}

const fn away(why: NotMet) -> &'static str {
    match why {
        NotMet::Silent => {
            "The meeting point does not answer, so nobody new can join. Trying again."
        }
        NotMet::Strange => {
            "There is no meeting point for this version of Onyx at the address in the settings."
        }
        NotMet::Busy => {
            "The meeting point has too much to do, so nobody new can join. Trying again."
        }
    }
}

impl Render for GuestsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let sharing = self.sharing.read(cx);
        let is_shared = sharing.is_shared();
        let Some(front) = sharing.front() else {
            return div().into_any_element();
        };
        let page = div()
            .id("guests")
            .role(Role::Group)
            .aria_label("Notes and guests")
            .test_support()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            // Whoever waits is seen in both tabs.
            .children(self.knocks(cx));
        let page = match front {
            Front::Notes => page.children(self.holder(cx)),
            Front::Guests if !is_shared => page.children(self.state(cx)),
            Front::Guests => {
                let (list, invitation) = (self.list(cx), self.invitation(cx));
                let connections = self.connections(cx);
                // What is needed next comes first: how to get guests, and then the guests.
                let page = page.children(self.state(cx));
                let page = if self.has_guests(cx) {
                    page.children(list)
                        .children(connections)
                        .children(invitation)
                } else {
                    page.children(invitation).children(list)
                };
                page.child(self.stop())
            }
        };
        div()
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .text_color(palette.text.hsla())
            .child(self.tabs(front, cx))
            .child(page)
            .into_any_element()
    }
}
