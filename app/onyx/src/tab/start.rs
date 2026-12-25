//! [`StartView`]: what Geode shows before anything is open.
//!
//! It says where the user is, and what can be done from here. The buttons send
//! the same commands as the keys that are written on them.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    Action, App, Context, FocusHandle, Focusable, FontWeight, KeyBinding, Role, SharedString,
    Window, div, px, transparent_black,
};
use onyx_core::AbsPath;
use onyx_geode_ui::ToggleGeode;
use onyx_terminal_ui::OpenShell;
use onyx_ui::components::KeyCaps;
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, Hover, ToHsla as _};
use onyx_workbench_ui::FocusSidebar;

use super::label;

/// The page of one folder.
pub(crate) struct StartView {
    folder: AbsPath,
    focus: FocusHandle,
}

impl StartView {
    pub(super) fn new(folder: AbsPath, cx: &Context<Self>) -> Self {
        Self {
            folder,
            focus: cx.focus_handle(),
        }
    }

    pub(super) const fn folder(&self) -> &AbsPath {
        &self.folder
    }

    /// A command with its key.
    fn command(
        icon: IconName,
        words: &'static str,
        action: &dyn Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let accent = palette.accent.hsla();
        let hover = Hover::new(words, window, cx);
        let key = key_of(action, window);
        let action = action.boxed_clone();
        div()
            .id(words)
            .role(Role::Button)
            .aria_label(words)
            .tab_index(0)
            .h(px(36.0))
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(transparent_black())
            .focus_visible(|row| row.border_color(accent))
            .bg(palette.hover.hsla().opacity(hover.amount()))
            .on_hover(hover.listener())
            .on_click(cx.listener(move |view, _, window, cx| {
                // The command starts here, whatever had the keys before.
                window.focus(&view.focus, cx);
                window.dispatch_action(action.boxed_clone(), cx);
            }))
            .child(
                Icon::new(icon)
                    .with_size(px(16.0))
                    .text_color(palette.muted.hsla()),
            )
            .child(div().flex_1().min_w_0().truncate().child(words))
            .children(key.as_ref().map(KeyCaps::of))
            .test_support()
    }
}

/// The key that was bound last, which is the one that people see elsewhere.
fn key_of(action: &dyn Action, window: &Window) -> Option<KeyBinding> {
    window.highest_precedence_binding_for_action(action)
}

impl Focusable for StartView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for StartView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let path = SharedString::from(self.folder.as_path().display().to_string());
        let commands = [
            (
                IconName::FolderTree,
                "Choose a file in the tree",
                &FocusSidebar as &dyn Action,
            ),
            (IconName::SquareTerminal, "Open a terminal", &OpenShell),
            (IconName::ArrowLeft, "Back to the explorer", &ToggleGeode),
        ];
        let commands =
            commands.map(|(icon, words, action)| Self::command(icon, words, action, window, cx));
        let title = div()
            .flex()
            .flex_col()
            .items_center()
            .w_full()
            .gap(space::TIGHT)
            .child(
                Icon::new(IconName::Gem)
                    .with_size(px(40.0))
                    .text_color(palette.accent.hsla()),
            )
            .child(
                div()
                    .max_w_full()
                    .mt(space::SMALL)
                    .truncate()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(label::name(&self.folder)),
            )
            .child(
                div()
                    .max_w_full()
                    .truncate()
                    .text_sm()
                    .text_color(palette.muted.hsla())
                    .child(path),
            );
        div()
            .id("start")
            .role(Role::Document)
            .aria_label("Start")
            .track_focus(&self.focus)
            .test_support()
            .size_full()
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .p(space::LARGE)
            .child(
                div()
                    .w_full()
                    .max_w(px(340.0))
                    .flex()
                    .flex_col()
                    .gap(space::LARGE)
                    .child(title)
                    .child(div().flex().flex_col().text_sm().children(commands)),
            )
    }
}
