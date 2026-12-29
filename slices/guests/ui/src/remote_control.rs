//! [`RemoteControl`]: switches remote control on, and later opens the list of guests.

use gpui_kit::assets::IconName;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, SharedString, Subscription, Window};
use onyx_ui::components::{Room, word_button};

use crate::Sharing;
use crate::sharing::has_knock;

/// The button above the speaker view.
pub struct RemoteControl {
    sharing: Entity<Sharing>,
    _changed: Subscription,
}

impl RemoteControl {
    /// For this talk.
    pub fn new(sharing: Entity<Sharing>, cx: &mut Context<Self>) -> Self {
        Self {
            _changed: cx.observe(&sharing, |_, _, cx| cx.notify()),
            sharing,
        }
    }
}

impl Render for RemoteControl {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sharing = self.sharing.read(cx);
        let (words, tooltip) = match sharing.host() {
            None => (
                SharedString::from("Remote control"),
                "Let somebody in another place see and control the slides",
            ),
            Some(host) => {
                let count = host.people().iter().filter(|it| it.is_in()).count();
                let words = match count {
                    0 => "No guests yet".into(),
                    1 => "1 guest".into(),
                    _ => format!("{count} guests"),
                };
                (words.into(), "Guests and remote control")
            }
        };
        let knocks = sharing.host().is_some_and(has_knock);
        let ours = self.sharing.clone();
        let button = word_button("remote-control", words, Room::Bar)
            .icon(IconName::Users)
            .tooltip(tooltip)
            .selected(sharing.is_open())
            .on_click(move |_, _, cx| {
                ours.update(cx, |sharing, cx| {
                    if !sharing.is_open() {
                        sharing.start(cx);
                    }
                    sharing.toggle_panel(cx);
                });
            });
        if knocks { button.primary() } else { button }
    }
}
