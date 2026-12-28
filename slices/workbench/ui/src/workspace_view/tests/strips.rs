//! Closing with the button, and strips with more tabs than room.

use gpui_kit::{ScrollDelta, ScrollEvent};

use super::*;

impl Screen {
    /// Adds tabs with these names at the end, and shows the last.
    fn fill(&mut self, names: &[&'static str]) {
        let view = self.view.clone();
        self.cx.update(|window, cx| {
            for name in names {
                let page = page(name, cx);
                view.update(cx, |view, cx| {
                    view.change(window, cx, |workspace| {
                        workspace.focused_mut().tabs.open_last(page);
                    });
                });
            }
        });
        self.draw();
        self.draw();
    }

    fn current(&mut self) -> &'static str {
        let view = self.view.clone();
        self.cx
            .update(|_, cx| view.read(cx).current().read(cx).name)
    }

    fn tab(&mut self, name: &str) -> Bounds<Pixels> {
        self.cx
            .update(|window, _| window.find_by_label(name).bounds())
    }

    /// Presses the button of a tab.
    fn close(&mut self, name: &str) {
        let tab = self.tab(name);
        let button = point(tab.right() - px(16.0), tab.center().y);
        self.cx.simulate_click(button, Modifiers::default());
        self.draw();
    }
}

const MANY: [&str; 12] = ["c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n"];

#[gpui_kit::test]
async fn the_button_closes_a_tab_without_showing_it(cx: &mut TestAppContext) {
    let mut screen = Screen::open(false, cx).await;
    let button = screen.tab("a");
    let button = point(button.right() - px(16.0), button.center().y);
    let none = Modifiers::default();
    screen
        .cx
        .simulate_mouse_down(button, MouseButton::Left, none);
    screen.draw();
    assert_eq!(screen.current(), "b");
    screen.cx.simulate_mouse_up(button, MouseButton::Left, none);
    screen.draw();
    assert_eq!(screen.panes(), [vec!["b"]]);
}

#[gpui_kit::test]
async fn the_only_tab_has_the_button_too(cx: &mut TestAppContext) {
    let mut screen = Screen::open(false, cx).await;
    screen.close("a");
    let told = Rc::new(Cell::new(false));
    let (view, heard) = (screen.view.clone(), Rc::clone(&told));
    let _listening = screen.cx.update(|_, cx| {
        cx.subscribe(&view, move |_, event, _| {
            heard.set(matches!(event, WorkspaceEvent::LastTabCloseWanted));
        })
    });
    screen.close("b");
    assert!(told.get());
}

#[gpui_kit::test]
async fn many_tabs_keep_their_width_and_scroll(cx: &mut TestAppContext) {
    let mut screen = Screen::open(false, cx).await;
    screen.fill(&MANY);
    let room = screen.size().width;
    let last = screen.tab("n");
    assert_eq!(last.size.width, strip::NARROWEST);
    assert!(last.right() < room - strip::PLUS, "{last:?}");
    let plus = screen
        .cx
        .update(|window, _| window.find_by_label("New tab").bounds());
    assert!(
        plus.right() <= room && plus.left() > last.right(),
        "{plus:?}"
    );
    assert!(screen.tab("a").right() < px(0.0));

    // The card around it has a border.
    let start = crate::tab::FLARE + px(1.0);
    // The wheel leads back, and stops at the start.
    screen.cx.simulate_event(ScrollEvent {
        position: last.center(),
        delta: ScrollDelta::Lines(point(0.0, 100.0)),
        ..ScrollEvent::default()
    });
    screen.draw();
    assert_eq!(screen.tab("a").left(), start);
    assert_eq!(screen.current(), "n");

    // What is closed does not lead away, but what is chosen comes into sight.
    screen.close("b");
    assert_eq!(screen.tab("a").left(), start);
    let view = screen.view.clone();
    screen.cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.change(window, cx, |workspace| {
                workspace.focused_mut().tabs.select_previous();
            });
        });
    });
    screen.draw();
    assert!(screen.tab("m").right() < room - strip::PLUS);
}

#[gpui_kit::test]
async fn a_tab_held_at_the_end_pulls_the_strip(cx: &mut TestAppContext) {
    let mut screen = Screen::open(false, cx).await;
    screen.fill(&MANY);
    let view = screen.view.clone();
    screen.cx.update(|window, cx| {
        view.update(cx, |view, cx| {
            view.change(window, cx, |workspace| {
                workspace.focused_mut().tabs.select(0);
            });
        });
    });
    screen.draw();
    let from = screen.center("a");
    screen.take(from);
    let end = point(screen.size().width - strip::PLUS - px(4.0), from.y);
    screen.move_to(end);
    for _ in 0..200 {
        screen
            .cx
            .update(|_, cx| view.update(cx, |_, cx| cx.notify()));
        screen.draw();
    }
    screen.drop_at(end);
    let names = screen.panes().remove(0);
    assert_eq!(names.last(), Some(&"a"), "{names:?}");
}
