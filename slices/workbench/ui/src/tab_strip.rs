//! [`TabStrip`]: the tabs of a window in a row.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClickEvent, Context, MouseButton, Pixels, RenderOnce, Role, SharedString, Window, div, px,
};
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

/// Tabs shrink together when there are many, and stop here when there are few.
const WIDEST: Pixels = px(200.0);
/// Narrower than this, no part of a title can be read.
const NARROWEST: Pixels = px(56.0);

/// What the user wants. Positions count from the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabEvent {
    /// Show this tab.
    Selected(usize),
    /// Close this tab.
    CloseWanted(usize),
    /// Open another tab.
    NewWanted,
    /// Put a tab elsewhere.
    Moved {
        /// Where it was.
        from: usize,
        /// Where it goes.
        to: usize,
    },
}

type Handler = Rc<dyn Fn(TabEvent, &mut Window, &mut App)>;

/// The strip. It takes only the space it needs, so that the rest of the title
/// bar still moves the window.
#[derive(IntoElement)]
pub struct TabStrip {
    titles: Vec<SharedString>,
    current: usize,
    handler: Handler,
}

/// A tab on its way to another place.
#[derive(Clone)]
struct Dragged {
    position: usize,
    title: SharedString,
}

impl TabStrip {
    /// The titles from left to right, and the position of the tab on screen.
    pub fn new(
        titles: Vec<SharedString>,
        current: usize,
        handler: impl Fn(TabEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            titles,
            current,
            handler: Rc::new(handler),
        }
    }
}

impl RenderOnce for TabStrip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            titles,
            current,
            handler,
        } = self;
        let several = titles.len() > 1;
        let titles = titles.into_iter().enumerate();
        let tabs: Vec<_> = titles
            .map(|(position, title)| {
                tab(position, title, position == current, several, &handler, cx)
            })
            .collect();
        div()
            .id("tabs")
            .role(Role::TabList)
            .aria_label("Tabs")
            .min_w_0()
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .children(tabs)
            .child(
                Button::new("new-tab")
                    .ghost()
                    .small()
                    .icon(IconName::Plus)
                    .tooltip("New tab")
                    .on_click(move |_, window, cx| handler(TabEvent::NewWanted, window, cx)),
            )
    }
}

fn tab(
    position: usize,
    title: SharedString,
    current: bool,
    several: bool,
    handler: &Handler,
    cx: &App,
) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let (hover, text) = (palette.hover.hsla(), palette.text.hsla());
    let (select, close) = (Rc::clone(handler), Rc::clone(handler));
    let (close_middle, drop) = (Rc::clone(handler), Rc::clone(handler));
    let dragged = Dragged {
        position,
        title: title.clone(),
    };
    div()
        .id(("tab", position))
        .role(Role::Tab)
        .aria_label(title.clone())
        .aria_selected(current)
        .group("tab")
        .h(px(26.0))
        .flex_1()
        .w(WIDEST)
        .max_w(WIDEST)
        .min_w(NARROWEST)
        .pl(space::MEDIUM)
        .pr(space::TIGHT)
        .flex()
        .items_center()
        .gap(space::TIGHT)
        .rounded(radius::CONTROL)
        .text_sm()
        .text_color(palette.muted.hsla())
        .map(|tab| {
            if current {
                tab.bg(palette.raised.hsla()).text_color(text)
            } else {
                tab.hover(|tab| tab.bg(hover))
            }
        })
        // Otherwise the title bar would move the window.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| select(TabEvent::Selected(position), window, cx))
        .on_aux_click(move |event: &ClickEvent, window, cx| {
            if event.is_middle_click() {
                close_middle(TabEvent::CloseWanted(position), window, cx);
            }
        })
        .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
        .drag_over::<Dragged>(move |tab, _, _, _| tab.bg(hover))
        .on_drop(move |dragged: &Dragged, window, cx| {
            let from = dragged.position;
            drop(TabEvent::Moved { from, to: position }, window, cx);
        })
        .child(div().flex_1().min_w_0().truncate().child(title))
        .when(several, |tab| {
            tab.child(
                Button::new("close")
                    .ghost()
                    .xsmall()
                    .icon(IconName::X)
                    .tooltip("Close tab")
                    // Quiet until needed, but always there to be found.
                    .when(!current, |button| {
                        button
                            .opacity(0.0)
                            .group_hover("tab", |style| style.opacity(1.0))
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        close(TabEvent::CloseWanted(position), window, cx);
                    }),
            )
        })
        .test_support()
}

/// What follows the pointer.
impl Render for Dragged {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        div()
            .px(space::MEDIUM)
            .py(space::TIGHT)
            .rounded(radius::CONTROL)
            .bg(palette.raised.hsla())
            .text_sm()
            .text_color(palette.text.hsla())
            .child(self.title.clone())
    }
}
