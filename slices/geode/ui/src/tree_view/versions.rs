//! What version control says about the folder: marks in the tree, and the branch below
//! it. The app hands it in, since this slice does not know where it comes from.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Role, SharedString, div, px, transparent_black};
use onyx_core::{AbsPath, Mark, Versions};
use onyx_ui::tokens::{bar, radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{TreeEvent, TreeView};

impl TreeView {
    /// Marks changed files and names the branch. `None` where there is no repository.
    pub fn set_versions(&mut self, versions: Option<Versions>, cx: &mut Context<Self>) {
        self.versions = versions;
        cx.notify();
    }

    /// The mark of something in the tree, if something happened to it.
    #[must_use]
    pub fn mark(&self, path: &AbsPath) -> Option<Mark> {
        self.versions.as_ref()?.marks.of(path)
    }

    /// The branch, as below the tree.
    #[must_use]
    pub fn branch(&self) -> Option<SharedString> {
        let versions = self.versions.as_ref()?;
        Some(versions.branch.clone().into())
    }

    /// The line with the branch.
    pub(super) fn branch_line(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let branch = self.branch()?;
        let palette = cx.strata().palette();
        let (text, accent) = (palette.text.hsla(), palette.accent.hsla());
        let line = div()
            .id("branch")
            .role(Role::Button)
            .aria_label("Branch")
            .aria_value(branch.clone())
            .test_support()
            .tab_index(0)
            .cursor_pointer()
            .border_1()
            .border_color(transparent_black())
            .rounded(radius::CONTROL)
            .hover(|branch| branch.text_color(text))
            .focus_visible(|branch| branch.border_color(accent))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(TreeEvent::BranchPressed)))
            .flex_none()
            .h(bar::FOOTER)
            // Below the icons of the tree.
            .pl(space::SMALL * 2.0)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .text_xs()
            .text_color(palette.muted.hsla())
            .child(Icon::new(IconName::GitBranch).with_size(px(12.0)))
            .child(div().min_w_0().truncate().child(branch));
        Some(line)
    }
}
