//! [`Front`]: the two tabs beside the slides, and what stands above the notes.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, EntityId, Role, SharedString, div};
use onyx_guests::{Host, Person};
use onyx_ui::components::{PageTab, PageTabs};
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::connections::held;
use crate::numbers::capital;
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
        let sharing = self.sharing.clone();
        front_tabs(cx.entity_id(), front, move |page, cx| {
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
        let held = capital(&held(host));
        let asking: Vec<_> = host.people().iter().filter(|it| Person::asks(it)).collect();
        let words = match asking.as_slice() {
            [] => held,
            [one] => format!("{held}. {} asks for it.", one.name()),
            many => format!("{held}. {} guests ask for it.", many.len()),
        };
        Some(holder_line(words.into(), host.control().is_none(), cx))
    }
}

/// The two tabs beside the slides.
pub(crate) fn front_tabs(
    id: EntityId,
    front: Front,
    choose: impl Fn(Front, &mut App) + 'static,
) -> PageTabs<Front> {
    let tab = |page, title, icon| PageTab { page, title, icon };
    let tabs = vec![
        tab(Front::Notes, "Notes", IconName::FileText),
        tab(Front::Guests, "Guests", IconName::Users),
    ];
    PageTabs::new(("talk-tabs", id), front, tabs, move |page, _, cx| {
        choose(page, cx);
    })
}

/// The line that tells who has control. It stands out if that is whoever looks at it.
pub(crate) fn holder_line(
    words: SharedString,
    is_ours: bool,
    cx: &App,
) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let (border, back) = if is_ours {
        (palette.accent, palette.selection)
    } else {
        (palette.hairline, palette.raised)
    };
    div()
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
        .child(words)
}
