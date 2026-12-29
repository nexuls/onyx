//! [`Front`]: the two tabs beside the slides, and what stands above the notes.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Role, SharedString, div};
use onyx_guests::{Host, Person};
use onyx_ui::components::{PageTab, PageTabs};
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::{GuestsPanel, Sharing};

/// Which of the two the speaker looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Front {
    /// Only who has control stands above them, and who wants to join.
    Notes,
    /// Everything about them.
    Guests,
}

impl Sharing {
    /// `None` while the talk is not shared, since there is nothing to choose then.
    #[must_use]
    pub const fn front(&self) -> Option<Front> {
        if self.is_open() {
            Some(Front::Guests)
        } else if self.is_shared() {
            Some(Front::Notes)
        } else {
            None
        }
    }

    /// Whether anybody waits at the door.
    #[must_use]
    pub fn has_knock(&self) -> bool {
        let mut people = self.host().into_iter().flat_map(Host::people);
        people.any(|it| !it.is_in())
    }
}

impl GuestsPanel {
    pub(crate) fn tabs(&self, front: Front, cx: &Context<Self>) -> impl IntoElement + use<> {
        let tab = |page, title, icon| PageTab { page, title, icon };
        let tabs = vec![
            tab(Front::Notes, "Notes", IconName::FileText),
            tab(Front::Guests, "Guests", IconName::Users),
        ];
        let sharing = self.sharing.clone();
        let id = ("talk-tabs", cx.entity_id());
        PageTabs::new(id, front, tabs, move |page, _, cx| {
            sharing.update(cx, |sharing, cx| {
                if sharing.front() != Some(page) {
                    sharing.toggle_panel(cx);
                }
            });
        })
    }

    /// Who has control, and who would like to have it.
    pub(crate) fn holder(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let host = self.sharing.read(cx).host()?;
        let palette = cx.strata().palette();
        let holder = host
            .people()
            .iter()
            .find(|it| Some(it.id()) == host.control());
        let held = holder.map_or_else(
            || "You have control".to_owned(),
            |guest| format!("{} has control", guest.name()),
        );
        let asking: Vec<_> = host.people().iter().filter(|it| Person::asks(it)).collect();
        let words = match asking.as_slice() {
            [] => held,
            [one] => format!("{held}. {} asks for it.", one.name()),
            many => format!("{held}. {} guests ask for it.", many.len()),
        };
        let words = SharedString::from(words);
        let (border, back) = if holder.is_none() {
            (palette.accent, palette.selection)
        } else {
            (palette.hairline, palette.raised)
        };
        let line = div()
            .id("holder")
            .role(Role::Status)
            .aria_label(words.clone())
            .test_support()
            .px(space::SMALL)
            .py(space::TIGHT)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(border.hsla())
            .bg(back.hsla())
            .text_sm()
            .child(words);
        Some(line)
    }
}
