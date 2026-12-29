//! Those who wait at the door. Only the speaker sees them, whatever else is open.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Role, SharedString, div};
use onyx_guests::Person;
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::GuestsPanel;

impl GuestsPanel {
    pub(crate) fn knocks(&self, cx: &Context<Self>) -> Option<Div> {
        let host = self.sharing.read(cx).host()?;
        let waiting: Vec<_> = host.people().iter().filter(|it| !it.is_in()).collect();
        let knocks = waiting.iter().map(|person| self.knock(person, cx));
        let knocks = div().flex().flex_col().gap(space::SMALL).children(knocks);
        (!waiting.is_empty()).then_some(knocks)
    }

    fn knock(&self, person: &Person, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let (id, name) = (person.id(), person.name().as_str());
        let number = usize::try_from(id.0).unwrap_or_default();
        let words = SharedString::from(format!("{name} wants to join"));
        let (admits, refuses) = (self.sharing.clone(), self.sharing.clone());
        let admit = word_button(("admit", number), "Admit", Room::Bar)
            .primary()
            .accessibility_label(SharedString::from(format!("Admit {name}")))
            .on_click(move |_, _, cx| admits.update(cx, |it, cx| it.admit(id, cx)));
        let refuse = word_button(("refuse", number), "Refuse", Room::Bar)
            .accessibility_label(SharedString::from(format!("Refuse {name}")))
            .on_click(move |_, _, cx| refuses.update(cx, |it, cx| it.remove(id, cx)));
        div()
            .id(("knock", number))
            .role(Role::Alert)
            .aria_label(words.clone())
            .test_support()
            .p(space::SMALL)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space::SMALL)
            .rounded(radius::CONTROL)
            .bg(palette.selection.hsla())
            .text_sm()
            .child(div().flex_1().min_w_0().child(words))
            .child(admit)
            .child(refuse)
    }
}
