//! Tests of the trash with simulated keys, on temporary folders.

use std::time::{Duration, Instant};

use gpui_kit::{AppContext as _, Entity, TestAppContext, WindowOptions};
use onyx_testkit::Tree;
use onyx_trash::{Mounts, Trash};
use onyx_ui::main_key;

use super::*;

#[gpui_kit::test]
async fn keys_choose_what_to_restore_or_erase(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 2"]);
    let path = |name: &str| AbsPath::parse(tree.at(name)).unwrap();
    let source = Source {
        trash: Trash::new(Some(path("trash"))),
        mounts: Mounts::default,
    };
    source.trash.put(&path("a")).unwrap();
    source.trash.put(&path("b")).unwrap();
    let opened = source.clone();
    // The trash is read by a thread.
    cx.executor().allow_parking();
    let opening = cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        crate::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            let view = cx.new(|cx| TrashView::new(&opened, None, cx));
            view.update(cx, |view, cx| view.focus(window, cx));
            view
        })
    });
    let (window, view) = opening.await.unwrap();
    let (sender, events) = async_channel::unbounded();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &TrashEvent, _| {
            sender.try_send(event.clone()).unwrap();
        })
        .detach();
    });
    wait_for(&view, "2 items", cx);

    // Without a choice there is nothing to do.
    cx.simulate_keystrokes(window, "enter delete");
    assert!(events.try_recv().is_err());
    cx.simulate_keystrokes(window, "home enter");
    let Ok(TrashEvent::RestoreWanted(items)) = events.try_recv() else {
        panic!("nothing to restore");
    };
    assert_eq!(items.count(), 1);
    items.first().restore().unwrap();
    wait_for(&view, "1 item", cx);
    cx.simulate_keystrokes(window, main_key!("a"));
    cx.simulate_keystrokes(window, "delete escape");
    assert!(matches!(events.try_recv(), Ok(TrashEvent::EraseWanted(_))));
    assert_eq!(events.try_recv(), Ok(TrashEvent::Closed));
}

#[track_caller]
fn wait_for(view: &Entity<TrashView>, wanted: &str, cx: &mut TestAppContext) {
    let start = Instant::now();
    while cx.update(|cx| view.read(cx).status() != wanted) {
        cx.run_until_parked();
        assert!(start.elapsed() < Duration::from_secs(10), "no {wanted:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}
