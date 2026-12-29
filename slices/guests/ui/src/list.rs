//! Everybody in the talk as cards, the speaker first. The one with control stands out, and a
//! click on a card hands control on.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Role, SharedString, div};
use onyx_guests::talk::GuestId;
use onyx_guests::{Host, Person};
use onyx_ui::components::{Room, icon_button};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::GuestsPanel;

/// What a click on a card does: what it is called, and who has control then.
type Click = (SharedString, Option<GuestId>);

/// What stands on a card.
struct Card {
    /// The speaker has 0, which no guest gets.
    number: usize,
    name: SharedString,
    state: &'static str,
    has_control: bool,
    /// Without it, the card is only looked at.
    click: Option<Click>,
    /// The small button at the end.
    button: AnyElement,
}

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
        let list = div()
            .id("guest-list")
            .role(Role::List)
            .aria_label("Everybody in this presentation")
            .test_support()
            .grid()
            .grid_cols(2)
            .gap(space::SMALL)
            .child(self.speaker(host, cx))
            .children(guests);
        let all = div().flex().flex_col().gap(space::SMALL);
        Some(all.child(list).children(help))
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
            click: (!has_control).then(|| ("Take control back".into(), None)),
            button: rename.into_any_element(),
        };
        self.card(card, cx)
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
            (true, _) => Some((format!("Take control back from {name}").into(), None)),
            (false, true) => Some((format!("Give control to {name}").into(), Some(id))),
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
            button: remove.into_any_element(),
        };
        self.card(card, cx)
    }

    fn card(&self, card: Card, cx: &Context<Self>) -> AnyElement {
        let palette = cx.strata().palette();
        let (border, back) = if card.has_control {
            (palette.accent, palette.selection)
        } else {
            (palette.hairline, palette.raised)
        };
        let label = SharedString::from(format!("{}: {}", card.name, card.state));
        let state = div()
            .truncate()
            .text_size(text::SMALL)
            .when(!card.has_control, |it| it.text_color(palette.muted.hsla()))
            .child(card.state);
        let words = div()
            .id(("hand-control", card.number))
            .flex_1()
            .min_w_0()
            .pl(space::SMALL)
            .py(space::SMALL)
            .rounded_l(radius::CONTROL)
            .text_sm()
            .child(div().truncate().child(card.name))
            .child(state);
        let words = match card.click {
            None => words.into_any_element(),
            Some((does, to)) => {
                let (sharing, tip) = (self.sharing.clone(), does.clone());
                words
                    .role(Role::Button)
                    .aria_label(does)
                    .test_support()
                    .tab_index(0)
                    .cursor_pointer()
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    .focus_visible(|it| it.bg(palette.hover.hsla()))
                    .on_click(move |_, _, cx| {
                        sharing.update(cx, |it, cx| it.hand_control(to, cx));
                    })
                    .into_any_element()
            }
        };
        div()
            .id(("guest", card.number))
            .role(Role::ListItem)
            .aria_label(label)
            .test_support()
            .min_w_0()
            .flex()
            .items_center()
            .pr(space::TIGHT)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(border.hsla())
            .bg(back.hsla())
            .when(!card.has_control, |it| {
                it.hover(|it| it.border_color(palette.muted.hsla()))
            })
            .child(words)
            .child(card.button)
            .into_any_element()
    }
}
