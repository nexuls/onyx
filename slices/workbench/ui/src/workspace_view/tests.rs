//! Tests with a real mouse path through a window.

use std::cell::Cell;
use std::time::Duration;

use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    FocusHandle, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Point,
    TestAppContext, VisualTestContext, WindowOptions, point, px,
};
use onyx_workbench::Side;

use super::*;
use crate::TabState;

mod closing;
mod strips;

/// Content that is only a name.
struct Page {
    name: &'static str,
    state: TabState,
    focus: FocusHandle,
}

impl Focusable for Page {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().track_focus(&self.focus)
    }
}

type Pages = WorkspaceView<Page>;

fn page(name: &'static str, cx: &mut App) -> Entity<Page> {
    let focus = cx.focus_handle();
    let state = TabState::Idle;
    cx.new(|_| Page { name, state, focus })
}

struct Screen {
    cx: VisualTestContext,
    view: Entity<Pages>,
}

impl Screen {
    /// Tabs `a` and `b` in one pane. `moving` keeps the transitions.
    async fn open(moving: bool, cx: &mut TestAppContext) -> Self {
        let opening = cx.update(|cx| {
            gpui_kit::init(cx);
            onyx_ui::init(cx);
            cx.set_reduce_motion(!moving);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                let first = page("a", cx);
                let second = page("b", cx);
                let empty: Slot = Rc::new(|_, _| div().into_any_element());
                let chrome = Chrome {
                    leading: Rc::clone(&empty),
                    trailing: Rc::clone(&empty),
                    footer: Rc::new(|_, _, _| Some(div().into_any_element())),
                    corner: empty,
                };
                let label = |page: &Page, _: &App| TabLabel {
                    title: page.name.into(),
                    icon: gpui_kit::assets::IconName::Folder.into(),
                    folder: None,
                    state: page.state,
                };
                let view = cx.new(|_| WorkspaceView::new(Workspace::new(first), label, chrome));
                view.update(cx, |view, cx| {
                    view.change(window, cx, |workspace| {
                        workspace.focused_mut().tabs.open(second);
                    });
                });
                view
            })
        });
        let (window, view) = opening.await.unwrap();
        let mut screen = Self {
            cx: VisualTestContext::from_window(window, cx),
            view,
        };
        screen.draw();
        screen
    }

    fn draw(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(gpui_kit::test::TestWindowExt::render_frame);
    }

    fn center(&mut self, tab: &str) -> Point<Pixels> {
        self.cx
            .update(|window, _| window.find_by_label(tab).bounds().center())
    }

    fn move_to(&mut self, position: Point<Pixels>) {
        self.cx.simulate_event(MouseMoveEvent {
            position,
            pressed_button: Some(MouseButton::Left),
            ..MouseMoveEvent::default()
        });
        self.draw();
    }

    fn take(&mut self, from: Point<Pixels>) {
        self.cx
            .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        // The first steps only turn the press into a drag.
        self.move_to(from + point(px(6.0), px(0.0)));
        self.move_to(from + point(px(12.0), px(0.0)));
    }

    fn drop_at(&mut self, position: Point<Pixels>) {
        self.move_to(position);
        self.cx.simulate_event(MouseUpEvent {
            position,
            button: MouseButton::Left,
            ..MouseUpEvent::default()
        });
        self.draw();
    }

    fn drag_tab(&mut self, tab: &str, to: Point<Pixels>) {
        let from = self.center(tab);
        self.take(from);
        self.drop_at(to);
    }

    /// The names in each pane, in reading order.
    fn panes(&mut self) -> Vec<Vec<&'static str>> {
        self.cx.update(|_, cx| {
            let workspace = self.view.read(cx).workspace();
            let placements = workspace.layout().placements();
            let panes = placements.iter().map(|found| {
                let tabs = &workspace.pane(found.pane).unwrap().tabs;
                tabs.iter().map(|page| page.read(cx).name).collect()
            });
            panes.collect()
        })
    }

    /// Where the panes are drawn.
    fn cards(&mut self) -> Vec<Bounds<Pixels>> {
        self.cx.update(|window, _| {
            let panes = window.find_all_by_label("Pane");
            panes
                .iter()
                .map(gpui_kit::test::ElementSnapshot::bounds)
                .collect()
        })
    }

    fn size(&mut self) -> gpui_kit::Size<Pixels> {
        self.cx.update(|window, _| window.viewport_size())
    }

    fn split(&mut self, name: &'static str) {
        let view = self.view.clone();
        self.cx.update(|window, cx| {
            let page = page(name, cx);
            view.update(cx, |view, cx| {
                view.change(window, cx, |workspace| {
                    workspace.split(workspace.focused().id(), Side::Right, page);
                });
            });
        });
        self.draw();
    }
}

#[gpui_kit::test]
async fn a_tab_dropped_at_an_edge_opens_a_pane_there(cx: &mut TestAppContext) {
    let mut screen = Screen::open(false, cx).await;
    let size = screen.size();
    screen.drag_tab("a", point(size.width - px(20.0), size.height / 2.0));
    assert_eq!(screen.panes(), [vec!["b"], vec!["a"]]);
    // Below the only tab of the first pane, which goes on top.
    screen.drag_tab("a", point(size.width / 4.0, size.height - px(20.0)));
    assert_eq!(screen.panes(), [vec!["b"], vec!["a"]]);
    let cards = screen.cards();
    assert_eq!(cards[0].size.width, size.width);
    assert!(cards[0].bottom() < cards[1].top());
}

#[gpui_kit::test]
async fn tabs_change_places_and_panes_by_dragging(cx: &mut TestAppContext) {
    let mut screen = Screen::open(false, cx).await;
    let target = screen.center("b") + point(px(40.0), px(0.0));
    screen.drag_tab("a", target);
    assert_eq!(screen.panes(), [vec!["b", "a"]]);

    screen.split("c");
    let before = screen.center("c") - point(px(60.0), px(0.0));
    screen.drag_tab("a", before);
    assert_eq!(screen.panes(), [vec!["b"], vec!["a", "c"]]);

    // The middle of a pane takes the tab as well, and the empty pane goes.
    let middle = screen.cards()[1].center();
    screen.drag_tab("b", middle);
    assert_eq!(screen.panes(), [vec!["a", "c", "b"]]);
}

#[gpui_kit::test]
async fn a_drag_that_leads_nowhere_changes_nothing(cx: &mut TestAppContext) {
    let mut screen = Screen::open(false, cx).await;
    let middle = screen.cards()[0].center();
    screen.drag_tab("a", middle);
    assert_eq!(screen.panes(), [vec!["a", "b"]]);
    let (view, cx) = (&screen.view, &mut screen.cx);
    cx.update(|_, cx| assert!(view.read(cx).drag.is_none()));
}

#[gpui_kit::test]
async fn a_border_can_be_dragged_and_reset(cx: &mut TestAppContext) {
    let mut screen = Screen::open(false, cx).await;
    screen.split("c");
    let half = screen.cards()[0].size.width;
    let border = screen.center("Resize panes");
    screen.take(border);
    screen.drop_at(border + point(px(100.0), px(0.0)));
    let moved = screen.cards()[0].size.width;
    assert!((moved - half - px(100.0)).abs() < px(1.0), "{moved:?}");

    // It stops before a pane gets too narrow.
    let border = screen.center("Resize panes");
    screen.take(border);
    screen.drop_at(point(px(2.0), border.y));
    assert!(screen.cards()[0].size.width > px(200.0));

    screen.cx.update(|window, cx| {
        window.double_click(("divider", 1_usize), cx);
    });
    screen.draw();
    assert_eq!(screen.cards()[0].size.width, half);
}

#[gpui_kit::test]
async fn a_new_pane_slides_in_at_its_final_size(cx: &mut TestAppContext) {
    let mut screen = Screen::open(true, cx).await;
    screen.split("c");
    let whole = screen.size().width;
    let start = screen.cards();
    assert!(start[1].left() > whole * 0.95, "{:?}", start[1]);
    let later = Duration::from_millis(80);
    screen.cx.executor().advance_clock(later);
    screen.draw();
    let between = screen.cards();
    assert!(between[1].left() < start[1].left());
    assert!(between[1].left() > whole * 0.51, "{:?}", between[1]);
    screen.cx.executor().advance_clock(Duration::from_secs(1));
    screen.draw();
    let end = screen.cards();
    assert!((end[1].size.width - end[0].size.width).abs() < px(1.0));
    assert_eq!(end[1].right(), whole);
    // Nothing in it had to be arranged again on the way.
    assert_eq!(start[1].size, end[1].size);
    assert_eq!(between[1].size, end[1].size);
}

#[gpui_kit::test]
async fn a_middle_click_closes_a_tab(cx: &mut TestAppContext) {
    let mut screen = Screen::open(false, cx).await;
    let at = screen.center("a");
    let none = Modifiers::default();
    screen.cx.simulate_mouse_down(at, MouseButton::Middle, none);
    screen.cx.simulate_mouse_up(at, MouseButton::Middle, none);
    screen.draw();
    assert_eq!(screen.panes(), [vec!["b"]]);
}

#[gpui_kit::test]
async fn pressing_a_tab_twice_is_told(cx: &mut TestAppContext) {
    let mut screen = Screen::open(false, cx).await;
    let told = Rc::new(Cell::new(0));
    let count = Rc::clone(&told);
    let view = screen.view.clone();
    let _listening = screen.cx.update(|_, cx| {
        cx.subscribe(&view, move |_, event, _| {
            if matches!(event, WorkspaceEvent::PressedTwice(_)) {
                count.set(count.get() + 1);
            }
        })
    });
    let position = screen.center("a");
    for click_count in [1, 2] {
        screen.cx.simulate_event(MouseDownEvent {
            position,
            click_count,
            ..MouseDownEvent::default()
        });
        assert_eq!(told.get(), click_count - 1);
    }
}
