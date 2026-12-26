//! What git or a hook has said about the last attempt to commit.
//!
//! A hook that lets a commit pass can still have a warning, so both are shown, word for
//! word. It stays until the next attempt, or until the user has read it.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, Role, div, px};
use onyx_ui::components::{Room, icon_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::CommitBox;
use crate::repository_model::{RepositoryModel, Verdict};

impl CommitBox {
    pub(super) fn verdict(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let verdict = self.model.as_ref()?.0.read(cx).verdict()?;
        let palette = cx.strata().palette();
        let ground = self.ground.color(&palette);
        let (title, words, role, ink) = match verdict {
            Verdict::Refused { title, words } => {
                let ink = palette.readable_on(palette.danger, ground);
                (*title, words.clone(), Role::Alert, ink)
            }
            Verdict::Passed(words) => (
                "The commit was made",
                words.clone(),
                Role::Status,
                palette.muted,
            ),
        };
        let hide = icon_button("hide-verdict", IconName::X, Room::Row)
            .tooltip("Hide this")
            .accessibility_label("Hide what was said")
            .on_click(cx.listener(|view, _, _, cx| {
                if let Some((model, _)) = &view.model {
                    model.update(cx, RepositoryModel::forget_verdict);
                }
            }));
        let head = div()
            .flex()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(title),
            )
            .child(hide);
        let said = div()
            .id("verdict")
            .role(role)
            .aria_label(format!("{title}: {words}"))
            .test_support()
            .flex()
            .flex_col()
            .gap(space::TIGHT)
            .text_size(text::SMALL)
            .child(head)
            .child(
                div()
                    .id("words")
                    .max_h(px(140.0))
                    .overflow_y_scrollbar()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_color(ink.hsla())
                    .child(words),
            );
        Some(said)
    }
}
