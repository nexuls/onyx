//! Puts the tree together, and connects its commands.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{Axis, Context, Role, SharedString, Window, div, uniform_list};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, scroll_fade};

use super::TreeView;
use crate::actions::{self, TREE};

impl Render for TreeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        // A mouse user knows where the pointer is and needs no second mark.
        let outlined = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let count = self.tree.lines().len();
        let words = match self.tree.problem() {
            Some(error) => Some(SharedString::from(sentence(&error.to_string()))),
            None if count == 0 && self.tree.has_content() => {
                Some("Everything in this folder is hidden by the settings.".into())
            }
            None if self.tree.is_known() && count == 0 => Some("This folder is empty.".into()),
            None => None,
        };
        let naming = self.naming.as_ref();
        let problem = naming.and_then(|naming| naming.problem.clone());
        let lines = uniform_list(
            "lines",
            count,
            cx.processor(move |view, range: std::ops::Range<usize>, _, cx| {
                // The tree may have changed since the list was measured.
                let lines = range.filter_map(|at| Some((at, view.tree.lines().get(at)?)));
                lines
                    .map(|(at, line)| view.draw_line(at, line, outlined, cx))
                    .collect()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        let scroll = self.scroll.0.borrow().base_handle.clone();
        let tree = div()
            .id("tree")
            .role(Role::Tree)
            .aria_label("Files of the folder")
            .key_context(TREE)
            .track_focus(&self.focus)
            .test_support()
            .relative()
            .flex_1()
            .min_h_0()
            // The gap beside the sidebar is all the space there is on the right.
            .pl(space::SMALL)
            .children(words.map(|words| {
                let words = div().p(space::SMALL).text_sm().child(words);
                words.text_color(palette.muted.hsla())
            }))
            .child(lines)
            .child(scroll_fade(&scroll, Axis::Vertical, palette.base.hsla()))
            .vertical_scrollbar(&scroll);
        let tree = with_commands(tree, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.head(cx))
            .child(self.with_menu(tree, cx))
            .children(problem.map(|problem| {
                div()
                    .id("name-problem")
                    .role(Role::Alert)
                    .aria_label(problem.clone())
                    .test_support()
                    .flex_none()
                    .px(space::MEDIUM)
                    .py(space::TIGHT)
                    .text_size(text::SMALL)
                    .text_color(palette.danger.hsla())
                    .child(problem)
            }))
    }
}

/// Connects every action. While a name is typed, only Escape does something: the
/// field lets some keys through that would move the cursor or open a file.
fn with_commands<E: InteractiveElement>(tree: E, cx: &mut Context<TreeView>) -> E {
    macro_rules! calls {
        ($tree:expr, $($action:ident => $run:expr;)*) => {
            $tree$(.on_action(cx.listener(|view, _: &actions::$action, _, cx| {
                if !view.is_naming() {
                    #[allow(clippy::redundant_closure_call, reason = "gives it its types")]
                    ($run)(view, cx);
                }
            })))*
        };
    }
    type View = TreeView;
    let tree = calls!(tree,
        LineUp => |view: &mut View, cx| view.step(-1, cx);
        LineDown => |view: &mut View, cx| view.step(1, cx);
        PageUp => |view: &mut View, cx: &mut Context<View>| view.step(-view.page(cx), cx);
        PageDown => |view: &mut View, cx: &mut Context<View>| view.step(view.page(cx), cx);
        FirstLine => |view: &mut View, cx| view.go_to(0, cx);
        LastLine => View::go_to_end;
        GoInside => View::go_inside;
        GoOutside => View::go_outside;
        OpenLine => View::open_chosen;
        PeekLine => View::peek_chosen;
        FoldAll => View::fold_all;
    );
    tree.on_action(cx.listener(|view, _: &actions::RenameLine, window, cx| {
        view.rename(window, cx);
    }))
    .on_action(cx.listener(|view, _: &actions::LeaveTree, window, cx| {
        view.step_out(window, cx);
    }))
}

/// Errors begin in lower case, to fit into longer texts.
fn sentence(words: &str) -> String {
    let mut words = format!("{words}.");
    if let Some(first) = words.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    words
}
