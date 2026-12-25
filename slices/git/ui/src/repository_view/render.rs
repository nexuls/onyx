//! Puts the branch, the changes and the history below each other.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, Context, DragMoveEvent, FontWeight, Role, SharedString, Window, div, px,
    relative,
};
use onyx_ui::components::ResizeHandle;
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::RepositoryView;
use crate::actions::{REPOSITORY, ReadAgain};
use crate::folder::Whereabouts;

/// The edge between the changes and the history on its way.
struct DraggedEdge;

impl Render for DraggedEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size(px(0.0))
    }
}

impl Render for RepositoryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.catch_up(cx);
        let palette = cx.strata().palette();
        let content = match self.model.read(cx).whereabouts() {
            Whereabouts::Unknown => None,
            Whereabouts::Nowhere => Some(nothing(cx)),
            Whereabouts::In(_) => Some(self.parts(cx)),
        };
        div()
            .id("repository")
            .role(Role::Group)
            .aria_label("Repository")
            .test_support()
            .key_context(REPOSITORY)
            .on_action(cx.listener(|view, _: &ReadAgain, _, cx| view.refresh(cx)))
            .size_full()
            .overflow_hidden()
            .bg(palette.sheet.hsla())
            .text_color(palette.text.hsla())
            .children(content)
    }
}

impl RepositoryView {
    fn parts(&self, cx: &Context<Self>) -> AnyElement {
        let palette = cx.strata().palette();
        let files = self.files.read(cx);
        let changes = if files.is_empty() {
            let words = "Nothing has changed.";
            div()
                .id("no-changes")
                .role(Role::Status)
                .aria_label(words)
                .test_support()
                .flex_none()
                .px(space::MEDIUM)
                .pb(space::SMALL)
                .text_sm()
                .text_color(palette.muted.hsla())
                .child(words)
                .into_any_element()
        } else {
            // No higher than needed, so that a few changes leave the rest to the
            // history.
            div()
                .flex_none()
                .h(files.height(cx))
                .max_h(relative(self.repositories.read(cx).looks().changes()))
                .child(self.files.clone())
                .into_any_element()
        };
        let edge = ResizeHandle::new("changes-edge", "Resize changes", Axis::Vertical)
            .flex_none()
            .h(space::SMALL)
            .w_full()
            .border_t_1()
            .border_color(palette.hairline.hsla())
            .on_drag(DraggedEdge, |_, _, _, cx| cx.new(|_| DraggedEdge));
        div()
            .size_full()
            .flex()
            .flex_col()
            .on_drag_move(
                cx.listener(|view, event: &DragMoveEvent<DraggedEdge>, _, cx| {
                    let height = event.event.position.y - event.bounds.top();
                    let share = height / event.bounds.size.height;
                    view.repositories.update(cx, |repositories, cx| {
                        let looks = repositories.looks().with_changes(share);
                        repositories.set_looks(looks, cx);
                    });
                }),
            )
            .children(self.branch(cx).map(|branch| branch_line(branch, cx)))
            .child(changes)
            .child(edge)
            .child(div().flex_1().min_h_0().child(self.history.clone()))
            .into_any_element()
    }
}

fn branch_line(branch: SharedString, cx: &Context<RepositoryView>) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    div()
        .id("branch")
        .role(Role::Status)
        .aria_label("Branch")
        .aria_value(branch.clone())
        .test_support()
        .flex_none()
        .h(px(36.0))
        .px(space::MEDIUM)
        .flex()
        .items_center()
        .gap(space::SMALL)
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .child(
            Icon::new(IconName::GitBranch)
                .with_size(px(14.0))
                .flex_none()
                .text_color(palette.muted.hsla()),
        )
        .child(div().min_w_0().truncate().child(branch))
}

fn nothing(cx: &Context<RepositoryView>) -> AnyElement {
    let words = "This folder is in no git repository.";
    let message = div()
        .id("nowhere")
        .role(Role::Status)
        .aria_label(words)
        .child(words);
    div()
        .p(space::LARGE)
        .text_sm()
        .text_center()
        .text_color(cx.strata().palette().muted.hsla())
        .child(message.test_support())
        .into_any_element()
}
