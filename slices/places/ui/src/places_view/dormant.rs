//! What the line of a drive that is not mounted shows. It is quieter than the others,
//! and gets its colour with its files.

use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, SharedString, Stateful, div};
use onyx_core::{DormantVolume, Lock};
use onyx_ui::tokens::text;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::drive::{arrange, field, heading};

pub(super) fn fill_with_dormant(
    line: Stateful<Div>,
    volume: &DormantVolume,
    icon: IconName,
    busy: bool,
    cx: &App,
) -> Stateful<Div> {
    let muted = cx.strata().palette().muted.hsla();
    let (state, tip) = match volume.lock {
        Lock::Open => ("Not mounted", "Mount and open"),
        Lock::Locked => ("Locked", "Unlock and open"),
    };
    let state = if busy { "Mounting…" } else { state };
    let below = div().text_size(text::SMALL).text_color(muted).child(state);
    let size = SharedString::from(volume.size.to_string());
    arrange(line, field(icon, muted))
        .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .text_color(muted)
                .child(heading(volume.name.clone().into(), Some(size), cx))
                .child(below),
        )
}
