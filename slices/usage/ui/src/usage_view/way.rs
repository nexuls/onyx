//! The way into folders with a click, and the way back: by a step, or to any folder around.

use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, FontWeight, Role, div, px};
use onyx_ui::components::{Room, icon_button};
use onyx_ui::tokens::radius;
use onyx_ui::{ActiveStrata as _, ToHsla as _};
use onyx_usage::{NodeId, NodeKind};

use super::results::ROOM_FOR_DETAILS;
use super::{Analysed, Page, UsageView, wanted};

/// The second click of a double one comes sooner than this. Who goes down folder by folder
/// is slower, also if the largest one is always at the same place.
const DOUBLE: Duration = Duration::from_millis(300);

impl UsageView {
    /// A part was clicked. A folder is entered, and a file is chosen, and then shown.
    pub(super) fn press(&mut self, node: NodeId, clicks: usize, cx: &mut Context<Self>) {
        let Page::Shown(result) = &self.page else {
            return;
        };
        let top = result.outline.top();
        let is_outward = result.tree.around(top).any(|id| id == node);
        let is_folder = matches!(result.tree.node(node).kind, NodeKind::Folder(_));
        // Something else is below the pointer since the first click of a double one.
        if !is_outward && self.entered.is_some_and(|at| at.elapsed() < DOUBLE) {
            return;
        }
        if clicks == 2 {
            self.show_file(node, cx);
        }
        self.entered = (is_folder && !is_outward && node != top).then(Instant::now);
        self.change(cx, |outline, tree| outline.visit(tree, node));
    }

    /// Goes to a file, if it is one and is chosen.
    pub(super) fn show_file(&self, node: NodeId, cx: &mut Context<Self>) {
        if let Page::Shown(result) = &self.page
            && result.outline.chosen() == node
            && !matches!(result.tree.node(node).kind, NodeKind::Folder(_))
        {
            cx.emit(wanted(&result.tree, node));
        }
    }

    pub(super) fn way_back(result: &Analysed, cx: &Context<Self>) -> impl IntoElement + use<> {
        let around = result.tree.node(result.outline.top()).parent;
        let words = match around {
            Some(folder) => format!("Back to {} (Esc)", result.name(folder)),
            None => "Back to the drives (Esc)".into(),
        };
        icon_button("usage-back", IconName::ArrowLeft, Room::Bar)
            .tooltip(words)
            .on_click(cx.listener(|view, _, window, cx| {
                view.take_focus(window, cx);
                view.back(cx);
            }))
    }

    /// The folders from the one that was analysed to the one that is shown. The ends matter
    /// most, so the middle is left out if there are many.
    pub(super) fn way(&self, result: &Analysed, cx: &Context<Self>) -> Div {
        let palette = cx.strata().palette();
        let (hover, text) = (palette.hover.hsla(), palette.text.hsla());
        let top = result.outline.top();
        let mut folders: Vec<_> = result.tree.around(top).collect();
        folders.reverse();
        folders.push(top);
        let most = if self.width >= ROOM_FOR_DETAILS { 5 } else { 3 };
        let left_out = folders.len().saturating_sub(most);
        let steps = folders.into_iter().enumerate();
        let steps = steps.filter(|(at, _)| *at == 0 || *at > left_out);
        let arrow = || Icon::new(IconName::ChevronRight).with_size(px(12.0));
        let steps = steps.map(|(at, folder)| {
            let name = result.name(folder);
            let step = div()
                .id(("usage-step", folder.number()))
                .role(Role::Link)
                .aria_label(name.clone())
                .test_support()
                .px(px(6.0))
                .py(px(3.0))
                .rounded(radius::CONTROL)
                .min_w_0()
                .truncate()
                .map(|step| {
                    if folder == top {
                        step.text_color(text).font_weight(FontWeight::SEMIBOLD)
                    } else {
                        step.cursor_pointer()
                            .hover(|step| step.bg(hover).text_color(text))
                    }
                })
                .on_click(cx.listener(move |view, _, window, cx| {
                    view.take_focus(window, cx);
                    view.press(folder, 1, cx);
                }))
                .child(name);
            div()
                .flex()
                .items_center()
                .min_w_0()
                .when(at > 0, |part| part.child(arrow()))
                .when(left_out > 0 && at == left_out + 1, |part| {
                    part.child("…").child(arrow())
                })
                .child(step)
        });
        div()
            .min_w_0()
            .flex()
            .items_center()
            .overflow_hidden()
            .text_sm()
            .text_color(palette.muted.hsla())
            .children(steps)
    }
}
