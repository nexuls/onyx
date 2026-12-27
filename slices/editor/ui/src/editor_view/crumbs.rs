//! The way to the file, one step for each folder. A step leads to its folder.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Role, SharedString, div, px};
use onyx_core::AbsPath;
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{EditorEvent, EditorView, Way};

/// More folders than this are left out in the middle.
const MOST: usize = 4;

impl EditorView {
    /// The folders around the file, the outermost first.
    fn way(&self) -> Vec<(AbsPath, SharedString)> {
        let mut way = Vec::new();
        let mut next = self.path.parent();
        while let Some(folder) = next {
            if let Way::From(start, name) = &self.way
                && *start == folder
            {
                way.push((folder, name.clone()));
                break;
            }
            next = folder.parent();
            let name = name(&folder);
            way.push((folder, name));
        }
        way.reverse();
        way
    }

    pub(super) fn crumbs(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let (hover, text) = (palette.hover.hsla(), palette.text.hsla());
        let way = self.way();
        let left_out = way.len().saturating_sub(MOST);
        let arrow = || {
            Icon::new(IconName::ChevronRight)
                .with_size(px(12.0))
                .flex_none()
        };
        let steps = way.into_iter().enumerate();
        // The first, then those at the end.
        let steps = steps.filter(|(at, _)| *at == 0 || *at > left_out);
        let steps: Vec<_> = steps
            .map(|(at, (folder, name))| {
                let step = div()
                    .id(("step", at))
                    .role(Role::Link)
                    .aria_label(name.clone())
                    .test_support()
                    .px(px(5.0))
                    .py(px(2.0))
                    .rounded(radius::CONTROL)
                    .min_w_0()
                    .truncate()
                    .cursor_pointer()
                    .hover(|step| step.bg(hover).text_color(text))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(EditorEvent::FolderWanted(folder.clone()));
                    }))
                    .child(name);
                let gap = left_out > 0 && at == 0;
                div()
                    .flex()
                    .items_center()
                    .min_w_0()
                    .child(step)
                    .child(arrow())
                    .when(gap, |step| step.child("…").child(arrow()))
            })
            .collect();
        div()
            .id("way")
            .role(Role::Navigation)
            .aria_label("Way to the file")
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .overflow_hidden()
            .text_sm()
            .text_color(palette.muted.hsla())
            .children(steps)
            // The name of the file gives way last.
            .child(
                div()
                    .flex_none()
                    .max_w_full()
                    .truncate()
                    .px(space::TIGHT)
                    .text_color(text)
                    .child(name(&self.path)),
            )
    }
}

/// The last part of a path, or all of it for the root of a drive.
fn name(path: &AbsPath) -> SharedString {
    match path.name() {
        Some(name) => name.display().to_string().into(),
        None => path.as_path().display().to_string().into(),
    }
}
