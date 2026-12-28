//! Tests with documents that are written here, and read without a helper.

use std::time::{Duration, Instant};

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AnyWindowHandle, Entity, Modifiers, MouseButton, MouseDownEvent, Pixels, Point, ScrollDelta,
    ScrollEvent, TestAppContext, VisualTestContext, WindowOptions, point,
};
use onyx_preview::testing::{pdf, read_here};
use onyx_testkit::Tree;

use super::*;
use crate::ViewerView;

mod turning;

pub(crate) struct Look {
    pub(crate) tree: Tree,
    viewer: Entity<ViewerView>,
    pub(crate) hand: VisualTestContext,
}

pub(crate) async fn open(content: &str, cx: &mut TestAppContext) -> Look {
    let tree = Tree::new(&[]);
    tree.write("paper.pdf", content);
    open_in(tree, "paper.pdf", cx).await
}

pub(crate) async fn open_in(tree: Tree, name: &str, cx: &mut TestAppContext) -> Look {
    read_here();
    // The file is read by a thread.
    cx.executor().allow_parking();
    let path = AbsPath::parse(tree.at(name)).unwrap();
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
    look.wait(DocumentView::is_settled);
    look
}

impl Look {
    pub(crate) fn document(&self) -> Option<Entity<DocumentView>> {
        self.viewer
            .read_with(&self.hand, |viewer, cx| viewer.document(cx).cloned())
    }

    pub(crate) fn read<R>(&self, read: impl FnOnce(&DocumentView, &App) -> R) -> R {
        self.document().unwrap().read_with(&self.hand, read)
    }

    pub(crate) fn page(&self) -> usize {
        self.read(|view, _| view.current())
    }

    #[track_caller]
    pub(crate) fn wait(&mut self, wanted: impl Fn(&DocumentView) -> bool) {
        let start = Instant::now();
        loop {
            self.hand
                .executor()
                .advance_clock(Duration::from_millis(200));
            self.draw();
            if self.document().is_some() && self.read(|view, _| wanted(view)) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "it never came");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// As if the tab was closed: another view takes the place in the window.
    pub(crate) fn close(&mut self) {
        let empty = AbsPath::parse(self.tree.at("none.txt")).unwrap();
        self.viewer = self.hand.update(|window, cx| {
            let view = cx.new(|cx| ViewerView::tab(empty, None, cx));
            let shown = view.clone();
            window.replace_root(cx, |window, cx| {
                gpui_kit::base::Root::new(shown, window, cx)
            });
            view
        });
        self.draw();
    }

    pub(crate) fn draw(&mut self) {
        self.hand.run_until_parked();
        self.hand.update(|window, cx| window.draw(cx).clear(cx));
        self.hand.run_until_parked();
    }

    pub(crate) fn keys(&mut self, keys: &str) {
        self.draw();
        self.hand.simulate_keystrokes(keys);
        self.draw();
    }

    fn place_of(&mut self, label: &str) -> Point<Pixels> {
        self.draw();
        self.hand
            .update(|window, _| window.find_by_label(label).bounds().center())
    }

    fn click(&mut self, label: &str) {
        let place = self.place_of(label);
        self.hand.simulate_click(place, Modifiers::default());
        self.draw();
    }

    /// Where some letters of a page are in the window.
    fn letters(&self, page: usize, text: &str) -> Point<Pixels> {
        self.read(|view, _| {
            let words = view.words(page).unwrap();
            let letters = onyx_preview::find_in(words.all(), text).remove(0);
            let area = words.lines(letters)[0];
            let middle = (
                f32::midpoint(area.left, area.right),
                f32::midpoint(area.top, area.bottom),
            );
            let (across, down) = view.shelf.place(page, middle);
            view.scroll.bounds().origin + view.scroll.offset() + point(px(across), px(down))
        })
    }
}

#[gpui_kit::test]
async fn a_long_document_holds_only_the_pages_in_sight(cx: &mut TestAppContext) {
    let mut look = open(&pdf(1000), cx).await;
    assert_eq!((look.read(|view, _| view.count()), look.page()), (1000, 0));
    for _ in 0..12 {
        look.keys("pagedown");
        look.wait(DocumentView::is_settled);
    }
    look.keys("end");
    look.wait(DocumentView::is_settled);
    assert_eq!(look.page(), 999);
    look.read(|view, _| {
        assert!(view.pages.len() <= 5, "{}", view.pages.len());
        assert!(view.texts.len() <= 12, "{}", view.texts.len());
    });
    look.keys("left");
    assert_eq!(look.page(), 998);
    look.keys("home right space");
    assert_eq!(look.page(), 1);
}

#[gpui_kit::test]
async fn words_are_chosen_copied_and_found(cx: &mut TestAppContext) {
    let mut look = open(&pdf(9), cx).await;
    look.wait(|view| view.words(0).is_some());
    let position = look.letters(0, "stone");
    look.hand.simulate_event(MouseDownEvent {
        position,
        button: MouseButton::Left,
        click_count: 2,
        ..MouseDownEvent::default()
    });
    assert_eq!(look.read(|view, _| view.chosen()).as_deref(), Some("stone"));
    look.keys("ctrl-c");
    let copied = look.hand.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("stone"));

    // From one word to another, over the end of a line.
    let (from, to) = (look.letters(0, "polished"), look.letters(0, "This is"));
    let no_keys = Modifiers::default();
    look.hand
        .simulate_mouse_down(from, MouseButton::Left, no_keys);
    look.draw();
    look.hand
        .simulate_mouse_move(to, MouseButton::Left, no_keys);
    look.hand.simulate_mouse_up(to, MouseButton::Left, no_keys);
    let chosen = look.read(|view, _| view.chosen()).unwrap();
    assert!(chosen.contains("ed.\nTh"), "{chosen:?}");

    look.keys("ctrl-a ctrl-c");
    look.wait(|_| true);
    let start = Instant::now();
    loop {
        look.hand.run_until_parked();
        let text = look.hand.read_from_clipboard().and_then(|item| item.text());
        if text.is_some_and(|text| text.contains("Chapter 1") && text.contains("page 9,")) {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "not all of it");
        std::thread::sleep(Duration::from_millis(2));
    }

    // Digits are letters in a field, and not commands.
    look.keys("ctrl-f");
    look.hand.simulate_input("page 1");
    look.wait(|view| view.find.as_ref().is_some_and(|find| !find.is_searching()));
    let said = |look: &Look| look.read(|view, cx| view.find.as_ref().unwrap().words(cx));
    assert_eq!(said(&look), "1 of 1");
    look.keys("backspace");
    look.hand.simulate_input("9");
    look.wait(|view| view.find.as_ref().is_some_and(|find| !find.is_searching()));
    look.wait(DocumentView::is_settled);
    assert_eq!((said(&look).as_ref(), look.page()), ("1 of 1", 8));
    look.keys("backspace");
    look.wait(|view| view.find.as_ref().is_some_and(|find| !find.is_searching()));
    look.keys("enter enter shift-enter");
    assert_eq!(said(&look).as_ref().split(' ').next_back(), Some("9"));
    look.keys("escape");
    assert!(look.read(|view, _| view.find.is_none()));
    look.keys("ctrl-g 4 enter");
    assert_eq!(look.page(), 3);
}

#[gpui_kit::test]
async fn links_and_the_panel_lead_through_the_document(cx: &mut TestAppContext) {
    let mut look = open(&pdf(20), cx).await;
    look.keys("end");
    look.wait(|view| view.words(19).is_some());
    look.click("Page 1");
    assert_eq!(look.page(), 0);
    look.wait(|view| view.words(0).is_some());
    look.click("https://example.org/onyx");
    let opened = look.hand.opened_url();
    assert_eq!(opened.as_deref(), Some("https://example.org/onyx"));

    look.keys("p");
    look.click("Chapter 3");
    assert_eq!(look.page(), 2);
    look.click("Pages");
    look.wait(|view| view.strip.is_settled(3));
    look.click("Go to page 4");
    assert_eq!(look.page(), 3);
    look.keys("p");
    assert!(look.read(|view, _| view.panel.is_none()));
}

#[gpui_kit::test]
async fn what_is_below_the_pointer_stays_while_zooming(cx: &mut TestAppContext) {
    let mut look = open(&pdf(9), cx).await;
    look.keys("pagedown pagedown");
    look.wait(|view| view.words(view.current()).is_some());
    let page = look.page();
    let before = look.letters(page, "Chapter");
    let there = |look: &Look| look.letters(page, "Chapter");
    look.hand.simulate_event(ScrollEvent {
        position: before,
        delta: ScrollDelta::Lines(point(0.0, 6.0)),
        modifiers: Modifiers::control(),
        ..ScrollEvent::default()
    });
    look.draw();
    let away = there(&look) - before;
    assert!(away.x.abs() < px(1.5) && away.y.abs() < px(1.5), "{away:?}");
    // Very close, only a part of the page is sharp.
    look.keys("+ + + + + + + +");
    look.wait(DocumentView::is_settled);
    look.wait(|view| view.pages.drawn(view.current()).len() == 2);
    look.keys("0");
    look.read(|view, _| assert_eq!(view.zoom, Zoom::Width));
    look.keys("0");
    look.read(|view, _| assert_eq!(view.zoom, Zoom::Page));
    look.keys("0");
    look.read(|view, _| assert_eq!(view.zoom, Zoom::Usual));
}

#[gpui_kit::test]
async fn a_new_state_of_the_file_is_shown_at_the_same_place(cx: &mut TestAppContext) {
    let mut look = open(&pdf(9), cx).await;
    look.keys("ctrl-g 5 enter");
    assert_eq!(look.page(), 4);
    look.tree.write("paper.pdf", &pdf(7));
    look.wait(|view| view.count() == 7 && view.is_settled());
    assert_eq!(look.page(), 4);
}
