//! Tests of the editor with simulated keys, on temporary files.

use std::time::{Duration, Instant};

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AnyWindowHandle, Entity, Modifiers, TestAppContext, VisualTestContext, WindowOptions,
};
use onyx_testkit::Tree;
use onyx_ui::main_key;

use super::*;

/// The editor over its line, as in the window.
struct Frame(Entity<EditorView>, Entity<StatusLine>);

impl Render for Frame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = gpui_kit::div().flex_1().child(self.0.clone());
        let line = gpui_kit::div().h(gpui_kit::px(28.0)).flex();
        let parts = self.1.read(cx).parts(cx);
        let line = line.children(parts.map(|parts| {
            let line = gpui_kit::div().flex().child(parts.place);
            let line = line.child(parts.indentation).child(parts.encoding);
            line.child(parts.endings).child(parts.saved)
        }));
        let frame = gpui_kit::div().size_full().flex().flex_col();
        frame.child(editor).child(line)
    }
}

pub(super) struct Setup {
    tree: Tree,
    pub(super) window: AnyWindowHandle,
    pub(super) view: Entity<EditorView>,
}

impl Setup {
    /// Opens the first file of a tree.
    pub(super) async fn new(name: &str, content: &str, cx: &mut TestAppContext) -> Self {
        let tree = Tree::new(&[]);
        tree.write(name, content);
        let path = AbsPath::parse(tree.at(name)).unwrap();
        // Files are read and watched by threads.
        cx.executor().allow_parking();
        let opening = cx.update(|cx| {
            gpui_kit::init(cx);
            onyx_ui::init(cx);
            crate::init("Browse", cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                let view = cx.new(|cx| EditorView::new(path, window, cx));
                window.focus(&view.focus_handle(cx), cx);
                let line = cx.new(|cx| {
                    let mut line = StatusLine::default();
                    line.show(Some(view.clone()), cx);
                    line
                });
                cx.new(|_| Frame(view, line))
            })
        });
        let (window, frame) = opening.await.unwrap();
        let view = cx.update(|cx| frame.read(cx).0.clone());
        let setup = Self { tree, window, view };
        setup.wait(cx, "the file", |view, _| view.is_settled());
        setup
    }

    #[track_caller]
    pub(super) fn wait(
        &self,
        cx: &mut TestAppContext,
        what: &str,
        done: impl Fn(&EditorView, &App) -> bool,
    ) {
        let start = Instant::now();
        while !cx.update(|cx| done(self.view.read(cx), cx)) {
            cx.executor().advance_clock(Duration::from_millis(200));
            cx.run_until_parked();
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "waited for {what}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub(super) fn keys(&self, cx: &mut TestAppContext, keys: &str) {
        cx.simulate_keystrokes(self.window, keys);
    }

    pub(super) fn click(&self, label: &'static str, cx: &mut TestAppContext) {
        let place = cx.update_window(self.window, |_, window, cx| {
            window.draw(cx).clear(cx);
            let button = window.try_find_by_label(label).expect(label);
            button.bounds().center()
        });
        let mut cx = VisualTestContext::from_window(self.window, cx);
        cx.simulate_click(place.unwrap(), Modifiers::default());
        cx.run_until_parked();
    }

    pub(super) fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.tree.at(name)).unwrap()
    }
}

pub(super) fn text(view: &EditorView, cx: &App) -> String {
    view.editor.read(cx).text().to_string()
}

#[gpui_kit::test]
async fn a_text_is_changed_and_saved(cx: &mut TestAppContext) {
    let setup = Setup::new("a.txt", "one\r\ntwo\r\n", cx).await;
    assert!(!cx.update(|cx| setup.view.read(cx).is_unsaved(cx)));
    setup.keys(cx, "x");
    setup.wait(cx, "a change", EditorView::is_unsaved);
    assert_eq!(setup.read("a.txt"), "one\r\ntwo\r\n");
    // Nothing is left to save after taking it back.
    setup.keys(cx, main_key!("z"));
    setup.wait(cx, "no change", |view, cx| !view.is_unsaved(cx));
    setup.keys(cx, "y");
    setup.keys(cx, main_key!("s"));
    setup.wait(cx, "saving", |view, cx| !view.is_unsaved(cx));
    assert_eq!(setup.read("a.txt"), "yone\r\ntwo\r\n");
}

#[gpui_kit::test]
async fn an_untouched_text_follows_its_file(cx: &mut TestAppContext) {
    let setup = Setup::new("a.txt", "one\ntwo\n", cx).await;
    setup.keys(cx, "down right");
    setup.tree.write("a.txt", "one\ntwo\nthree\n");
    setup.wait(cx, "the new text", |view, cx| {
        text(view, cx).contains("three")
    });
    let place = cx.update(|cx| {
        let view = setup.view.read(cx);
        assert!(!view.is_unsaved(cx) && view.notice.is_none());
        view.editor.read(cx).cursor_position()
    });
    assert_eq!((place.line, place.character), (1, 1));
}

#[gpui_kit::test]
async fn a_changed_text_and_file_wait_for_the_user(cx: &mut TestAppContext) {
    let setup = Setup::new("a.txt", "one\n", cx).await;
    setup.keys(cx, "x");
    setup.tree.write("a.txt", "theirs\n");
    let asks = |view: &EditorView, _: &App| matches!(view.notice, Some(Notice::Changed));
    setup.wait(cx, "a notice", asks);
    // Saving as usual does not decide it.
    setup.keys(cx, main_key!("s"));
    cx.run_until_parked();
    setup.wait(
        cx,
        "an answer",
        |view, _| matches!(&view.state, State::Open(open) if open.saving.is_none()),
    );
    assert_eq!(setup.read("a.txt"), "theirs\n");
    cx.update(|cx| assert!(asks(setup.view.read(cx), cx) && setup.view.read(cx).is_unsaved(cx)));

    cx.update_window(setup.window, |_, window, cx| {
        let view = setup.view.clone();
        view.update(cx, |view, cx| view.save_regardless(window, cx));
    })
    .unwrap();
    setup.wait(cx, "saving", |view, cx| !view.is_unsaved(cx));
    assert_eq!(setup.read("a.txt"), "xone\n");
}

#[gpui_kit::test]
async fn the_text_of_a_deleted_file_is_unsaved(cx: &mut TestAppContext) {
    let setup = Setup::new("a.txt", "one\n", cx).await;
    setup.tree.remove("a.txt");
    setup.wait(cx, "a notice", EditorView::is_unsaved);
    setup.tree.write("a.txt", "one\n");
    setup.wait(cx, "the file again", |view, cx| !view.is_unsaved(cx));
}

#[gpui_kit::test]
async fn a_line_is_found_by_its_number(cx: &mut TestAppContext) {
    let setup = Setup::new("a.txt", "one\ntwo\nthree\n", cx).await;
    setup.keys(cx, main_key!("g"));
    setup.keys(cx, "3 : 2 enter z");
    setup.wait(cx, "typing", |view, cx| text(view, cx).contains("tzhree"));
    // Leaving the field goes nowhere, and the keys are in the text again.
    setup.keys(cx, main_key!("g"));
    setup.keys(cx, "1 escape q");
    setup.wait(cx, "typing", |view, cx| text(view, cx).contains("tzqhree"));
    let told = cx.update_window(setup.window, |_, window, cx| {
        window.draw(cx).clear(cx);
        assert!(window.try_find_by_label("Ln 3, Col 4").is_some());
        ["Indentation", "Encoding", "Line endings", "Changes"].map(|label| {
            let part = window.find_by_label(label);
            part.value().map_or_default(str::to_owned)
        })
    });
    let told = told.unwrap();
    assert_eq!(told, ["Spaces: 4", "UTF-8", "LF", "Not saved"]);
}

#[gpui_kit::test]
async fn what_is_no_text_is_not_opened(cx: &mut TestAppContext) {
    let setup = Setup::new("a.bin", "one\0two", cx).await;
    cx.update(|cx| {
        let view = setup.view.read(cx);
        assert!(matches!(&view.state, State::Failed(OpenError::NotText(_))));
        assert!(!view.is_unsaved(cx));
    });
}

#[gpui_kit::test]
async fn a_renamed_file_takes_its_text_along(cx: &mut TestAppContext) {
    let setup = Setup::new("a.txt", "one\n", cx).await;
    setup.keys(cx, "x");
    setup.tree.rename("a.txt", "b.txt");
    let path = AbsPath::parse(setup.tree.at("b.txt")).unwrap();
    cx.update_window(setup.window, |_, window, cx| {
        setup
            .view
            .update(cx, |view, cx| view.follow_to(path, window, cx));
    })
    .unwrap();
    setup.keys(cx, main_key!("s"));
    setup.wait(cx, "saving", |view, cx| !view.is_unsaved(cx));
    assert_eq!(setup.read("b.txt"), "xone\n");
    assert!(!setup.tree.at("a.txt").exists());
}

#[gpui_kit::test]
async fn the_buttons_do_what_the_keys_do(cx: &mut TestAppContext) {
    let setup = Setup::new("a.txt", "one\n", cx).await;
    setup.keys(cx, "x");
    setup.wait(cx, "a change", EditorView::is_unsaved);
    setup.click("More", cx);
    setup.click("Undo", cx);
    setup.wait(cx, "no change", |view, cx| !view.is_unsaved(cx));
    setup.click("More", cx);
    setup.click("Do again", cx);
    setup.wait(cx, "the change again", EditorView::is_unsaved);
    setup.click("Save", cx);
    setup.wait(cx, "saving", |view, cx| !view.is_unsaved(cx));
    assert_eq!(setup.read("a.txt"), "xone\n");
    setup.click("More", cx);
    setup.click("Go to a line", cx);
    assert!(cx.update(|cx| setup.view.read(cx).line.is_some()));
}
