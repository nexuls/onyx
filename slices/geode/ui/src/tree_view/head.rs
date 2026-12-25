//! The line above the tree: which folder it is, and what can be made in it.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, SharedString, div, px, transparent_black};
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, FileTarget as _, ToHsla as _};

use super::{TreeEvent, TreeView};

impl TreeView {
    pub(super) fn head(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let root = self.root();
        let path = SharedString::from(root.as_path().display().to_string());
        let name = root.name();
        let name = name.map_or_else(|| path.clone(), |name| name.display().to_string().into());
        let button = |id: &'static str, icon, tooltip: &'static str| {
            Button::new(id).ghost().xsmall().icon(icon).tooltip(tooltip)
        };
        let (target, into, this) = (root.clone(), root.clone(), cx.weak_entity());
        div()
            .id("tree-head")
            .aria_label(path)
            .test_support()
            .flex_none()
            .mx(space::SMALL)
            .pl(space::SMALL - px(1.0))
            .h(px(32.0))
            .flex()
            .items_center()
            .gap(px(2.0))
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(transparent_black())
            // The way to put files into the folder itself.
            .take_files(
                move |held, wish| held.fits(&target, wish),
                move |files, _, cx| {
                    let into = into.clone();
                    // Fails only while the window closes.
                    let _ = this.update(cx, |_, cx| {
                        cx.emit(TreeEvent::FilesDropped { files, into });
                    });
                },
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.muted.hsla())
                    .child(name),
            )
            .child(button("new-file", IconName::FilePlus, "New file").on_click(
                cx.listener(|view, _, _, cx| cx.emit(TreeEvent::NewFileWanted(view.folder()))),
            ))
            .child(
                button("new-folder", IconName::FolderPlus, "New folder").on_click(cx.listener(
                    |view, _, _, cx| {
                        cx.emit(TreeEvent::NewFolderWanted(view.folder()));
                    },
                )),
            )
            .child(
                button("fold-all", IconName::ChevronsDownUp, "Fold everything")
                    .on_click(cx.listener(|view, _, _, cx| view.fold_all(cx))),
            )
    }
}
