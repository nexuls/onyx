//! [`GuestsPanel`]: everything about guests, beside the slides in the speaker view.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Entity, Role, SharedString, Subscription, Window, div};
use onyx_guests::{NotMet, Settings};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, follow_settings};

use crate::Sharing;
use crate::sharing::{Meeting, Trouble};

/// The list of guests, and how others can join.
pub struct GuestsPanel {
    pub(crate) sharing: Entity<Sharing>,
    /// Whether the code is shown. Until the speaker says so, it goes when somebody is in.
    pub(crate) shows_code: Option<bool>,
    _changed: [Subscription; 2],
}

impl GuestsPanel {
    /// For this talk.
    pub fn new(sharing: Entity<Sharing>, cx: &mut Context<Self>) -> Self {
        Self {
            shows_code: None,
            _changed: [
                cx.observe(&sharing, |_, _, cx| cx.notify()),
                follow_settings::<Settings, _>(cx, |_, cx| cx.notify()),
            ],
            sharing,
        }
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
        let (is_open, is_shared) = (sharing.is_open(), sharing.host().is_some());
        let panel = div()
            .id("guests")
            .role(Role::Group)
            .aria_label("Guests")
            .test_support()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(space::MEDIUM)
            .text_color(palette.text.hsla())
            .children(self.knocks(cx));
        if !is_open {
            return panel;
        }
        let panel = panel.children(self.state(cx));
        if !is_shared {
            return panel;
        }
        panel
            .children(self.invitation(cx))
            .children(self.list(cx))
            .child(self.stop())
    }
}
