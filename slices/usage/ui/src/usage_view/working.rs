//! What is shown while a folder is analysed.

use gpui_kit::component::spinner::Spinner;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, FontWeight, Role, div, px, relative};
use onyx_core::ByteSize;
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, figures};

use super::target::{Nature, Target};
use super::{UsageView, Working};
use crate::words;

impl UsageView {
    pub(super) fn working(working: &Working, cx: &Context<Self>) -> AnyElement {
        let palette = cx.strata().palette();
        let (target, muted) = (&working.target, palette.muted.hsla());
        let title = format!("Analysing {}", target.name);
        let found = working.progress.as_ref().map(|progress| {
            let items = words::items(progress.items);
            format!("{} in {items}", progress.size)
        });
        let folder = working.progress.as_ref();
        let folder = folder.map(|it| it.folder.as_path().display().to_string());
        let size = working.progress.as_ref().map(|it| it.size);
        let part = size.and_then(|size| done(target, size));
        let bar = part.map(|part| {
            let filled = div()
                .h_full()
                .rounded_full()
                .w(relative(part))
                .bg(palette.accent.hsla());
            let track = div().w_full().h(px(4.0)).rounded_full();
            track.bg(palette.hairline.hsla()).child(filled)
        });
        let stop = word_button("usage-stop", "Stop", Room::Open)
            .on_click(cx.listener(|view, _, _, cx| view.back(cx)));
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("usage-progress")
                    .role(Role::Status)
                    .aria_label(title.clone())
                    .w(px(380.0))
                    .max_w_full()
                    .px(space::MEDIUM)
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(space::SMALL)
                    .child(Spinner::new().color(muted))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(
                        div()
                            .text_sm()
                            .font_features(figures())
                            .child(found.unwrap_or_else(|| "Starting…".into())),
                    )
                    .children(bar)
                    .child(
                        // Always there, so that the button stays in its place.
                        div()
                            .w_full()
                            .h(px(18.0))
                            .text_center()
                            .truncate()
                            .text_size(text::SMALL)
                            .text_color(muted)
                            .children(folder),
                    )
                    .child(div().pt(space::SMALL).child(stop)),
            )
            .into_any_element()
    }
}

/// How much of a drive was seen. Nobody knows that for a folder.
fn done(target: &Target, size: ByteSize) -> Option<f32> {
    let Nature::Drive(_) = target.nature else {
        return None;
    };
    let used = target.capacity?.used().bytes();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "a bar needs only a few digits"
    )]
    let part = (size.bytes() as f64 / used.max(1) as f64) as f32;
    // What cannot be read is missing, and what was written since is too much.
    Some(part.min(1.0))
}
