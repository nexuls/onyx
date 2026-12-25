//! Tests of the rubber band, drawn with a simulated mouse.

use gpui_kit::{MouseMoveEvent, Point, TestAppContext, point};

use super::*;

impl Screen<'_> {
    fn send(&mut self, event: impl gpui_kit::InputEvent) {
        let event = event.to_platform_input();
        let sent = self.cx.update_window(self.window, |_, window, cx| {
            window.dispatch_event(event, cx);
        });
        sent.unwrap();
        self.cx.run_until_parked();
    }

    /// Presses at a point and moves in steps, as a real hand does.
    pub(super) fn pull(&mut self, from: Point<Pixels>, to: Point<Pixels>, modifiers: Modifiers) {
        self.send(MouseDownEvent {
            button: MouseButton::Left,
            position: from,
            modifiers,
            click_count: 1,
            first_mouse: false,
        });
        for step in 1..=4_u8 {
            let position = from + (to - from) * (f32::from(step) / 4.0);
            self.send(MouseMoveEvent {
                position,
                pressed_button: Some(MouseButton::Left),
                modifiers,
            });
        }
    }

    pub(super) fn release(&mut self, position: Point<Pixels>, modifiers: Modifiers) {
        self.send(MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count: 1,
        });
    }

    pub(super) fn center(&mut self, label: &'static str) -> Point<Pixels> {
        let found = self.cx.update_window(self.window, |_, window, _| {
            window.find_by_label(label).bounds().center()
        });
        found.unwrap()
    }

    fn chosen(&mut self) -> Vec<String> {
        self.read(|view| {
            let rows = view.rows().unwrap().iter();
            let chosen = rows.filter(|row| view.selection.contains(&row.name));
            chosen.map(|row| row.name.display().to_string()).collect()
        })
    }
}

#[gpui_kit::test]
async fn a_band_selects_what_it_touches(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 1", "c = 1", "d = 1", "e = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["a", "b", "c", "d", "e"]);
    let none = Modifiers::none();
    let (a, b, d) = (screen.center("a"), screen.center("b"), screen.center("d"));

    // From one entry to another, and a little back again.
    screen.pull(b, d, none);
    assert_eq!(screen.chosen(), ["b", "c", "d"]);
    let middle = screen.center("c");
    screen.send(MouseMoveEvent {
        position: middle,
        pressed_button: Some(MouseButton::Left),
        modifiers: none,
    });
    screen.release(middle, none);
    assert_eq!(screen.chosen(), ["b", "c"]);

    // From the empty space upwards, adding.
    let last = screen.center("e");
    let below = point(d.x, last.y + px(60.0));
    screen.pull(below, last, Modifiers::shift());
    screen.release(below, Modifiers::shift());
    assert_eq!(screen.chosen(), ["b", "c", "e"]);

    // Inverting.
    let toggle = screen.cx.update(|cx| Modifiers::secondary_key(cx));
    screen.pull(a, b, toggle);
    screen.release(b, toggle);
    assert_eq!(screen.chosen(), ["a", "c", "e"]);

    // A chosen entry is carried instead, and bringing it back is not a click.
    screen.pull(a, a + point(px(40.0), px(0.0)), Modifiers::shift());
    screen.release(a, Modifiers::shift());
    assert_eq!(screen.chosen(), ["a", "c", "e"]);

    // A press beside everything selects nothing.
    screen.pull(below, below, none);
    screen.release(below, none);
    assert_eq!(screen.chosen(), Vec::<String>::new());
    assert!(screen.read(|view| view.band.is_none()));
}

#[gpui_kit::test]
async fn a_trembling_hand_still_clicks(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["a", "b"]);
    let start = screen.center("b");
    let end = start + point(px(4.0), px(0.0));
    screen.pull(start, end, Modifiers::none());
    assert_eq!(screen.chosen(), Vec::<String>::new());
    screen.release(end, Modifiers::none());
    assert_eq!(screen.chosen(), ["b"]);
}

#[gpui_kit::test]
async fn a_band_in_a_grid_is_a_box(cx: &mut TestAppContext) {
    let files: Vec<_> = (10..60).map(|number| format!("{number} = x")).collect();
    let files: Vec<_> = files.iter().map(String::as_str).collect();
    let tree = Tree::new(&files);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait("the files", |view| names(view).len() == 50);
    screen.keys("alt-2");
    let columns = screen.read(BrowseView::columns);
    let start = screen.center("11");
    let size = {
        let next = screen.center("12");
        next.x - start.x
    };
    let line = screen
        .cx
        .update(|cx| screen.view.read(cx).arrangement.line_height(cx));
    let end = start + point(size, line);
    screen.pull(start, end, Modifiers::none());
    screen.release(end, Modifiers::none());
    let below = 11 + columns;
    let wanted = [11, 12, below, below + 1].map(|number| number.to_string());
    assert_eq!(screen.chosen(), wanted);
}

#[gpui_kit::test]
async fn the_page_scrolls_while_the_band_is_held_at_its_end(cx: &mut TestAppContext) {
    let files: Vec<_> = (100..300).map(|number| format!("{number} = x")).collect();
    let files: Vec<_> = files.iter().map(String::as_str).collect();
    let tree = Tree::new(&files);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait("the files", |view| names(view).len() == 200);
    let start = screen.center("102");
    let end = screen.read(|view| view.list_area().bottom_right());
    let end = point(start.x, end.y + px(200.0));
    screen.pull(start, end, Modifiers::none());
    let started = Instant::now();
    while screen.chosen().len() < 198 {
        assert!(started.elapsed() < Duration::from_secs(10), "it stopped");
        std::thread::sleep(Duration::from_millis(4));
        let window = screen.window;
        let frame = screen.cx.update_window(window, |_, window, cx| {
            window.simulate_next_frame(cx);
        });
        frame.unwrap();
    }
    screen.release(end, Modifiers::none());
    assert_eq!(screen.read(cursor).as_deref(), Some("299"));
}

#[gpui_kit::test]
async fn the_page_scrolls_below_carried_files_as_well(cx: &mut TestAppContext) {
    let files: Vec<_> = (100..200).map(|number| format!("{number} = x")).collect();
    let files: Vec<_> = files.iter().map(String::as_str).collect();
    let tree = Tree::new(&files);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait("the files", |view| names(view).len() == 100);
    screen.keys("home");
    let start = screen.center("100");
    let end = screen.read(|view| view.list_area().bottom_right());
    let end = point(start.x, end.y - px(4.0));
    screen.pull(start, end, Modifiers::none());
    let scrolled =
        |screen: &mut Screen| screen.read(|view| -view.scroll.0.borrow().base_handle.offset().y);
    assert_eq!(scrolled(&mut screen), px(0.0));
    let started = Instant::now();
    while scrolled(&mut screen) < px(100.0) {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "it stands still"
        );
        std::thread::sleep(Duration::from_millis(4));
        let window = screen.window;
        let frame = screen.cx.update_window(window, |_, window, cx| {
            window.simulate_next_frame(cx);
        });
        frame.unwrap();
    }
    // It carried the file, and drew no band.
    assert_eq!(screen.chosen(), ["100"]);
}
