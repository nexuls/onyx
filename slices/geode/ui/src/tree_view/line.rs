//! Draws one line of the tree.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, MouseButton, Pixels, Role, SharedString, div, px,
    transparent_black,
};
use onyx_core::NonEmpty;
use onyx_geode::{Fold, Line};
use onyx_ui::components::{FileIcon, MarkLetter};
use onyx_ui::tokens::{RowSizes as _, radius, space, text};
use onyx_ui::{
    ActiveStrata as _, CarriedFile, CarryFiles as _, FileTarget as _, ToHsla as _, hover_on_base,
};

use super::{TreeEvent, TreeView};

/// How far each folder moves its content to the right.
const STEP: Pixels = px(14.0);
const ARROW: Pixels = px(14.0);

/// A little lower than in a list of files, since a tree shows many lines at once.
pub(super) fn height(cx: &App) -> Pixels {
    cx.strata().density.row_height() - px(4.0)
}

impl TreeView {
    /// `outlined` says that the keys are in the tree.
    pub(super) fn draw_line(
        &self,
        position: usize,
        line: &Line,
        outlined: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let strata = cx.strata();
        let palette = strata.palette();
        let entry = &line.entry;
        let name = SharedString::from(entry.name.display().to_string());
        let current = self.current.as_ref() == Some(&line.path);
        let chosen = self.chosen.as_ref() == Some(&line.path);
        // Lines that show what belongs together.
        #[allow(clippy::cast_precision_loss, reason = "no folder is that deep")]
        let guide = |depth: usize| {
            let left = space::SMALL + STEP * depth as f32 + ARROW / 2.0 - px(2.0);
            let guide = div().absolute().top_0().bottom_0().left(left).w(px(1.0));
            guide.bg(palette.hairline.hsla())
        };
        #[allow(clippy::cast_precision_loss, reason = "no folder is that deep")]
        let indent = space::SMALL - px(1.0) + STEP * line.depth as f32;
        let hover = hover_on_base(&palette);
        let (path, pressed) = (line.path.clone(), line.path.clone());
        let mark = self.mark(&line.path);
        let row = div()
            .id(("line", position))
            .role(Role::TreeItem)
            .aria_label(name.clone())
            .aria_selected(chosen)
            .when_some(mark, |row, mark| {
                row.aria_description(MarkLetter::words(mark))
            })
            .when(!matches!(line.fold, Fold::Leaf), |row| {
                row.aria_expanded(line.fold.is_open())
            })
            .relative()
            .h(height(cx))
            .w_full()
            .pl(indent)
            .pr(space::SMALL)
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .text_sm()
            .rounded(radius::CONTROL)
            // Always there, so that nothing jumps when the cursor moves.
            .border_1()
            .border_color(if chosen && outlined {
                palette.accent.hsla()
            } else {
                transparent_black()
            })
            .map(|row| {
                if current {
                    row.bg(palette.selection.hsla())
                } else if chosen {
                    row.bg(hover)
                } else {
                    row.hover(|row| row.bg(hover))
                }
            })
            .children((0..line.depth).map(guide))
            .children(self.parts(line, name, cx))
            .children(mark.map(MarkLetter::new));
        self.with_mouse(row, line, cx)
            .cursor_pointer()
            .on_click(cx.listener(move |view, event: &ClickEvent, window, cx| {
                view.click(path.clone(), event.click_count(), window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |view, _, window, cx| {
                    view.press_for_menu(pressed.clone(), window, cx);
                }),
            )
            .test_support()
            .into_any_element()
    }

    /// What a line consists of, from left to right.
    fn parts(&self, line: &Line, name: SharedString, cx: &Context<Self>) -> Vec<AnyElement> {
        let palette = cx.strata().palette();
        let entry = &line.entry;
        let faint = self.is_ignored(&line.path) || self.cut.contains(&line.path);
        let arrow = match line.fold {
            Fold::Leaf => None,
            Fold::Folded => Some(IconName::ChevronRight),
            Fold::Unfolded => Some(IconName::ChevronDown),
            Fold::Unreadable(_) => Some(IconName::TriangleAlert),
        };
        let arrow = arrow.map(|icon| Icon::new(icon).with_size(px(12.0)));
        let arrow = div().flex_none().w(ARROW).children(arrow);
        let problem = match &line.fold {
            Fold::Unreadable(error) => Some(error.to_string()),
            Fold::Leaf | Fold::Folded | Fold::Unfolded => None,
        };
        let text = match self.name_field(&line.path, cx) {
            Some(field) => field.into_any_element(),
            None => div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(name.clone())
                .into_any_element(),
        };
        let icon = FileIcon::new(entry.category).named(name).size(px(16.0));
        let icon = div()
            .flex_none()
            .when(faint, |icon| icon.opacity(0.55))
            .child(icon);
        let text = div().flex().flex_1().min_w_0().child(text);
        let text = match self.mark(&line.path) {
            Some(mark) => text
                .text_color(MarkLetter::color(mark, cx))
                .when(faint, |text| text.opacity(0.7)),
            None => text.when(faint, |text| text.text_color(palette.muted.hsla())),
        };
        let problem = problem.map(|problem| {
            let problem = div().flex_none().text_size(text::SMALL).child(problem);
            problem.text_color(palette.muted.hsla())
        });
        let arrow = arrow.text_color(palette.muted.hsla());
        let parts = [Some(arrow), Some(icon), Some(text), problem].into_iter();
        parts.flatten().map(IntoElement::into_any_element).collect()
    }

    /// Lets the line be dragged, and files be dropped on it. A file stands for the
    /// folder around it.
    fn with_mouse(
        &self,
        row: gpui_kit::Stateful<gpui_kit::Div>,
        line: &Line,
        cx: &Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let into = match line.fold {
            Fold::Leaf => line.path.parent(),
            Fold::Folded | Fold::Unfolded | Fold::Unreadable(_) => Some(line.path.clone()),
        };
        let into = into.unwrap_or_else(|| self.root().clone());
        let carried = CarriedFile {
            path: line.path.clone(),
            category: line.entry.category,
        };
        let (target, this) = (into.clone(), cx.weak_entity());
        // Dragging in the field for a name marks text.
        let row = if self.is_naming() {
            row
        } else {
            row.carry_files(move |_| Some(NonEmpty::one(carried.clone())))
        };
        row.take_files(
            move |held, wish| held.fits(&target, wish),
            move |files, _, cx| {
                let into = into.clone();
                // Fails only while the window closes.
                let _ = this.update(cx, |_, cx| {
                    cx.emit(TreeEvent::FilesDropped { files, into });
                });
            },
        )
    }
}
