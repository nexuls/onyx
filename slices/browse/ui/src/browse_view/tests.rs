//! Tests of a folder view, with real folders and simulated keys and clicks.

use std::time::{Duration, Instant};

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AnyWindowHandle, InputEvent as _, KeyUpEvent, Keystroke, Modifiers, MouseButton,
    MouseDownEvent, MouseUpEvent, TestAppContext, WindowOptions,
};
use onyx_browse::FolderError;
use onyx_testkit::Tree;
use onyx_ui::main_key;

use super::*;

mod band;
mod columns;
mod naming;

/// A view in a window. The folder is read on a real thread, so tests wait.
struct Screen<'a> {
    cx: &'a mut TestAppContext,
    window: AnyWindowHandle,
    view: Entity<BrowseView>,
}

impl<'a> Screen<'a> {
    async fn open(folder: AbsPath, cx: &'a mut TestAppContext) -> Self {
        // The thread of the folder may wake the interface at any time.
        cx.executor().allow_parking();
        let opening = cx.update(|cx| {
            gpui_kit::init(cx);
            onyx_ui::init(cx);
            crate::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                let view =
                    cx.new(|cx| BrowseView::new(folder, None, ViewSettings::default(), window, cx));
                window.focus(&view.focus_handle(cx), cx);
                view
            })
        });
        let (window, view) = opening.await.unwrap();
        Self { cx, window, view }
    }

    #[track_caller]
    fn wait(&mut self, what: &str, done: impl Fn(&BrowseView) -> bool) {
        let start = Instant::now();
        loop {
            self.cx.run_until_parked();
            if self.cx.update(|cx| done(self.view.read(cx))) {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "waited for {what}"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[track_caller]
    fn wait_for_names(&mut self, wanted: &[&str]) {
        self.wait(&format!("{wanted:?}"), |view| names(view) == wanted);
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(self.window, keys);
        self.cx.run_until_parked();
    }

    /// Presses a key and lets it go, which is what makes a button act.
    fn press(&mut self, key: &'static str) {
        self.keys(key);
        let keystroke = Keystroke::parse(key).unwrap();
        let up = KeyUpEvent { keystroke }.to_platform_input();
        let sent = self.cx.update_window(self.window, |_, window, cx| {
            window.dispatch_event(up, cx);
        });
        sent.unwrap();
    }

    fn click(&mut self, label: &str, button: MouseButton, modifiers: Modifiers, count: usize) {
        let position = self
            .cx
            .update_window(self.window, |_, window, _| {
                window.find_by_label(label).bounds().center()
            })
            .unwrap();
        for click_count in 1..=count {
            let down = MouseDownEvent {
                button,
                position,
                modifiers,
                click_count,
                first_mouse: false,
            };
            let up = MouseUpEvent {
                button,
                position,
                modifiers,
                click_count,
            };
            for event in [down.to_platform_input(), up.to_platform_input()] {
                let window = self.window;
                let sent = self.cx.update_window(window, |_, window, cx| {
                    window.dispatch_event(event, cx);
                });
                sent.unwrap();
            }
        }
        self.cx.run_until_parked();
    }

    fn read<T>(&mut self, read: impl FnOnce(&BrowseView) -> T) -> T {
        self.cx.update(|cx| read(self.view.read(cx)))
    }

    fn events(&mut self) -> async_channel::Receiver<BrowseEvent> {
        let (sender, events) = async_channel::unbounded();
        self.cx.update(|cx| {
            cx.subscribe(&self.view, move |_, event: &BrowseEvent, _| {
                sender.try_send(event.clone()).unwrap();
            })
            .detach();
        });
        events
    }
}

fn names(view: &BrowseView) -> Vec<String> {
    let rows = view.rows().into_iter().flat_map(onyx_browse::Rows::iter);
    rows.map(|row| row.name.display().to_string()).collect()
}

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

fn cursor(view: &BrowseView) -> Option<String> {
    let row = view.selection.cursor()?;
    Some(row.name.display().to_string())
}

#[gpui_kit::test]
async fn changes_on_disk_appear_by_themselves(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = a", "b.txt = b"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["a.txt", "b.txt"]);
    screen.keys("down down");
    assert_eq!(screen.read(cursor).as_deref(), Some("b.txt"));

    tree.write("aa.txt", "new");
    screen.wait_for_names(&["a.txt", "aa.txt", "b.txt"]);
    tree.remove("a.txt");
    screen.wait_for_names(&["aa.txt", "b.txt"]);
    // The file is still chosen, wherever its row went.
    assert_eq!(screen.read(cursor).as_deref(), Some("b.txt"));
    assert_eq!(screen.read(BrowseView::status), "1 item selected, 1 byte");
}

#[gpui_kit::test]
async fn going_up_and_back_returns_to_the_same_entry(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/deep/", "docs/x.txt = x", "music/"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["docs", "music"]);
    screen.click("docs", MouseButton::Left, Modifiers::none(), 2);
    screen.wait_for_names(&["deep", "x.txt"]);
    screen.keys("end backspace");
    screen.wait("the folder we came from", |view| {
        cursor(view).as_deref() == Some("docs")
    });
    screen.keys("alt-left");
    screen.wait("the file we were on", |view| {
        cursor(view).as_deref() == Some("x.txt")
    });
    screen.keys("alt-left alt-right");
    screen.wait_for_names(&["deep", "x.txt"]);
}

#[gpui_kit::test]
async fn clicks_choose_like_in_other_file_managers(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 1", "c = 1", "d/"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["d", "a", "b", "c"]);
    let events = screen.events();
    let left = MouseButton::Left;
    screen.click("a", left, Modifiers::none(), 1);
    screen.click("c", left, Modifiers::shift(), 1);
    assert_eq!(screen.read(|view| view.selection.count()), 3);
    let toggle = screen.cx.update(|cx| Modifiers::secondary_key(cx));
    screen.click("b", left, toggle, 1);
    assert_eq!(screen.read(|view| view.selection.count()), 2);
    screen.keys("escape");
    assert_eq!(screen.read(|view| view.selection.count()), 0);

    screen.click("a", left, Modifiers::none(), 2);
    let file = BrowseEvent::FileOpened(path(&tree, "a"));
    assert_eq!(events.try_recv().unwrap(), file);
    screen.click("d", MouseButton::Middle, Modifiers::none(), 1);
    let folder = BrowseEvent::NewTabWanted(path(&tree, "d"));
    assert_eq!(events.try_recv().unwrap(), folder);
}

#[gpui_kit::test]
async fn typing_finds_and_the_filter_narrows(cx: &mut TestAppContext) {
    let tree = Tree::new(&["apple = 1", "banana = 1", "blue = 1", ".hidden = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["apple", "banana", "blue"]);
    screen.cx.simulate_input(screen.window, "bl");
    assert_eq!(screen.read(cursor).as_deref(), Some("blue"));

    screen.keys(main_key!("h"));
    screen.wait_for_names(&[".hidden", "apple", "banana", "blue"]);
    screen.keys(main_key!("f"));
    screen.cx.simulate_input(screen.window, "an");
    screen.wait_for_names(&["banana"]);
    screen.keys("escape");
    screen.wait_for_names(&[".hidden", "apple", "banana", "blue"]);
}

#[gpui_kit::test]
async fn a_typed_path_opens_and_a_file_is_shown_in_its_folder(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a = 1", "docs/b = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["docs"]);
    screen.keys(main_key!("l"));
    screen.cx.simulate_input(screen.window, "docs/b");
    screen.keys("enter");
    screen.wait_for_names(&["a", "b"]);
    screen.wait("the file", |view| cursor(view).as_deref() == Some("b"));
    // The list has the focus again, and the file is no step in the history.
    screen.keys("up");
    assert_eq!(screen.read(cursor).as_deref(), Some("a"));
    screen.keys("alt-left");
    screen.wait_for_names(&["docs"]);
}

#[gpui_kit::test]
async fn a_missing_folder_says_so_and_appears_when_it_comes_back(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let mut screen = Screen::open(path(&tree, "later"), cx).await;
    screen.wait("the error", |view| {
        let super::Screen::Showing(snapshot) = &view.screen else {
            return false;
        };
        matches!(snapshot.listing, Listing::Failed(FolderError::Missing))
    });
    tree.write("later/now", "here");
    screen.wait_for_names(&["now"]);
}

#[gpui_kit::test]
async fn a_grid_moves_in_both_directions(cx: &mut TestAppContext) {
    let files: Vec<_> = (10..60).map(|number| format!("{number} = x")).collect();
    let files: Vec<_> = files.iter().map(String::as_str).collect();
    let tree = Tree::new(&files);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait("the files", |view| names(view).len() == 50);
    screen.keys("alt-2");
    let columns = screen.read(BrowseView::columns);
    assert!(columns > 2, "{columns} columns");
    screen.keys("home right down");
    assert_eq!(screen.read(cursor), Some((10 + 1 + columns).to_string()));
    screen.keys("left up");
    assert_eq!(screen.read(cursor).as_deref(), Some("10"));
    screen.keys(main_key!("="));
    assert!(screen.read(BrowseView::columns) < columns);
    // Every tile can be found, so none is drawn on top of another.
    screen.click("11", MouseButton::Left, Modifiers::none(), 1);
    assert_eq!(screen.read(cursor).as_deref(), Some("11"));
}

#[gpui_kit::test]
async fn the_header_sorts_with_keys_alone(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 333", "c = 22"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["a", "b", "c"]);
    let events = screen.events();
    // From the list to its header.
    screen.keys("tab");
    screen.press("enter");
    screen.wait_for_names(&["c", "b", "a"]);
    screen.keys("right");
    screen.press("space");
    screen.wait_for_names(&["b", "c", "a"]);
    assert_eq!(screen.read(cursor), None);
    // Back in the list, the arrows move the cursor again.
    screen.keys("down down");
    assert_eq!(screen.read(cursor).as_deref(), Some("b"));
    // Enter in the header sorted, and did not open a file.
    while let Ok(event) = events.try_recv() {
        assert_eq!(event, BrowseEvent::SettingsChanged);
    }
}
