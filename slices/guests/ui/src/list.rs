//! Who is in, who has control, and how the speaker hands it on.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Role, SharedString, div};
use onyx_guests::{Host, Person};
use onyx_ui::components::{Room, icon_button, word_button};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::GuestsPanel;

impl GuestsPanel {
    pub(crate) fn list(&self, cx: &Context<Self>) -> Option<Div> {
        let host = self.sharing.read(cx).host()?;
        let guests = host.people().iter().filter(|it| it.is_in());
        let guests: Vec<_> = guests.map(|it| self.guest(it, host, cx)).collect();
        if guests.is_empty() {
            return None;
        }
        let held = match host.control() {
            Some(_) => "You can still change slides as well.",
            None => "Only you have control.",
        };
        let held = div()
            .text_size(text::SMALL)
            .text_color(cx.strata().palette().muted.hsla())
            .child(held);
        let list = div()
            .id("guest-list")
            .role(Role::List)
            .aria_label("Guests in this presentation")
            .test_support()
            .flex()
            .flex_col()
            .gap(space::TIGHT)
            .children(guests);
        Some(
            div()
                .flex()
                .flex_col()
                .gap(space::SMALL)
                .child(list)
                .child(held),
        )
    }

    fn guest(&self, person: &Person, host: &Host, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let (id, name) = (person.id(), person.name().as_str());
        let number = usize::try_from(id.0).unwrap_or_default();
        let has_control = host.control() == Some(id);
        let state = match (has_control, person.line(), person.asks()) {
            (_, None, _) => Some("Not connected"),
            (true, Some(_), _) => Some("Has control"),
            (false, Some(_), true) => Some("Asks for control"),
            (false, Some(_), false) => None,
        };
        let words = state.map_or_else(|| name.to_owned(), |state| format!("{name}: {state}"));
        let (label, long, to) = if has_control {
            ("Take back", format!("Take control back from {name}"), None)
        } else {
            ("Give control", format!("Give control to {name}"), Some(id))
        };
        let (hands, removes) = (self.sharing.clone(), self.sharing.clone());
        let hand = word_button(("control", number), label, Room::Row)
            .accessibility_label(SharedString::from(long))
            .on_click(move |_, _, cx| hands.update(cx, |it, cx| it.hand_control(to, cx)));
        let out = SharedString::from(format!("Remove {name}"));
        let remove = icon_button(("remove", number), IconName::X, Room::Row)
            .accessibility_label(out.clone())
            .tooltip(out)
            .on_click(move |_, _, cx| removes.update(cx, |it, cx| it.remove(id, cx)));
        let state = state.map(|state| {
            div()
                .text_size(text::SMALL)
                .text_color(palette.muted.hsla())
                .child(state)
        });
        div()
            .id(("guest", number))
            .role(Role::ListItem)
            .aria_label(SharedString::from(words))
            .test_support()
            .px(space::SMALL)
            .py(space::TIGHT)
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .rounded(radius::CONTROL)
            .when(has_control, |row| row.bg(palette.selection.hsla()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(SharedString::from(name.to_owned())))
                    .children(state),
            )
            .child(hand)
            .child(remove)
    }
}
