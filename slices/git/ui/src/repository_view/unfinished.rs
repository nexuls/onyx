//! The line about a merge or other work of git that was stopped half way, and the ways out
//! of it. Solving conflicts is left to an editor or a terminal.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, FontWeight, Role, SharedString, div, px};
use onyx_git::{Action, ChangeKind, RepoPath, State, Unfinished};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{RepositoryEvent, RepositoryView};
use crate::repository_model::RepositoryModel;
use crate::{Ground, Repositories, words};

impl RepositoryView {
    /// `None` while nothing waits to be finished.
    pub(super) fn unfinished(
        &self,
        model: &Entity<RepositoryModel>,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let state = model.read(cx).state()?;
        let unfinished = state.unfinished.as_ref()?;
        let conflicts = conflicts(state);
        let (title, hint) = words::unfinished_line(unfinished, conflicts.len());
        let size = if self.ground == Ground::Base {
            Room::Row
        } else {
            Room::Bar
        };
        let is_merge = *unfinished == Unfinished::Merge;
        let conclude = (is_merge && conflicts.is_empty()).then(|| {
            let model = model.clone();
            word_button("conclude", "Commit the merge", size)
                .primary()
                .on_click(move |_, _, cx| {
                    model.update(cx, |model, cx| model.act(Action::ConcludeMerge, cx));
                })
        });
        let abort = is_merge.then(|| {
            let (model, repositories) = (model.clone(), self.repositories.clone());
            word_button("abort", "Abort…", size).on_click(move |_, _, cx| {
                let root = model.read(cx).repository().root().clone();
                let files = conflicts.clone();
                repositories.update(cx, |_, cx| Repositories::doubt_abort(root, files, cx));
            })
        });
        // Once a click is enough, nobody needs it.
        let terminal = conclude.is_none().then(|| {
            word_button("terminal", "Terminal", size)
                .icon(IconName::SquareTerminal)
                .tooltip("Open a terminal in the repository")
                .on_click(cx.listener(|_, _, _, cx| cx.emit(RepositoryEvent::TerminalWanted)))
        });

        let palette = cx.strata().palette();
        let ground = self.ground.color(&palette);
        let ink = palette.readable_on(palette.danger, ground);
        let title = SharedString::from(title);
        let head = div()
            .flex()
            .items_center()
            .gap(space::SMALL)
            .child(
                Icon::new(IconName::TriangleAlert)
                    .with_size(px(14.0))
                    .text_color(ink.hsla()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .child(title.clone()),
            );
        let hint = div()
            .text_size(text::SMALL)
            .text_color(palette.muted.hsla())
            .child(hint);
        let buttons = div()
            .pt(space::TIGHT)
            .flex()
            .flex_wrap()
            .gap(space::SMALL)
            .children(conclude)
            .children(terminal)
            .children(abort);
        let line = div()
            .id("unfinished")
            .role(Role::Status)
            .aria_label(title)
            .test_support()
            .flex_none()
            .mx(space::SMALL)
            .mb(space::SMALL)
            .p(space::SMALL)
            .flex()
            .flex_col()
            .gap(space::TIGHT)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(palette.hairline.hsla())
            .text_sm();
        Some(line.child(head).child(hint).child(buttons))
    }
}

/// The files that have both versions.
fn conflicts(state: &State) -> Vec<RepoPath> {
    let changes = state.status.changes.iter();
    let conflicts = changes.filter(|change| matches!(change.kind, ChangeKind::Conflict(_)));
    conflicts.map(|change| change.path.clone()).collect()
}
