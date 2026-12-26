//! The folders that are open in Geode, below each other at the top of the sidebar.
//!
//! A sidebar is narrow, so each folder has a line of its own: all of the width is
//! there for its name, and its cross has a place that nothing else needs. The list
//! can be folded, and is the same in the explorer, as the way back.

use std::collections::HashMap;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::base::motion::transition;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, ClickEvent, Context, MouseButton, Pixels, Role, SharedString, Window, div,
    px, transparent_black,
};
use onyx_core::AbsPath;
use onyx_ui::tokens::{Color, Palette, motion, radius, space};
use onyx_ui::{ActiveStrata as _, Hover, ToHsla as _, hover_on_base, scroll_fade};

use super::Shell;
use crate::tab::name_of;

/// Of a line.
pub(super) const HEIGHT: Pixels = px(26.0);
/// Between the lines.
const APART: Pixels = px(2.0);
/// Between them and the frame.
const INSET: Pixels = px(6.0);
/// So many lines are seen at once. The half one tells that there are more.
const LINES: f32 = 5.5;

/// A folder as the list shows it.
struct Line {
    folder: AbsPath,
    name: SharedString,
    /// The folder around it, when another one has the same name.
    around: Option<SharedString>,
    current: bool,
}

impl Shell {
    /// The same in the explorer and in Geode. Nothing while no folder is open.
    pub(super) fn geode_list(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let geodes = &self.memory.read(cx).session().geodes;
        let shown = geodes.shown().map(|geode| geode.folder.clone());
        let folders = geodes.open().iter().map(|geode| geode.folder.clone());
        let lines = lines(folders.collect(), shown.as_ref());
        if lines.is_empty() {
            return None;
        }
        let count = lines.len();
        let target = if self.sidebar.shows_folders() {
            1.0
        } else {
            0.0
        };
        let unfolded = transition("geodes unfold", target, motion::normal(), window, cx);
        // What is folded away cannot be reached with the keyboard either.
        let list = (unfolded > 0.0).then(|| self.unfolded(lines, unfolded, window, cx));
        let palette = cx.strata().palette();
        let card = div()
            .p(INSET)
            .rounded(radius::CONTROL + INSET)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(ground(&palette).hsla())
            .child(self.geode_heading(count, window, cx))
            .children(list);
        let around = div().flex_none().pl(space::SMALL).py(space::SMALL);
        Some(around.child(card))
    }

    /// The lines, as much of them as is `unfolded`, from 0 to 1.
    fn unfolded(
        &self,
        lines: Vec<Line>,
        unfolded: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        #[allow(clippy::cast_precision_loss, reason = "nobody opens that many")]
        let height = (HEIGHT + APART) * LINES.min(lines.len() as f32);
        let lines = lines.into_iter().enumerate();
        let lines: Vec<_> = lines
            .map(|(at, line)| Self::geode_line(at, line, window, cx))
            .collect();
        let list = div()
            .id("geodes")
            .role(Role::TabList)
            .aria_label("Open in Geode")
            .test_support()
            .size_full()
            .flex()
            .flex_col()
            .gap(APART)
            .overflow_y_scroll()
            .track_scroll(&self.geode_list)
            .children(lines);
        let surface = ground(&cx.strata().palette()).hsla();
        // It keeps its height while it folds, so nothing in it is squeezed.
        let list = div()
            .relative()
            .h(height - APART)
            .child(list)
            .child(scroll_fade(&self.geode_list, Axis::Vertical, surface));
        div()
            .h((height + space::TIGHT - APART) * unfolded)
            .overflow_hidden()
            .opacity(unfolded)
            .child(list.mt(space::TIGHT))
    }

    fn geode_line(
        at: usize,
        line: Line,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Line {
            folder,
            name,
            around,
            current,
        } = line;
        let palette = cx.strata().palette();
        let (accent, muted) = (palette.accent.hsla(), palette.muted.hsla());
        let id = ("geode", at);
        let hover = Hover::new(id, window, cx);
        let shown = hover.amount();
        let path = SharedString::from(folder.as_path().display().to_string());
        let (gone, middle) = (folder.clone(), folder.clone());
        let close = Button::new("close")
            .ghost()
            .xsmall()
            .icon(IconName::X)
            .accessibility_label(format!("Close {name}"))
            .tooltip("Close")
            .on_click(cx.listener(move |shell, _, window, cx| {
                cx.stop_propagation();
                shell.close_geode(&gone, window, cx);
            }));
        let row = div()
            .id(id)
            .role(Role::Tab)
            .aria_label(name.clone())
            .aria_selected(current)
            .tab_index(0)
            .flex_none()
            .h(HEIGHT)
            .pl(space::SMALL - px(1.0))
            .pr(px(3.0))
            .flex()
            .items_center()
            .gap(space::SMALL)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(transparent_black())
            .focus_visible(|row| row.border_color(accent))
            .bg(if current {
                palette.selection.hsla()
            } else {
                hover_on_base(&palette).opacity(shown)
            })
            .text_sm()
            .text_color(palette.text.hsla())
            .tooltip(move |window, cx| Tooltip::new(path.clone()).build(window, cx))
            .on_hover(hover.listener())
            .on_click(cx.listener(move |shell, _, window, cx| {
                shell.enter_geode(&folder, window, cx);
            }))
            .on_aux_click(cx.listener(move |shell, event: &ClickEvent, window, cx| {
                if event.is_middle_click() {
                    shell.close_geode(&middle, window, cx);
                }
            }));
        let around = around.map(|around| div().flex_1().truncate().text_color(muted).child(around));
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .gap(space::TIGHT)
            .child(div().min_w_0().truncate().child(name))
            .children(around);
        // Its place is kept while it is away, so the name never moves.
        let close = div()
            .flex_none()
            .opacity(if current { 1.0 } else { shown })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(close);
        row.child(words)
            .child(close)
            .test_support()
            .into_any_element()
    }
}

/// What the list lies on: like the sheets with the files and texts, but dimmer,
/// since it is not what the user works on.
fn ground(palette: &Palette) -> Color {
    palette.base.mix(palette.sheet, 0.6)
}

/// Names the folders, so that no two look the same.
fn lines(folders: Vec<AbsPath>, shown: Option<&AbsPath>) -> Vec<Line> {
    let mut times: HashMap<SharedString, usize> = HashMap::new();
    for folder in &folders {
        *times.entry(name_of(folder)).or_default() += 1;
    }
    let line = |folder: AbsPath| {
        let name = name_of(&folder);
        let twice = times.get(&name).is_some_and(|times| *times > 1);
        let around = folder.parent().filter(|_| twice);
        Line {
            around: around.map(|around| name_of(&around)),
            current: shown == Some(&folder),
            name,
            folder,
        }
    };
    folders.into_iter().map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_with_the_same_name_tell_where_they_are() {
        let root = std::env::temp_dir();
        let path = |name: &str| AbsPath::parse(root.join(name)).unwrap();
        let folders = vec![path("one/src"), path("two/src"), path("docs")];
        let lines = lines(folders, Some(&path("docs")));
        let around: Vec<_> = lines.iter().map(|line| line.around.as_deref()).collect();
        assert_eq!(around, [Some("one"), Some("two"), None]);
        let current: Vec<_> = lines.iter().map(|line| line.current).collect();
        assert_eq!(current, [false, false, true]);
    }
}
