//! Closing with the button.

use super::*;

impl Screen {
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
