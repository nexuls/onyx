//! [`overview`]: how many files were chosen, where nobody wants to wait until each of them
//! was looked at.

use gpui_kit::prelude::*;
use gpui_kit::{App, FontWeight, div};
use onyx_core::ByteSize;
use onyx_properties::Kinds;
use onyx_ui::ActiveStrata as _;
use onyx_ui::tokens::space;

use crate::properties_view::{Form, line, value};
use crate::words;

/// Says what is known without reading anything. `size` is `None` if folders are among
/// them, whose size nobody knows.
pub fn overview(kinds: Kinds, size: Option<ByteSize>, cx: &App) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let line = |label| line(label, Form::Sidebar, &palette);
    let number = (kinds.files + kinds.folders + kinds.links) as u64;
    let heading = format!("{} items", words::grouped(number));
    div()
        .p(space::MEDIUM)
        .flex()
        .flex_col()
        .child(
            div()
                .pb(space::SMALL)
                .font_weight(FontWeight::SEMIBOLD)
                .child(heading),
        )
        .child(line("Type").child(value(words::many_kinds(kinds))))
        .children(size.map(|size| line("Size").child(value(size.to_string()))))
}
