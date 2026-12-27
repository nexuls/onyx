//! Tests with real files, but without a helper, so pictures have only an icon here.

use std::time::Instant;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, WindowOptions};
use onyx_testkit::Tree;

use super::*;

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

async fn open(
    cx: &mut TestAppContext,
    make: impl FnOnce(&mut Context<ViewerView>) -> ViewerView + 'static,
) -> (AnyWindowHandle, Entity<ViewerView>) {
    // The folder is read and watched by threads.
    cx.executor().allow_parking();
    let opening = cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        crate::init("Nowhere", cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            let view = cx.new(make);
            view.update(cx, |view, cx| view.focus(window, cx));
            view
        })
    });
    opening.await.unwrap()
}

/// Waits until the row above the file says this.
#[track_caller]
fn wait_for(view: &Entity<ViewerView>, count: Option<&str>, cx: &mut TestAppContext) {
    let start = Instant::now();
    loop {
        cx.executor().advance_clock(REST);
        cx.run_until_parked();
        let said = view.read_with(cx, |view, _| view.count());
        if said.as_deref() == count {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "{said:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn name(view: &Entity<ViewerView>, cx: &TestAppContext) -> String {
    view.read_with(cx, |view, _| {
        view.path().name().unwrap().display().to_string()
    })
}

#[gpui_kit::test]
async fn a_tab_goes_through_the_pictures_of_its_folder(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.png = 1", "b.txt = 1", "c.png = 1"]);
    let first = path(&tree, "a.png");
    let (window, view) = open(cx, |cx| ViewerView::tab(first, None, cx)).await;
    wait_for(&view, Some("1 of 2"), cx);
    cx.simulate_keystrokes(window, "left");
    assert_eq!(name(&view, cx), "a.png");
    cx.simulate_keystrokes(window, "right");
    assert_eq!(name(&view, cx), "c.png");
    wait_for(&view, Some("2 of 2"), cx);

    // Others come and go while it is open.
    tree.write("d.png", "1");
    wait_for(&view, Some("2 of 3"), cx);
    tree.remove("c.png");
    wait_for(&view, None, cx);
    cx.simulate_keystrokes(window, "right");
    assert_eq!(name(&view, cx), "d.png");
}

#[gpui_kit::test]
async fn a_card_leaves_the_way_to_the_files_behind_it(cx: &mut TestAppContext) {
    use std::cell::RefCell;
    use std::rc::Rc;

    let tree = Tree::new(&["notes = hello"]);
    let file = path(&tree, "notes");
    let looked = Looked {
        path: file,
        category: Category::Other,
        modified: None,
    };
    let make = |cx: &mut Context<ViewerView>| {
        let glance = cx.new(|_| GlanceView::new(None));
        let body = CardBody {
            view: glance.clone().into(),
            glance,
            is_typing: Box::new(|_, _| false),
        };
        ViewerView::card(looked, body, cx)
    };
    let (window, view) = open(cx, make).await;
    let heard = Rc::new(RefCell::new(Vec::new()));
    let events = Rc::clone(&heard);
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event, _| events.borrow_mut().push(*event))
            .detach();
    });
    cx.simulate_keystrokes(window, "right up enter space");
    assert_eq!(
        *heard.borrow(),
        [
            ViewerEvent::StepWanted(Step::Next),
            ViewerEvent::StepWanted(Step::Up),
            ViewerEvent::OpenWanted,
            ViewerEvent::Closed,
        ]
    );
    cx.update_window(window, |_, window, cx| {
        window.draw(cx).clear(cx);
        assert!(window.try_find_by_label("Quick preview").is_some());
        // There is nothing to turn.
        assert!(window.try_find_by_label("Turn to the right").is_none());
    })
    .unwrap();
}
