//! Tests of the tree with simulated keys, on temporary folders.

use std::cell::RefCell;
use std::slice;
use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext,
    VisualTestContext, WindowOptions,
};
use onyx_core::{Mark, MarkedPaths, Marks};
use onyx_geode::HiddenNames;
use onyx_testkit::Tree as Disk;
use onyx_ui::change_settings;

use super::*;

struct Setup {
    disk: Disk,
    window: AnyWindowHandle,
    view: Entity<TreeView>,
    events: Rc<RefCell<Vec<TreeEvent>>>,
}

impl Setup {
    async fn new(files: &[&str], cx: &mut TestAppContext) -> Self {
        let disk = Disk::new(files);
        let root = disk.path();
        // Folders are read and watched by a thread.
        cx.executor().allow_parking();
        let opening = cx.update(|cx| {
            gpui_kit::init(cx);
            onyx_ui::init(cx);
            crate::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                let view = cx.new(|cx| TreeView::new(root, [], window, cx));
                window.focus(&view.focus_handle(cx), cx);
                window.activate_window();
                view
            })
        });
        let (window, view) = opening.await.unwrap();
        let events = Rc::new(RefCell::new(Vec::new()));
        let seen = Rc::clone(&events);
        cx.update(|cx| {
            cx.subscribe(&view, move |_, event: &TreeEvent, _| {
                if *event != TreeEvent::FoldsChanged {
                    seen.borrow_mut().push(event.clone());
                }
            })
            .detach();
        });
        Self {
            disk,
            window,
            view,
            events,
        }
    }

    /// Waits until the tree shows these names.
    #[track_caller]
    fn expect(&self, wanted: &[&str], cx: &mut TestAppContext) {
        let start = Instant::now();
        loop {
            cx.run_until_parked();
            let names: Vec<_> = cx.update(|cx| {
                let lines = self.view.read(cx).tree.lines().iter();
                lines
                    .map(|line| line.entry.name.display().to_string())
                    .collect()
            });
            if names == wanted {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "{names:?}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn keys(&self, keys: &str, cx: &mut TestAppContext) {
        cx.simulate_keystrokes(self.window, keys);
        cx.run_until_parked();
    }

    fn path(&self, name: &str) -> AbsPath {
        AbsPath::parse(self.disk.at(name)).unwrap()
    }

    fn chosen(&self, cx: &mut TestAppContext) -> Option<AbsPath> {
        cx.update(|cx| self.view.read(cx).chosen.clone())
    }
}

#[gpui_kit::test]
async fn the_tree_works_with_keys_alone(cx: &mut TestAppContext) {
    let setup = Setup::new(&["docs/", "docs/a", "docs/b", "x"], cx).await;
    setup.expect(&["docs", "x"], cx);
    setup.keys("down right", cx);
    setup.expect(&["docs", "a", "b", "x"], cx);
    setup.keys("right down", cx);
    assert_eq!(setup.chosen(cx), Some(setup.path("docs/b")));
    setup.keys("enter", cx);
    let opened = TreeEvent::FileOpened(setup.path("docs/b"));
    assert_eq!(setup.events.take(), [opened]);
    // Space only looks, and so does one click. The second one opens.
    setup.keys("space", cx);
    let peeked = TreeEvent::FilePeeked(setup.path("docs/b"));
    assert_eq!(setup.events.take(), slice::from_ref(&peeked));
    let mut mouse = VisualTestContext::from_window(setup.window, cx);
    let place = mouse.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.find_by_label("b").bounds().center()
    });
    for count in [1, 2] {
        let (position, modifiers) = (place, Modifiers::default());
        mouse.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count: count,
            first_mouse: false,
        });
        mouse.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count: count,
        });
    }
    let opened = TreeEvent::FileOpened(setup.path("docs/b"));
    assert_eq!(setup.events.take(), [peeked, opened]);
    setup.keys("left", cx);
    assert_eq!(setup.chosen(cx), Some(setup.path("docs")));
    setup.keys("left", cx);
    setup.expect(&["docs", "x"], cx);
    setup.keys("end escape", cx);
    assert_eq!(setup.chosen(cx), Some(setup.path("x")));
    assert_eq!(setup.events.take(), [TreeEvent::Left]);
}

#[gpui_kit::test]
async fn the_file_on_screen_is_revealed_once(cx: &mut TestAppContext) {
    let setup = Setup::new(&["src/", "src/ui/", "src/ui/a", "x"], cx).await;
    setup.expect(&["src", "x"], cx);
    let file = Some(setup.path("src/ui/a"));
    let set = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let file = file.clone();
            setup.view.update(cx, |view, cx| view.set_current(file, cx));
        });
    };
    set(cx);
    setup.expect(&["src", "ui", "a", "x"], cx);
    // The user may fold it away again.
    let left = if cfg!(target_os = "macos") {
        "cmd-left"
    } else {
        "ctrl-left"
    };
    setup.keys(left, cx);
    set(cx);
    setup.expect(&["src", "x"], cx);
    assert_eq!(cx.update(|cx| setup.view.read(cx).chosen()), None);
}

#[gpui_kit::test]
async fn something_new_is_named_when_it_appears(cx: &mut TestAppContext) {
    let setup = Setup::new(&["docs/", "docs/a.txt"], cx).await;
    setup.expect(&["docs"], cx);
    let new = setup.path("docs/New file");
    cx.update(|cx| {
        let new = new.clone();
        setup.view.update(cx, |view, cx| view.choose(new, true, cx));
    });
    setup.disk.write("docs/New file", "");
    setup.expect(&["docs", "a.txt", "New file"], cx);
    assert!(cx.update(|cx| setup.view.read(cx).is_naming()));
    // A name that is taken is not accepted, and Enter opens nothing.
    cx.simulate_input(setup.window, "a.txt");
    setup.keys("enter", cx);
    assert!(cx.update(|cx| setup.view.read(cx).is_naming()));
    cx.simulate_input(setup.window, "x");
    setup.keys("enter", cx);
    let events = setup.events.take();
    let [TreeEvent::RenameWanted { item, name }] = &events[..] else {
        panic!("{events:?}");
    };
    assert_eq!(
        (item, name.as_entry_name().display().to_string().as_str()),
        (&new, "a.txtx")
    );
    setup.keys("f2 escape", cx);
    assert!(!cx.update(|cx| setup.view.read(cx).is_naming()));
    assert_eq!(setup.events.take(), []);
}

#[gpui_kit::test]
async fn marks_are_told(cx: &mut TestAppContext) {
    let setup = Setup::new(&["docs/", "docs/a", "x"], cx).await;
    setup.expect(&["docs", "x"], cx);
    let changes = [(std::path::Path::new("docs/a"), Some(Mark::Changed))];
    let paths = MarkedPaths::new(changes).into();
    let marks = Marks::new(paths, setup.disk.path(), "".into());
    cx.update(|cx| {
        setup
            .view
            .update(cx, |view, cx| view.set_marks(Some(marks), true, cx));
    });
    setup.keys("down right", cx);
    setup.expect(&["docs", "a", "x"], cx);
    let told = cx.update_window(setup.window, |_, window, _| {
        ["docs", "a", "x"].map(|name| {
            let line = window.find_by_label(name);
            line.description().map(str::to_owned)
        })
    });
    let words = told.unwrap();
    let words = words.each_ref().map(Option::as_deref);
    assert_eq!(words, [Some("contains changes"), Some("changed"), None]);
}

#[gpui_kit::test]
async fn hidden_names_follow_the_settings(cx: &mut TestAppContext) {
    let setup = Setup::new(&[".git/", "node_modules/", "x"], cx).await;
    setup.expect(&[".git", "node_modules", "x"], cx);
    let hide = |names: &str, cx: &mut TestAppContext| {
        let hidden = HiddenNames::parse(names);
        cx.update(|cx| change_settings(cx, |all: &mut Settings| all.hidden = hidden));
    };
    hide(".git, node_modules", cx);
    setup.expect(&["x"], cx);
    hide("", cx);
    setup.expect(&[".git", "node_modules", "x"], cx);
}

#[gpui_kit::test]
async fn what_is_ignored_is_known_without_letters(cx: &mut TestAppContext) {
    let setup = Setup::new(&[".env", "target/", "x"], cx).await;
    setup.expect(&["target", ".env", "x"], cx);
    let path = |name| std::path::Path::new(name);
    let paths = MarkedPaths::new([(path("x"), Some(Mark::Changed))]).ignoring([path("target")]);
    let marks = Marks::new(paths.into(), setup.disk.path(), "".into());
    setup.view.update(cx, |view, cx| {
        view.set_marks(Some(marks), false, cx);
        let lines = view.tree.lines().iter();
        let told: Vec<_> = lines
            .map(|line| (view.is_ignored(&line.path), view.mark(&line.path)))
            .collect();
        // A name that starts with a dot is not enough.
        assert_eq!(told, [(true, None), (false, None), (false, None)]);
    });
}
