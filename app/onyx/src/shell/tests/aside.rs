//! Tests of the preview beside the files: when it comes, and that no click goes astray.

use gpui_kit::{
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, PlatformInput, Point, px, size,
};
use onyx_workbench::Side;

use super::*;

mod pages;

const PREVIEW: &str = "About what is chosen";

struct Look<'a> {
    window: AnyWindowHandle,
    shell: Entity<Shell>,
    cx: &'a mut TestAppContext,
}

impl<'a> Look<'a> {
    async fn at(tree: &Tree, status: &str, cx: &'a mut TestAppContext) -> Self {
        let (window, shell) = open(tree.path(), cx).await;
        wait_for_status(&shell, status, cx);
        let mut look = Self { window, shell, cx };
        look.draw();
        look
    }

    /// Two frames, since a view answers to a new size with the next one.
    fn draw(&mut self) {
        for _ in 0..2 {
            let drawn = self.cx.update_window(self.window, |_, window, cx| {
                window.draw(cx).clear(cx);
            });
            drawn.unwrap();
            self.cx.run_until_parked();
        }
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(self.window, keys);
        self.draw();
    }

    fn pass(&mut self, milliseconds: u64) {
        let time = Duration::from_millis(milliseconds);
        self.cx.executor().advance_clock(time);
        self.draw();
    }

    fn center(&mut self, label: &str) -> Point<Pixels> {
        let found = self.cx.update_window(self.window, |_, window, _| {
            // The status bar has permissions as well, but comes later.
            window.find_all_by_label(label)[0].bounds().center()
        });
        found.unwrap()
    }

    fn click(&mut self, position: Point<Pixels>, click_count: usize) {
        let (button, modifiers) = (MouseButton::Left, Modifiers::default());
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
        for event in [PlatformInput::MouseDown(down), PlatformInput::MouseUp(up)] {
            let sent = self.cx.update_window(self.window, |_, window, cx| {
                window.dispatch_event(event, cx);
            });
            sent.unwrap();
        }
        self.draw();
    }

    fn shows(&mut self, label: &str) -> bool {
        let found = self.cx.update_window(self.window, |_, window, _| {
            !window.find_all_by_label(label).is_empty()
        });
        found.unwrap()
    }

    /// Waits for the threads that read files.
    #[track_caller]
    fn wait_until_shows(&mut self, label: &str) {
        let start = Instant::now();
        while !self.shows(label) {
            assert!(start.elapsed() < Duration::from_secs(10), "no {label:?}");
            std::thread::sleep(Duration::from_millis(2));
            self.pass(10);
        }
    }

    /// The names of all tabs in the focused pane.
    fn tabs(&mut self) -> Vec<SharedString> {
        tabs(&self.shell, self.cx).0
    }
}

/// Texts with names in a row, more than fit into a line of tiles.
fn many() -> Tree {
    let names: Vec<_> = (10..50).map(|number| format!("{number}.txt = 1")).collect();
    Tree::new(&names.iter().map(String::as_str).collect::<Vec<_>>())
}

/// The tile at the end of the first line, which moves when there is less room.
fn at_the_edge(look: &mut Look<'_>) -> (String, Point<Pixels>) {
    let top = look.center("10.txt").y;
    let mut last = 10;
    while look.shows(&format!("{}.txt", last + 1))
        && look.center(&format!("{}.txt", last + 1)).y == top
    {
        last += 1;
    }
    assert!(last > 12, "a line has several tiles");
    let name = format!("{last}.txt");
    let place = look.center(&name);
    (name, place)
}

#[gpui_kit::test]
async fn two_clicks_open_the_file_below_the_pointer(cx: &mut TestAppContext) {
    let tree = many();
    let mut look = Look::at(&tree, "40 items", cx).await;
    look.keys("alt-2");
    let (name, edge) = at_the_edge(&mut look);

    // As slow as two clicks that belong together can be.
    look.click(edge, 1);
    look.pass(499);
    assert!(!look.shows(PREVIEW));
    look.click(edge, 2);
    assert_eq!(look.tabs()[1], name);

    // Back in the folder, nothing slides in because of the click before.
    look.keys("ctrl-tab");
    look.pass(1000);
    assert!(!look.shows(PREVIEW));
}

#[gpui_kit::test]
async fn a_second_click_on_another_file_opens_nothing(cx: &mut TestAppContext) {
    let tree = many();
    let mut look = Look::at(&tree, "40 items", cx).await;
    look.keys("alt-2");
    let (name, edge) = at_the_edge(&mut look);
    look.click(edge, 1);
    look.pass(600);
    assert!(look.shows(PREVIEW));
    assert_ne!(look.center(&name), edge, "the files made room");
    // The system still counts it as a second one, whatever lies there now.
    look.click(edge, 2);
    assert_eq!(look.tabs().len(), 1);
}

#[gpui_kit::test]
async fn it_follows_what_is_chosen(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/a = 1", "song.zip = PK", "text = hello"]);
    let mut look = Look::at(&tree, "3 items", cx).await;
    look.pass(1000);
    assert!(!look.shows(PREVIEW), "nothing was chosen yet");
    look.keys("down");
    look.pass(100);
    assert!(look.shows(PREVIEW));
    look.wait_until_shows("What is in the folder");
    look.keys("end");
    look.wait_until_shows("Beginning of the text");
    look.keys("up");
    look.wait_until_shows("Icon of the file");
    look.keys(main_key!("a"));
    look.pass(100);
    assert!(look.shows("Permissions") && !look.shows("Details"));
    // Without a choice it is about the folder on screen, and it stays.
    look.keys("escape");
    look.wait_until_shows("What is in the folder");
}

#[gpui_kit::test]
async fn while_an_arrow_is_held_only_the_last_file_is_read(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.zip = PK", "b.zip = PK", "c = hello", "d.zip = PK"]);
    let mut look = Look::at(&tree, "4 items", cx).await;
    look.keys("home");
    look.pass(100);
    look.wait_until_shows("Icon of the file");
    for key in ["down", "down", "down", "up", "down"] {
        look.keys(key);
        look.pass(60);
        assert!(!look.shows("Beginning of the text"));
    }
    look.keys("up");
    look.wait_until_shows("Beginning of the text");
}

#[gpui_kit::test]
async fn it_is_switched_for_every_folder(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 1"]);
    let mut look = Look::at(&tree, "2 items", cx).await;
    // It was on, but nobody saw it yet. So the first press shows it.
    look.keys("alt-p");
    assert!(look.shows(PREVIEW));
    look.keys(main_key!("t"));
    wait_for_status(&look.shell, "2 items", look.cx);
    look.draw();
    assert!(!look.shows(PREVIEW), "nothing was chosen in this tab");
    look.keys("down");
    look.pass(100);
    assert!(look.shows(PREVIEW));
    look.keys("alt-p");
    assert!(!look.shows(PREVIEW));
    look.keys("ctrl-tab");
    assert!(!look.shows(PREVIEW));
    // Now a choice is only a choice.
    look.keys("down");
    look.pass(1000);
    assert!(!look.shows(PREVIEW));
    let shell = look.shell.clone();
    let panel =
        |cx: &mut TestAppContext| cx.update(|cx| shell.read(cx).memory.read(cx).preview().panel);
    assert!(!panel(look.cx).is_open());
    look.keys("alt-p");
    assert!(look.shows(PREVIEW));
    assert!(panel(look.cx).is_open());
}

#[gpui_kit::test]
async fn it_comes_back_with_what_was_chosen_meanwhile(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.zip = PK", "text = hello"]);
    let mut look = Look::at(&tree, "2 items", cx).await;
    look.keys("home");
    look.pass(100);
    look.wait_until_shows("Icon of the file");
    look.keys("alt-p");
    look.pass(1000);
    look.keys("down");
    look.pass(1000);
    look.keys("alt-p");
    look.wait_until_shows("Beginning of the text");
}

#[gpui_kit::test]
async fn it_stays_away_where_the_files_need_the_room(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 1"]);
    let mut look = Look::at(&tree, "2 items", cx).await;
    look.cx
        .simulate_window_resize(look.window, size(px(1200.0), px(700.0)));
    look.keys("down");
    look.pass(100);
    assert!(look.shows(PREVIEW));
    for side in [Side::Right, Side::Right] {
        let shell = look.shell.clone();
        let split = look.cx.update_window(look.window, |_, window, cx| {
            shell.update(cx, |shell, cx| {
                shell.with_files(window, cx, |files, window, cx| {
                    files.split(side, window, cx);
                });
            });
        });
        split.unwrap();
    }
    look.pass(1000);
    assert!(!look.shows(PREVIEW));
    look.keys(main_key!("w"));
    look.pass(1000);
    look.keys(main_key!("w"));
    look.pass(1000);
    assert!(look.shows(PREVIEW), "there is room again");
}
