//! Tests of the keys, and of choosing lines.

use gpui_kit::{Pixels, Point, point, px};
use onyx_git::Area;

use super::*;

impl Setup {
    /// Where the keys are, as the name of a file and the first line below its heading.
    fn here(&self, cx: &mut TestAppContext) -> (String, Pixels) {
        let heights = cx.update(|cx| Heights::new(cx));
        self.view.read_with(cx, |view, _| {
            let State::Ready(page) = &view.state else {
                panic!("no page");
            };
            let file = view.position(page, &heights).unwrap().file;
            let name = page.files[file].file.path.as_path().display().to_string();
            (name, -view.scroll.offset().y - page.top(file, &heights))
        })
    }

    fn press(&self, keys: &str, cx: &mut TestAppContext) -> (String, Pixels) {
        cx.simulate_keystrokes(self.window, keys);
        self.draw(cx);
        self.here(cx)
    }

    fn focus(&self, cx: &mut TestAppContext) {
        cx.update_window(self.window, |_, window, cx| {
            window.focus(&self.view.focus_handle(cx), cx);
        })
        .unwrap();
        self.draw(cx);
    }
}

#[gpui_kit::test]
async fn keys_go_from_file_to_file_and_from_change_to_change(cx: &mut TestAppContext) {
    let setup = Setup::new(cx).await;
    setup.focus(cx);
    let name = |place: (String, Pixels)| place.0;
    let zero = Pixels::ZERO;
    assert_eq!(setup.press("alt-down", cx), ("b.rs".into(), zero));
    // The second change of the file, then the next file.
    let (file, into) = setup.press("f7", cx);
    assert!(file == "b.rs" && into > px(500.0), "{file} {into:?}");
    assert_eq!(setup.press("alt-up", cx), ("b.rs".into(), zero));
    setup.press("f7", cx);
    assert_eq!(name(setup.press("f7", cx)), "c.rs");
    assert_eq!(name(setup.press("shift-f7", cx)), "b.rs");

    // The last files are too small to come to the top, and are reached all the same.
    setup.view.update(cx, |view, cx| {
        for file in 0..3 {
            view.toggle(file, cx);
        }
    });
    setup.press("home", cx);
    assert_eq!(name(setup.press("alt-down", cx)), "b.rs");
    assert_eq!(name(setup.press("alt-down", cx)), "c.rs");
    setup.press("space", cx);
    let folded: Vec<_> = setup.page(cx, |page| {
        page.files.iter().map(|file| file.folded).collect()
    });
    assert_eq!(folded, vec![true, true, false]);
}

#[gpui_kit::test]
async fn one_file_is_shown_beside_a_list(cx: &mut TestAppContext) {
    let setup = Setup::arranged(Arrangement::Beside, cx).await;
    setup.focus(cx);
    let shown = |cx: &TestAppContext| {
        let file = setup.view.read_with(cx, |view, _| view.file_on_screen());
        file.unwrap().1.as_path().display().to_string()
    };
    assert_eq!(shown(cx), "a.rs");
    setup.press("f7 f7", cx);
    assert_eq!(shown(cx), "b.rs");
    let path = RepoPath::parse("c.rs").unwrap();
    let file = (Area::Files, path);
    setup.view.update(cx, |view, cx| view.show_file(&file, cx));
    setup.draw(cx);
    assert_eq!(shown(cx), "c.rs");
    // It stays while others come and go.
    setup.repo.write("0.rs", "new\n");
    setup.open(cx);
    assert_eq!(shown(cx), "c.rs");
    setup.repo.git(&["add", "--all"]);
    setup.open(cx);
    assert_eq!(shown(cx), "c.rs");
}

#[gpui_kit::test]
async fn chosen_lines_are_copied_as_they_are_in_the_file(cx: &mut TestAppContext) {
    let setup = Setup::new(cx).await;
    setup.repo.write("0", "zero\n");
    setup.repo.commit("Second");
    setup.repo.write("0", "\tone\ntwo\n");
    setup.open(cx);
    let heights = cx.update(|cx| Heights::new(cx));
    let row = |row: u8, x: f32| -> Point<Pixels> {
        let rows = f32::from(row) + 0.5;
        point(px(x), heights.heading + heights.row * rows)
    };
    let copied = |from, to, cx: &mut TestAppContext| {
        let mut mouse = VisualTestContext::from_window(setup.window, cx);
        let button = gpui_kit::MouseButton::Left;
        mouse.simulate_mouse_down(from, button, Modifiers::default());
        mouse.simulate_mouse_move(to, button, Modifiers::default());
        mouse.simulate_mouse_up(to, button, Modifiers::default());
        mouse.simulate_keystrokes(onyx_ui::main_key!("c"));
        let copy = mouse.read_from_clipboard();
        copy.and_then(|copy| copy.text()).unwrap()
    };
    // Upwards, to the same end.
    assert_eq!(copied(row(2, 300.0), row(1, 200.0), cx), "\tone\ntwo");
    // One line comes along, and another one goes.
    let press = |at, cx: &mut TestAppContext| {
        let more = cx.update(|cx| Modifiers::secondary_key(cx));
        let mut mouse = VisualTestContext::from_window(setup.window, cx);
        mouse.simulate_click(at, more);
        let text = setup.view.read_with(cx, |view, _| view.chosen_text());
        text.unwrap()
    };
    assert_eq!(press(row(0, 300.0), cx), "zero\n\tone\ntwo");
    assert_eq!(press(row(1, 300.0), cx), "zero\ntwo");
    let two = |view: &mut DiffView, cx: &mut Context<DiffView>| {
        view.set_columns(Columns::Two, cx);
    };
    setup.view.update(cx, two);
    setup.draw(cx);
    let right = setup
        .view
        .read_with(cx, |view, _| view.bounds.unwrap().size.width)
        * 0.75;
    assert_eq!(copied(row(0, 100.0), row(1, 100.0), cx), "zero");
    assert_eq!(
        copied(row(0, right.into()), row(1, 100.0), cx),
        "\tone\ntwo"
    );
    assert_eq!(press(row(0, 100.0), cx), "zero\n\tone\ntwo");
}

#[gpui_kit::test]
async fn lines_are_chosen_with_the_keys(cx: &mut TestAppContext) {
    let setup = Setup::new(cx).await;
    setup.focus(cx);
    let chosen = |keys, cx: &mut TestAppContext| {
        setup.press(keys, cx);
        setup.view.read_with(cx, |view, _| view.chosen_text())
    };
    setup.press("alt-down f7", cx);
    // From the first change of the hunk on, which is not its first line.
    let old = "let old_90 = 1;".to_owned();
    assert_eq!(chosen("shift-down", cx), Some(old.clone()));
    let both = format!("{old}\nlet new_90 = 1;");
    assert_eq!(chosen("shift-down", cx), Some(both));
    assert_eq!(chosen("shift-up", cx), Some(old));
    assert_eq!(chosen("escape", cx), None);
}
