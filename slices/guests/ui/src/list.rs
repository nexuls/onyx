//! Everybody in the talk as cards, the speaker first. The one with control stands out, and a
//! click on a card hands control on.

use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Div, SharedString, div};
use onyx_guests::talk::GuestId;
use onyx_guests::{Host, Person};
use onyx_ui::components::{Room, icon_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::GuestsPanel;
use crate::card::{Card, Click, cards};

impl GuestsPanel {
    pub(crate) fn list(&self, cx: &Context<Self>) -> Option<Div> {
        let host = self.sharing.read(cx).host()?;
        let guests = host.people().iter().filter(|it| it.is_in());
        let guests: Vec<_> = guests.map(|it| self.guest(it, host, cx)).collect();
        let help = match (host.control(), guests.is_empty()) {
            (None, true) => None,
            (None, false) => Some("Click a guest to give them control."),
            (Some(_), _) => {
                Some("You can still change slides. Click the card again to take control back.")
            }
        };
        let help = help.map(|help| {
            div()
                .text_size(text::SMALL)
                .text_color(cx.strata().palette().muted.hsla())
                .child(help)
        });
        let everybody = std::iter::once(self.speaker(host, cx)).chain(guests);
        let all = div().flex().flex_col().gap(space::SMALL);
        Some(all.child(cards(everybody)).children(help))
    }

    /// The speaker has control whenever no guest has it.
    fn speaker(&self, host: &Host, cx: &Context<Self>) -> AnyElement {
        if let Some(field) = self.name_field(cx) {
            return field;
        }
        let has_control = host.control().is_none();
        let rename = icon_button("rename-host", IconName::Pencil, Room::Row)
            .accessibility_label("Change your name")
            .tooltip("Change your name. All guests see it.")
            .on_click(cx.listener(|_, _, window, cx| Self::rename(window, cx)));
        let card = Card {
            number: 0,
            name: format!("{} (you)", host.name()).into(),
            state: if has_control {
                "Has control"
            } else {
                "Presenting"
            },
            has_control,
            click: (!has_control).then(|| self.click("Take control back".into(), None)),
            button: Some(rename.into_any_element()),
        };
        card.draw(cx)
    }

    fn guest(&self, person: &Person, host: &Host, cx: &Context<Self>) -> AnyElement {
        let (id, name) = (person.id(), person.name().as_str());
        let number = usize::try_from(id.0).unwrap_or_default();
        let has_control = host.control() == Some(id);
        let is_here = person.line().is_some();
        let state = match (is_here, has_control, person.asks()) {
            (false, _, _) => "Not connected",
            (true, true, _) => "Has control",
            (true, false, true) => "Asks for control",
            (true, false, false) => "Watching",
        };
        // Whoever is not there cannot get control, but can lose it.
        let click = match (has_control, is_here) {
            (true, _) => Some(self.click(format!("Take control back from {name}").into(), None)),
            (false, true) => Some(self.click(format!("Give control to {name}").into(), Some(id))),
            (false, false) => None,
        };
        let removes = self.sharing.clone();
        let out = SharedString::from(format!("Remove {name}"));
        let remove = icon_button(("remove", number), IconName::X, Room::Row)
            .accessibility_label(out.clone())
            .tooltip(out)
            .on_click(move |_, _, cx| removes.update(cx, |it, cx| it.remove(id, cx)));
        let card = Card {
            number,
            name: name.to_owned().into(),
            state,
            has_control,
            click,
            button: Some(remove.into_any_element()),
        };
        card.draw(cx)
    }

    /// Gives control to somebody, or takes it back.
    fn click(&self, name: SharedString, to: Option<GuestId>) -> Click {
        let sharing = self.sharing.clone();
        let act = move |cx: &mut App| sharing.update(cx, |it, cx| it.hand_control(to, cx));
        Click {
            name,
            act: Box::new(act),
        }
    }
}
