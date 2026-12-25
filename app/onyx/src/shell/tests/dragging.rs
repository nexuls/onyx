//! Tests of dragging files with a real mouse path, through the whole window.

use gpui_kit::{
    ExternalPaths, FileDropEvent, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, PlatformInput, Point, point, px,
};

use super::transfers::{press, wait_for_files};
use super::*;

/// A window whose mouse is under control.
struct Hand<'a> {
    window: AnyWindowHandle,
    shell: Entity<Shell>,
    cx: &'a mut TestAppContext,
    keys: Modifiers,
}

impl<'a> Hand<'a> {
    async fn open(tree: &Tree, status: &str, cx: &'a mut TestAppContext) -> Self {
        let (window, shell) = open(tree.path(), cx).await;
        wait_for_status(&shell, status, cx);
        Self {
            window,
            shell,
            cx,
            keys: Modifiers::default(),
        }
    }

    fn send(&mut self, event: PlatformInput) {
        let sent = self.cx.update_window(self.window, |_, window, cx| {
            window.dispatch_event(event, cx);
            window.draw(cx).clear(cx);
        });
        sent.unwrap();
        self.cx.run_until_parked();
    }

    fn center(&mut self, label: &str) -> Point<Pixels> {
        let found = self.cx.update_window(self.window, |_, window, _| {
            window.find_by_label(label).bounds().center()
        });
        found.unwrap()
    }

    fn move_to(&mut self, position: Point<Pixels>) {
        self.send(PlatformInput::MouseMove(MouseMoveEvent {
            position,
            pressed_button: Some(MouseButton::Left),
            modifiers: self.keys,
        }));
    }

    fn take(&mut self, label: &str) {
        let position = self.center(label);
        self.send(PlatformInput::MouseDown(MouseDownEvent {
            position,
            button: MouseButton::Left,
            modifiers: self.keys,
            click_count: 1,
            first_mouse: false,
        }));
        self.move_to(position + point(px(4.0), px(0.0)));
    }

    fn release(&mut self, position: Point<Pixels>) {
        self.move_to(position);
        self.send(PlatformInput::MouseUp(MouseUpEvent {
            position,
            button: MouseButton::Left,
            modifiers: self.keys,
            click_count: 1,
        }));
    }

    fn drag(&mut self, from: &str, to: &str) {
        self.take(from);
        let to = self.center(to);
        self.release(to);
    }

    fn keys(&mut self, keys: &str) {
        press(self.window, keys, self.cx);
    }

    fn wait_for_status(&mut self, status: &str) {
        wait_for_status(&self.shell, status, self.cx);
    }

    fn wait_for_files(&mut self, tree: &Tree, files: &[&str]) {
        wait_for_files(tree, files, self.cx);
    }

    fn is_dragging(&mut self) -> bool {
        self.cx.update(|cx| cx.has_active_drag())
    }
}

fn copy_key() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::alt()
    } else {
        Modifiers::control()
    }
}

#[gpui_kit::test]
async fn chosen_files_go_into_the_folder_below_the_pointer(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "a = 1", "b = 2", "c = 3"]);
    let mut hand = Hand::open(&tree, "4 items", cx).await;
    hand.keys("end shift-up");
    hand.wait_for_status("2 items selected, 2 bytes");
    hand.drag("b", "docs");
    let moved = ["a = 1", "docs/", "docs/b = 2", "docs/c = 3"];
    hand.wait_for_files(&tree, &moved);
    hand.wait_for_status("2 items");

    hand.keys("end");
    hand.keys = copy_key();
    hand.drag("a", "docs");
    let copied = ["a = 1", "docs/", "docs/a = 1", "docs/b = 2", "docs/c = 3"];
    hand.wait_for_files(&tree, &copied);
    // The key alone asks for a copy in the same folder.
    let below = hand.center("a") + point(px(0.0), px(80.0));
    hand.take("a");
    hand.release(below);
    hand.wait_for_files(&tree, &[&["a (2) = 1"], &copied[..]].concat());
}

#[gpui_kit::test]
async fn files_that_are_dropped_where_they_are_stay(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/x = 1", "z = 2"]);
    let before = tree.list();
    let mut hand = Hand::open(&tree, "2 items", cx).await;
    hand.keys("home");
    let below = hand.center("z") + point(px(0.0), px(80.0));
    // Into itself, beside itself, and with Escape.
    hand.take("docs");
    let same = hand.center("docs") + point(px(60.0), px(0.0));
    hand.release(same);
    hand.take("docs");
    hand.release(below);
    hand.take("docs");
    assert!(hand.is_dragging());
    hand.keys("escape");
    assert!(!hand.is_dragging());
    hand.release(below);
    hand.wait_for_status("1 item selected");
    let busy = hand.shell.clone();
    assert!(
        !hand
            .cx
            .update(|cx| busy.read(cx).transfers.read(cx).is_busy())
    );
    assert_eq!(tree.list(), before);
}

#[gpui_kit::test]
async fn others_draw_a_band_and_a_trembling_hand_clicks(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "a = 1", "b = 2"]);
    let mut hand = Hand::open(&tree, "3 items", cx).await;
    hand.drag("b", "docs");
    hand.wait_for_status("3 items selected");
    // All are chosen, and a click chooses one of them.
    hand.take("a");
    let near = hand.center("a") + point(px(4.0), px(1.0));
    hand.release(near);
    hand.wait_for_status("1 item selected, 1 byte");
    assert_eq!(tree.list(), ["a = 1", "b = 2", "docs/"]);
}

#[gpui_kit::test]
async fn files_of_other_apps_are_copied(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "a = 1"]);
    let other = Tree::new(&["photo = 2"]);
    let mut hand = Hand::open(&tree, "2 items", cx).await;
    for (target, position) in [("docs", px(0.0)), ("a", px(80.0))] {
        let position = hand.center(target) + point(px(0.0), position);
        let paths = ExternalPaths([other.at("photo")].into_iter().collect());
        hand.send(PlatformInput::FileDrop(FileDropEvent::Entered {
            position,
            paths,
        }));
        hand.send(PlatformInput::FileDrop(FileDropEvent::Submit { position }));
    }
    hand.wait_for_files(&tree, &["a = 1", "docs/", "docs/photo = 2", "photo = 2"]);
    assert_eq!(other.list(), ["photo = 2"]);
}

#[gpui_kit::test]
async fn the_path_and_the_places_take_files(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/a = 1", "docs/b = 2", "music/"]);
    let mut hand = Hand::open(&tree, "2 items", cx).await;
    let music = AbsPath::parse(tree.at("music")).unwrap();
    let places = Places {
        folders: vec![(StandardFolder::Music, music)],
        volumes: Vec::new(),
    };
    let sidebar = hand.cx.update(|cx| hand.shell.read(cx).places.clone());
    hand.cx
        .update(|cx| sidebar.update(cx, |view, cx| view.show(places, cx)));
    hand.keys("home enter");
    hand.wait_for_status("2 items");
    hand.keys("home");
    hand.drag("a", "Music");
    hand.wait_for_files(&tree, &["docs/", "docs/b = 2", "music/", "music/a = 1"]);
    hand.wait_for_status("1 item");
    hand.keys("home");
    let root = tree.path().name().unwrap().display().to_string();
    hand.drag("b", &root);
    hand.wait_for_files(&tree, &["b = 2", "docs/", "music/", "music/a = 1"]);
}

#[gpui_kit::test]
async fn a_tab_takes_files_and_opens_when_they_rest_on_it(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/deep/", "a = 1", "b = 2"]);
    let mut hand = Hand::open(&tree, "3 items", cx).await;
    // Opens `docs` in a tab behind this one.
    hand.keys("home");
    hand.keys(main_key!("enter"));
    let shell = hand.shell.clone();
    assert_eq!(tabs(&shell, hand.cx).0.len(), 2);
    // The row has the same name as the tab, which is drawn first.
    let tab = hand.cx.update_window(hand.window, |_, window, _| {
        window.find_all_by_label("docs")[0].bounds().center()
    });
    let tab = tab.unwrap();
    hand.keys("end");
    hand.take("b");
    hand.release(tab);
    hand.wait_for_files(&tree, &["a = 1", "docs/", "docs/b = 2", "docs/deep/"]);

    hand.wait_for_status("2 items");
    hand.keys("end");
    hand.take("a");
    hand.move_to(tab);
    assert_eq!(tabs(&shell, hand.cx).1, 0);
    hand.cx.executor().advance_clock(Duration::from_millis(700));
    hand.cx.run_until_parked();
    assert_eq!(tabs(&shell, hand.cx).1, 1);
    hand.wait_for_status("2 items");
    hand.move_to(tab);
    let deep = hand.center("deep");
    hand.release(deep);
    let files = ["docs/", "docs/b = 2", "docs/deep/", "docs/deep/a = 1"];
    hand.wait_for_files(&tree, &files);
}
