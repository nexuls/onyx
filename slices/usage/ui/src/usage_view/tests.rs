//! Tests of the page with simulated keys and clicks, on temporary folders.

use std::time::{Duration, Instant};

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Modifiers, TestAppContext, VisualTestContext, WindowOptions,
};
use onyx_testkit::Tree;

use super::*;

type Events = async_channel::Receiver<UsageEvent>;

async fn open(
    home: AbsPath,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<UsageView>, Events) {
    // Folders are read by threads.
    cx.executor().allow_parking();
    let opening = cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        crate::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            let view = cx.new(|cx| UsageView::new(Some(home), cx));
            view.update(cx, |view, cx| view.take_focus(window, cx));
            view
        })
    });
    let (window, view) = opening.await.unwrap();
    let (sender, events) = async_channel::unbounded();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &UsageEvent, _| {
            if *event != UsageEvent::TitleChanged {
                sender.try_send(event.clone()).unwrap();
            }
        })
        .detach();
    });
    (window, view, events)
}

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

#[track_caller]
fn settle(view: &Entity<UsageView>, cx: &mut TestAppContext) {
    let start = Instant::now();
    while !cx.update(|cx| view.read(cx).is_settled()) {
        cx.run_until_parked();
        assert!(start.elapsed() < Duration::from_secs(20), "still working");
        std::thread::sleep(Duration::from_millis(2));
    }
    cx.run_until_parked();
}

fn click(window: AnyWindowHandle, label: &str, cx: &mut TestAppContext) {
    let mut mouse = VisualTestContext::from_window(window, cx);
    let place = mouse.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.find_by_label(label).bounds().center()
    });
    mouse.simulate_click(place, Modifiers::default());
    mouse.run_until_parked();
}

fn sample() -> Tree {
    let tree = Tree::new(&["big/", "small/x = 1"]);
    tree.write_bytes("big/film", &vec![7; 4_000_000]);
    tree
}

#[gpui_kit::test]
async fn keys_lead_from_the_places_to_a_file(cx: &mut TestAppContext) {
    let tree = sample();
    let (window, view, events) = open(path(&tree, ""), cx).await;
    cx.update(|cx| assert_eq!(view.read(cx).title(), "Disk usage"));
    cx.simulate_keystrokes(window, "enter");
    settle(&view, cx);
    cx.update(|cx| assert_eq!(view.read(cx).title(), "Usage of Home"));
    // The largest folder is the first one, and the film is in it.
    cx.simulate_keystrokes(window, "down enter");
    assert_eq!(shown(&view, cx), (path(&tree, "big"), path(&tree, "big")));
    assert!(events.is_empty());
    cx.simulate_keystrokes(window, onyx_ui::main_key!("enter"));
    let first = events.try_recv();
    assert_eq!(first, Ok(UsageEvent::FolderWanted(path(&tree, "big"))));
    cx.simulate_keystrokes(window, "down enter");
    let second = events.try_recv();
    assert_eq!(second, Ok(UsageEvent::FileWanted(path(&tree, "big/film"))));
}

/// The folder that is shown, and what is chosen in it.
#[track_caller]
fn shown(view: &Entity<UsageView>, cx: &mut TestAppContext) -> (AbsPath, AbsPath) {
    cx.update(|cx| match &view.read(cx).page {
        Page::Shown(result) => {
            let path = |node| result.tree.path(node);
            (path(result.outline.top()), path(result.outline.chosen()))
        }
        Page::Overview | Page::Working(_) | Page::Failed { .. } => panic!("no result"),
    })
}

#[gpui_kit::test]
async fn a_click_enters_a_folder_and_the_arrow_leaves_it(cx: &mut TestAppContext) {
    let tree = sample();
    let (window, view, events) = open(path(&tree, ""), cx).await;
    cx.simulate_keystrokes(window, "enter");
    settle(&view, cx);
    let (home, big) = (path(&tree, ""), path(&tree, "big"));
    let label = cx.update(|cx| match &view.read(cx).page {
        Page::Shown(result) => {
            let node = result.tree.children(UsageTree::ROOT)[0];
            format!("big, {}", result.tree.node(node).size)
        }
        Page::Overview | Page::Working(_) | Page::Failed { .. } => panic!("no result"),
    });
    click(window, &label, cx);
    assert_eq!(shown(&view, cx), (big.clone(), big.clone()));
    click(window, "Back to Home (Esc)", cx);
    assert_eq!(shown(&view, cx), (home.clone(), big.clone()));

    // A step of the way at the top leads back too.
    click(window, &label, cx);
    click(window, "Home", cx);
    assert_eq!(shown(&view, cx), (home, big.clone()));
    // The second click of a double one does not go further in.
    click(window, &label, cx);
    let film = cx.update(|cx| match &view.read(cx).page {
        Page::Shown(result) => result.tree.children(result.outline.top())[0],
        Page::Overview | Page::Working(_) | Page::Failed { .. } => panic!("no result"),
    });
    cx.update(|cx| view.update(cx, |view, cx| view.press(film, 2, cx)));
    assert_eq!(shown(&view, cx), (big.clone(), big.clone()));
    std::thread::sleep(Duration::from_millis(310));
    cx.update(|cx| view.update(cx, |view, cx| view.press(film, 1, cx)));
    assert_eq!(shown(&view, cx), (big.clone(), path(&tree, "big/film")));
    cx.simulate_keystrokes(window, "escape");
    // No click left the page, and Escape goes out step by step.
    assert!(events.is_empty());
    click(window, &label, cx);
    cx.simulate_keystrokes(window, "escape escape");
    cx.update(|cx| assert!(matches!(view.read(cx).page, Page::Overview)));
}

#[gpui_kit::test]
async fn a_result_is_kept_until_it_is_analysed_again(cx: &mut TestAppContext) {
    let tree = sample();
    let (window, view, _) = open(path(&tree, ""), cx).await;
    click(window, "Analyse Home", cx);
    settle(&view, cx);
    let items = |cx: &mut TestAppContext| {
        cx.update(|cx| match &view.read(cx).page {
            Page::Shown(result) => Some(result.tree.node(UsageTree::ROOT).items),
            Page::Overview | Page::Working(_) | Page::Failed { .. } => None,
        })
    };
    assert_eq!(items(cx), Some(4));
    tree.write("new", "1");
    cx.simulate_keystrokes(window, "escape");
    assert_eq!(items(cx), None);
    cx.simulate_keystrokes(window, "enter");
    assert_eq!(items(cx), Some(4));
    cx.simulate_keystrokes(window, "f5");
    settle(&view, cx);
    assert_eq!(items(cx), Some(5));
}

#[gpui_kit::test]
async fn the_chart_and_the_tree_show_the_same(cx: &mut TestAppContext) {
    let tree = sample();
    let (window, view, _) = open(path(&tree, ""), cx).await;
    cx.simulate_keystrokes(window, "enter");
    settle(&view, cx);
    for form in [Form::Tiles, Form::Rings] {
        cx.update(|cx| view.update(cx, |view, cx| view.set_form(form, cx)));
        cx.simulate_keystrokes(window, "home");
        let chart = cx.update(|cx| match &view.read(cx).page {
            Page::Shown(result) => result.chart.clone(),
            Page::Overview | Page::Working(_) | Page::Failed { .. } => panic!("no result"),
        });
        // Straight to the right of the middle is the largest folder in both.
        let mut mouse = VisualTestContext::from_window(window, cx);
        let place = mouse.update(|window, cx| {
            window.draw(cx).clear(cx);
            let label = chart.read(cx).summary();
            let bounds = window.find_by_label(&label).bounds();
            let radius = bounds.size.width.min(bounds.size.height) / 2.0;
            bounds.center() + gpui_kit::point(radius * 0.4, px(0.0))
        });
        mouse.simulate_click(place, Modifiers::default());
        mouse.run_until_parked();
        let chosen = cx.update(|cx| match &view.read(cx).page {
            Page::Shown(result) => result.tree.path(result.outline.chosen()),
            Page::Overview | Page::Working(_) | Page::Failed { .. } => panic!("no result"),
        });
        assert!(chosen.is_below(&path(&tree, "")), "{form:?}");
    }
}

#[gpui_kit::test]
async fn what_cannot_be_read_says_so(cx: &mut TestAppContext) {
    let tree = sample();
    let (_, view, _) = open(path(&tree, "gone"), cx).await;
    cx.update(|cx| view.update(cx, |view, cx| view.analyse(&path(&tree, "gone"), cx)));
    settle(&view, cx);
    cx.update(|cx| {
        let Page::Failed { why, .. } = &view.read(cx).page else {
            panic!("no error");
        };
        assert_eq!(why, "The folder does not exist.");
    });
}
