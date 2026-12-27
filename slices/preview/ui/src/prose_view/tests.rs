//! Tests with a text that is written here, in a tab like that of the app.

use std::time::{Duration, Instant};

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AnyWindowHandle, Modifiers, TestAppContext, VisualTestContext, Window, WindowOptions,
};
use onyx_preview::testing::{letter, read_here};
use onyx_testkit::Tree;

use super::*;
use crate::ViewerView;

struct Look {
    tree: Tree,
    viewer: Entity<ViewerView>,
    hand: VisualTestContext,
}

fn paragraph(words: &str) -> String {
    format!("<p><r><t>{words}</t></r></p>")
}

async fn open(paragraphs: &str, cx: &mut TestAppContext) -> Look {
    read_here();
    let tree = Tree::new(&[]);
    tree.write_bytes("a.docx", &letter(paragraphs));
    // The file is read by a thread.
    cx.executor().allow_parking();
    let path = AbsPath::parse(tree.at("a.docx")).unwrap();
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
    look.wait(|look| look.prose().is_some());
    look
}

impl Look {
    fn prose(&self) -> Option<Entity<ProseView>> {
        let glance = self
            .viewer
            .read_with(&self.hand, |it, _| it.glance().clone());
        glance.read_with(&self.hand, |glance, _| glance.prose().cloned())
    }

    fn read<R>(&self, read: impl FnOnce(&ProseView, &App) -> R) -> R {
        self.prose().unwrap().read_with(&self.hand, read)
    }

    fn draw(&mut self) {
        self.hand.run_until_parked();
        self.hand.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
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

    fn found(&self) -> String {
        self.read(|view, cx| {
            let find = view.find.as_ref();
            find.map_or_default(|find| find.words(cx).to_string())
        })
    }

    fn scrolled(&self) -> Pixels {
        use gpui_kit::base::ScrollbarHandle as _;
        self.read(|view, cx| view.page.read(cx).list_state().offset().y)
    }
}

#[gpui_kit::test]
async fn words_are_found_and_searched_again_when_the_file_changes(cx: &mut TestAppContext) {
    let text = paragraph("one stone") + &paragraph("filler").repeat(200) + &paragraph("Stone 2");
    let mut look = open(&text, cx).await;
    look.click("Find");
    look.keys("s t o n e");
    look.wait(|look| look.found() == "1 of 2");
    look.keys("enter");
    assert_eq!(look.found(), "2 of 2");
    look.wait(|look| look.scrolled() < px(-1000.0));
    look.keys("enter");
    assert_eq!(look.found(), "1 of 2");

    look.tree
        .write_bytes("a.docx", &letter(&paragraph("stone").repeat(3)));
    look.wait(|look| look.found() == "1 of 3");
    look.keys("escape");
    assert!(look.read(|view, _| view.find.is_none()));
}

#[gpui_kit::test]
async fn keys_scroll_and_copy(cx: &mut TestAppContext) {
    let mut look = open(&paragraph("a * star").repeat(100), cx).await;
    look.keys("pagedown");
    look.wait(|look| look.scrolled() < px(-100.0));
    look.keys("home");
    look.wait(|look| look.scrolled() == px(0.0));
    look.keys("ctrl-a ctrl-c");
    let copied = look.hand.read_from_clipboard().and_then(|it| it.text());
    let copied = copied.unwrap();
    assert!(copied.starts_with("a * star\n"), "{copied:?}");
}

#[gpui_kit::test]
async fn links_within_the_text_lead_to_their_place(cx: &mut TestAppContext) {
    let text = paragraph("filler").repeat(200)
        + "<p><bookmarkStart name='here'/><r><t>End</t></r></p>"
        + &paragraph("filler").repeat(50);
    let look = &mut open(&text, cx).await;
    let view = look.prose().unwrap();
    view.update(&mut look.hand, |view, cx| view.follow("#nowhere", cx));
    look.draw();
    assert_eq!(look.scrolled(), px(0.0));
    view.update(&mut look.hand, |view, cx| view.follow("#here", cx));
    look.wait(|look| look.scrolled() < px(-1000.0));
}

#[test]
fn a_text_opens_only_pages_of_the_web() {
    for (link, wanted) in [
        ("https://a.example", true),
        ("MAILTO:a@b.example", true),
        ("file:///etc/passwd", false),
        ("javascript:alert(1)", false),
        ("other.docx", false),
    ] {
        assert_eq!(is_web(link), wanted, "{link}");
    }
}

#[gpui_kit::test]
async fn a_damaged_picture_is_asked_for_once(cx: &mut TestAppContext) {
    let text = "<p><r><drawing><blip embed='picture'/></drawing></r></p>";
    let mut look = open(text, cx).await;
    let view = look.prose().unwrap();
    let ask = |look: &mut Look, address: &str| {
        let address = address.to_owned().into();
        view.update(&mut look.hand, |view, cx| view.picture(&address, cx))
    };
    look.wait(|_| true);
    let start = Instant::now();
    while ask(&mut look, "picture:0").is_none() {
        assert!(start.elapsed() < Duration::from_secs(10), "no answer");
        look.draw();
    }
    assert!(matches!(ask(&mut look, "picture:0"), Some(Err(_))));
    // Whatever the text says, there is nothing else to be had.
    for address in ["picture:1", "https://a.example/a.png", "/etc/a.png"] {
        assert!(matches!(ask(&mut look, address), Some(Err(_))), "{address}");
    }
}

#[gpui_kit::test]
async fn a_text_without_words_says_so(cx: &mut TestAppContext) {
    let mut look = open("<p/>", cx).await;
    look.click("There is no text in it.");
}
