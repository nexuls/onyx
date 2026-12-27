//! Tests with tables that are written here, in a tab like that of the app.

use std::time::{Duration, Instant};

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, TestAppContext, VisualTestContext, WindowOptions};
use onyx_core::Category;
use onyx_testkit::Tree;

use super::*;
use crate::{ViewerEvent, ViewerView};

struct Look {
    tree: Tree,
    viewer: Entity<ViewerView>,
    hand: VisualTestContext,
}

async fn open(file: &str, content: &str, cx: &mut TestAppContext) -> Look {
    let tree = Tree::new(&[]);
    tree.write(file, content);
    // The file is read by a thread.
    cx.executor().allow_parking();
    let path = AbsPath::parse(tree.at(file)).unwrap();
    let opening = cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        crate::init("Nowhere", cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            let view = cx.new(|cx| ViewerView::tab(path, None, cx));
            view.update(cx, |view, cx| view.focus(window, cx));
            view
        })
    });
    let (window, viewer): (AnyWindowHandle, _) = opening.await.unwrap();
    let hand = VisualTestContext::from_window(window, cx);
    let mut look = Look { tree, viewer, hand };
    look.wait(|look| look.table().is_some());
    look.draw();
    look
}

impl Look {
    fn table(&self) -> Option<Entity<TableView>> {
        let viewer = self
            .viewer
            .read_with(&self.hand, |it, _| it.glance().clone());
        viewer.read_with(&self.hand, |glance, _| glance.table().cloned())
    }

    fn read<R>(&self, read: impl FnOnce(&TableView, &App) -> R) -> R {
        self.table().unwrap().read_with(&self.hand, read)
    }

    fn draw(&mut self) {
        self.hand.run_until_parked();
        self.hand.update(|window, cx| window.draw(cx).clear(cx));
        self.hand.run_until_parked();
    }

    #[track_caller]
    fn wait(&mut self, wanted: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        loop {
            let clock = self.hand.executor();
            clock.advance_clock(Duration::from_millis(200));
            self.draw();
            if wanted(self) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "it never came");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn keys(&mut self, keys: &str) {
        self.draw();
        self.hand.simulate_keystrokes(keys);
        self.draw();
    }

    fn click(&mut self, name: &'static str) {
        self.draw();
        let label = |window: &mut Window, _: &mut App| window.find_by_label(name).bounds();
        let place = self.hand.update(label).center();
        self.hand.simulate_click(place, Modifiers::default());
        self.draw();
    }

    /// The first column from the top, as it is on screen.
    fn column(&self) -> Vec<String> {
        self.read(|view, cx| {
            let state = view.grid.as_ref().unwrap().state.read(cx);
            let grid = state.delegate();
            let cell = |row| grid.sheet().cell(grid.row(row), 0).to_owned();
            (0..grid.sheet().rows()).map(cell).collect()
        })
    }

    fn chosen(&self) -> Option<(String, String)> {
        let chosen = self.read(TableView::chosen);
        chosen.map(|(cell, value)| (address(cell), value))
    }

    fn found(&self) -> String {
        self.read(|view, cx| view.find.as_ref().unwrap().words(cx).to_string())
    }
}

const FRUIT: &str = "Name,Count\nPear,10\nApple,9\nPlum,100\n";

#[gpui_kit::test]
async fn a_click_on_a_letter_sorts_below_the_titles(cx: &mut TestAppContext) {
    let mut look = open("a.csv", FRUIT, cx).await;
    let file = ["Name", "Pear", "Apple", "Plum"];
    assert_eq!(look.column(), file);
    for (button, wanted) in [
        ("Sort by column B", ["Name", "Apple", "Pear", "Plum"]),
        (
            "Sort by column B, the largest first",
            ["Name", "Plum", "Pear", "Apple"],
        ),
        ("Show the rows as in the file", file),
    ] {
        look.click(button);
        look.wait(|look| look.column() == wanted);
    }
}

#[gpui_kit::test]
async fn words_are_found_in_the_order_on_screen(cx: &mut TestAppContext) {
    let mut look = open("a.csv", FRUIT, cx).await;
    look.click("Sort by column A");
    look.wait(|look| look.column()[1] == "Apple");
    look.keys(onyx_ui::main_key!("f"));
    look.keys("P");
    look.wait(|look| look.found() == "1 of 3");
    let cell = |address: &str, value: &str| Some((address.into(), value.into()));
    assert_eq!(look.chosen(), cell("A3", "Apple"));
    look.keys("enter");
    // It is the second row of the file, and stays so.
    assert_eq!(look.chosen(), cell("A2", "Pear"));
    look.keys("shift-enter shift-enter");
    assert_eq!(look.chosen(), cell("A4", "Plum"));
    look.keys("escape down");
    // Without the field, the cells have the keys again.
    assert!(look.read(|view, _| view.find.is_none()));
    look.keys(onyx_ui::main_key!("c"));
    let copied = look.hand.read_from_clipboard().unwrap().text();
    assert_eq!(copied, look.chosen().map(|(_, value)| value));
}

#[gpui_kit::test]
async fn a_changed_file_is_shown_in_the_same_order(cx: &mut TestAppContext) {
    let mut look = open("a.csv", FRUIT, cx).await;
    look.click("Sort by column A");
    look.wait(|look| look.column()[1] == "Apple");
    look.tree
        .write("a.csv", "Name,Count,New\nPear,1,2\nFig,2,3\n");
    let path = AbsPath::parse(look.tree.at("a.csv")).unwrap();
    let glance = look
        .viewer
        .read_with(&look.hand, |it, _| it.glance().clone());
    glance.update(&mut look.hand, |glance, cx| {
        glance.show(path, Category::Document, cx);
    });
    look.wait(|look| look.column() == ["Name", "Fig", "Pear"]);
}

#[gpui_kit::test]
async fn a_text_can_be_changed_elsewhere(cx: &mut TestAppContext) {
    let mut look = open("a.tsv", "a\tb\n1\t2", cx).await;
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let heard = std::rc::Rc::clone(&events);
    let viewer = look.viewer.clone();
    look.hand.update(|_, cx| {
        cx.subscribe(&viewer, move |_, event: &ViewerEvent, _| {
            heard.borrow_mut().push(*event);
        })
        .detach();
    });
    look.click("Edit as text");
    assert_eq!(*events.borrow(), [ViewerEvent::TextWanted]);
}
