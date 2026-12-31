//! [`Shelves`]: three boxes in which the buttons of the sidebar are arranged. One holds those
//! that are buttons of their own, one those that are always in the menu, and one the hidden.
//!
//! A button is dragged to its place, also from one box into another. A click, or Enter, puts
//! it into the next box, and Alt with the arrows moves it within its own. All fields have the
//! same size, so what moves is always below the pointer afterwards, and nothing flickers.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Div, DragMoveEvent, KeyDownEvent, Pixels, Role, SharedString, Stateful, Window,
    div, px, transparent_black,
};
use onyx_settings::{Shelf, Tool, Toolbar};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::choices::Choose;
use crate::tools::face;

/// The height of a field, with the gap around what is in it.
const FIELD: Pixels = px(34.0);
/// Around all fields of a box.
const INSET: Pixels = px(4.0);
/// Narrower windows have room for fewer fields beside each other.
const NARROW: Pixels = px(900.0);

/// The boxes for one of the two places, Onyx or Geode.
#[derive(IntoElement)]
pub(super) struct Shelves {
    place: &'static str,
    toolbar: Toolbar,
    choose: Choose<Toolbar>,
}

/// A button on its way.
#[derive(Clone)]
struct DraggedTool {
    /// Those of Onyx cannot go to Geode, which has all of them itself.
    place: &'static str,
    tool: Tool,
}

impl Render for DraggedTool {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        contents(self.tool)
            .px(space::SMALL)
            .py(space::TIGHT)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(palette.raised.hsla())
            .text_color(palette.text.hsla())
            .opacity(0.9)
    }
}

impl Shelves {
    pub(super) const fn new(
        place: &'static str,
        toolbar: Toolbar,
        choose: Choose<Toolbar>,
    ) -> Self {
        Self {
            place,
            toolbar,
            choose,
        }
    }

    fn shelf(&self, which: Shelf, columns: u16, cx: &App) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let (id, title) = match which {
            Shelf::Bar => ("bar", "Buttons in the sidebar"),
            Shelf::Menu => ("menu", "Always in the menu at the end"),
            Shelf::Hidden => ("hidden", "Hidden"),
        };
        let place = self.place;
        let tools = self.toolbar.on(which);
        let fields = tools.iter().enumerate();
        let fields = fields.map(|(at, tool)| self.field(*tool, which, at, columns, cx));
        let fields: Vec<_> = fields.map(IntoElement::into_any_element).collect();
        let (toolbar, choose) = (self.toolbar.clone(), self.choose.clone());
        let columns_there = usize::from(columns);
        let boxed = div()
            .id(id)
            .role(Role::List)
            .aria_label(format!("{place}: {title}"))
            .test_support()
            // One line is there even when it is empty, to drop something on.
            .min_h(FIELD + (INSET + px(1.0)) * 2.0)
            .p(INSET)
            .grid()
            .grid_cols(columns)
            .rounded(radius::PANEL)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(palette.raised.hsla())
            .on_drag_move(move |event: &DragMoveEvent<DraggedTool>, window, cx| {
                let DraggedTool { place: from, tool } = *event.drag(cx);
                let (pointer, bounds) = (event.event.position, event.bounds);
                if from != place || !bounds.contains(&pointer) {
                    return;
                }
                let inside = bounds.inset(INSET);
                let column = step(
                    pointer.x - inside.left(),
                    inside.size.width / f32::from(columns),
                );
                let column = column.min(columns_there - 1);
                let row = step(pointer.y - inside.top(), FIELD);
                let moved = toolbar
                    .clone()
                    .with(tool, which, row * columns_there + column);
                if moved != toolbar {
                    choose(moved, window, cx);
                }
            })
            .children(fields);
        div()
            .flex()
            .flex_col()
            .gap(space::TIGHT)
            .child(
                div()
                    .text_size(text::SMALL)
                    .text_color(palette.muted.hsla())
                    .child(title),
            )
            .child(boxed)
    }

    fn field(
        &self,
        tool: Tool,
        which: Shelf,
        at: usize,
        columns: u16,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let (place, name) = (self.place, face(tool).1);
        let (next, words) = match which {
            Shelf::Bar => (Shelf::Menu, "put it into the menu"),
            Shelf::Menu => (Shelf::Hidden, "hide it"),
            Shelf::Hidden => (Shelf::Bar, "put it into the sidebar"),
        };
        let (accent, hover) = (palette.accent.hsla(), palette.hover.hsla());
        let (toolbar, choose) = (self.toolbar.clone(), self.choose.clone());
        let (ordered, choose_order) = (self.toolbar.clone(), self.choose.clone());
        let field = contents(tool)
            .id(name)
            .role(Role::Button)
            .aria_label(format!("{place}: {name}, {words}"))
            .tab_index(0)
            .size_full()
            .px(space::SMALL)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(transparent_black())
            .focus_visible(|field| field.border_color(accent))
            .hover(|field| field.bg(hover))
            .cursor_pointer()
            .on_click(move |_, window, cx| {
                choose(toolbar.clone().with(tool, next, usize::MAX), window, cx);
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let key = &event.keystroke;
                let columns = usize::from(columns);
                let target = match key.key.as_str() {
                    _ if !key.modifiers.alt => return,
                    "left" => at.checked_sub(1),
                    "right" => Some(at + 1),
                    "up" => at.checked_sub(columns),
                    "down" => Some(at + columns),
                    _ => return,
                };
                cx.stop_propagation();
                if let Some(target) = target {
                    choose_order(ordered.clone().with(tool, which, target), window, cx);
                }
            })
            .on_drag(DraggedTool { place, tool }, |dragged, _, _, cx| {
                cx.new(|_| dragged.clone())
            });
        div()
            .h(FIELD)
            .min_w_0()
            .p(px(2.0))
            .child(Stateful::<Div>::test_support(field))
    }
}

impl RenderOnce for Shelves {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let columns = if window.viewport_size().width < NARROW {
            2
        } else {
            3
        };
        div()
            .id(SharedString::from(self.place))
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .child(self.shelf(Shelf::Bar, columns, cx))
            .child(self.shelf(Shelf::Menu, columns, cx))
            .child(self.shelf(Shelf::Hidden, columns, cx))
    }
}

/// The icon of a button, and what it does.
fn contents(tool: Tool) -> Div {
    let (icon, name) = face(tool);
    div()
        .flex()
        .items_center()
        .gap(space::SMALL)
        .text_sm()
        .child(Icon::new(icon).with_size(px(16.0)).flex_none())
        .child(div().min_w_0().truncate().child(name))
}

/// In which of the fields of this size a distance ends.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a small number that is not negative"
)]
fn step(distance: Pixels, size: Pixels) -> usize {
    (distance.max(px(0.0)) / size) as usize
}
