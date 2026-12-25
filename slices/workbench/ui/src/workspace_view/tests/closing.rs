//! Tabs that would take something with them.

use std::cell::RefCell;

use super::*;

#[gpui_kit::test]
async fn a_tab_with_something_unsaved_asks_first(cx: &mut TestAppContext) {
    let mut screen = Screen::open(false, cx).await;
    let doubted = Rc::new(RefCell::new(Vec::new()));
    let (view, heard) = (screen.view.clone(), Rc::clone(&doubted));
    screen.cx.update(|window, cx| {
        let events = cx.subscribe(&view, move |_, event, _| {
            if let WorkspaceEvent::CloseDoubted(view) = event {
                heard.borrow_mut().push(view.clone());
            }
        });
        events.detach();
        view.update(cx, |view, cx| {
            let page = view.current().clone();
            page.update(cx, |page, _| page.state = TabState::Unsaved);
            let spot = view.workspace.current();
            view.close(spot, window, cx);
        });
    });
    screen.draw();
    assert_eq!(screen.panes(), [vec!["a", "b"]]);
    let page = doubted.borrow_mut().pop().expect("a question");
    // The tab says so, and not only with a colour.
    let named =
        |window: &mut Window, _: &mut App| window.try_find_by_label("b, not saved").is_some();
    assert!(screen.cx.update(named));

    for _ in 0..2 {
        screen.cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.close_anyway(page.entity_id(), window, cx);
            });
        });
    }
    screen.draw();
    assert_eq!(screen.panes(), [vec!["a"]]);
}
