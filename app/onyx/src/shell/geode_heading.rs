//! The line above the open folders of Geode, which folds them.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Role, Window, div, px, transparent_black};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, Hover, Logo, ToHsla as _, hover_on_base, logo};
use onyx_workbench::Sidebar;

use super::Shell;
use super::geode_list::HEIGHT;

impl Shell {
    /// Folds the list. It says how many folders there are, for when it is folded.
    pub(super) fn geode_heading(
        &self,
        count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let (accent, muted) = (palette.accent.hsla(), palette.muted.hsla());
        let hover = Hover::new("geodes-heading", window, cx);
        let open = self.sidebar.shows_folders();
        let arrow = if open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let fold = div()
            .id("geodes-heading")
            .role(Role::Button)
            .aria_label("Geodes")
            .aria_expanded(open)
            .tab_index(0)
            .flex_1()
            .min_w_0()
            .h(HEIGHT)
            .px(space::SMALL - px(1.0))
            .flex()
            .items_center()
            .gap(space::SMALL)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(transparent_black())
            .focus_visible(|row| row.border_color(accent))
            .bg(hover_on_base(&palette).opacity(hover.amount()))
            .text_sm()
            .cursor_pointer()
            .on_hover(hover.listener())
            .on_click(
                cx.listener(|shell, _, _, cx| shell.change_sidebar(cx, Sidebar::toggle_folders)),
            )
            .child(logo(Logo::Geode, px(16.0), cx))
            .child("Geodes")
            .child(
                div()
                    .flex_1()
                    .text_size(text::SMALL)
                    .text_color(muted)
                    .child(count.to_string()),
            )
            .child(Icon::new(arrow).with_size(px(14.0)).text_color(muted))
            .test_support();
        div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .pr(px(3.0))
            .child(fold)
            .child(Self::add_geode(cx))
    }
}
