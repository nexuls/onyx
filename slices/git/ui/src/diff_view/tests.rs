//! Tests of the view with real diffs, simulated clicks and a turning wheel.

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AnyWindowHandle, Entity, Modifiers, Role, TestAppContext, VisualTestContext, Window,
    WindowOptions,
};
use onyx_git::{Columns, Comparison, DiffOf, Git, Look};
use onyx_testkit::Repo;
use onyx_ui::change_settings;
use std::sync::Arc;

use super::file::{Body, LARGE};
use super::metrics::Heights;
use super::place::Place;
use super::*;

mod keys;
mod places;

pub(super) struct Setup {
    pub(super) repo: Repo,
    pub(super) window: AnyWindowHandle,
    pub(super) view: Entity<DiffView>,
}

impl Setup {
    /// A repository with three files, each of which has changed in its lines 1 and 90.
    async fn new(cx: &mut TestAppContext) -> Self {
        Self::arranged(Arrangement::Below, cx).await
    }

    pub(super) async fn arranged(arrangement: Arrangement, cx: &mut TestAppContext) -> Self {
        let repo = Repo::new();
        for name in ["a.rs", "b.rs", "c.rs"] {
            repo.write(name, &code("old"));
        }
        repo.commit("First");
        for name in ["a.rs", "b.rs", "c.rs"] {
            repo.write(name, &code("new"));
        }
        cx.executor().allow_parking();
        let opening = cx.update(|cx| {
            gpui_kit::init(cx);
            onyx_ui::init(cx);
            crate::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|cx| DiffView::new(arrangement, cx))
            })
        });
        let (window, view) = opening.await.unwrap();
        let setup = Self { repo, window, view };
        setup.open(cx);
        setup
    }

    /// Changes how diffs look. Tells whether the text can stay as it is.
    pub(super) fn look(&self, cx: &mut TestAppContext, change: impl FnOnce(&mut Looks)) -> bool {
        cx.update(|cx| change_settings(cx, change));
        let same = self.view.update(cx, DiffView::follow_looks);
        self.draw(cx);
        self.draw(cx);
        same
    }

    /// Reads the changes, and waits until they are on screen.
    pub(super) fn open(&self, cx: &mut TestAppContext) {
        let git = Git::find().unwrap();
        let git = git.with_users_settings(self.repo.settings());
        let (sender, found) = std::sync::mpsc::channel();
        let find_git = Arc::new(move || Some(git.clone()));
        let _look = Look::start(self.repo.path(), find_git, move |found| {
            sender.send(found).unwrap();
        });
        let (repository, _) = found.recv().unwrap().unwrap();
        let (sender, answer) = std::sync::mpsc::channel();
        let _comparison = Comparison::start(repository, DiffOf::Current, move |compared| {
            sender.send(compared).unwrap();
        });
        let compared = answer.recv().unwrap().unwrap().unwrap();
        self.view
            .update(cx, |view, cx| view.show(compared.diff, cx));
        while !self.view.read_with(cx, |view, _| view.is_settled()) {
            cx.run_until_parked();
            std::thread::yield_now();
        }
        self.draw(cx);
    }

    pub(super) fn draw(&self, cx: &mut TestAppContext) {
        cx.run_until_parked();
        let draw = |_, window: &mut Window, cx: &mut App| window.draw(cx).clear(cx);
        cx.update_window(self.window, draw).unwrap();
        cx.run_until_parked();
    }

    pub(super) fn page<T>(&self, cx: &TestAppContext, read: impl FnOnce(&Page) -> T) -> T {
        self.view.read_with(cx, |view, _| {
            let State::Ready(page) = &view.state else {
                panic!("no page");
            };
            read(page)
        })
    }

    fn scroll_to(&self, top: f32, cx: &mut TestAppContext) {
        self.view.update(cx, |view, cx| {
            view.scroll_to(gpui_kit::px(top));
            cx.notify();
        });
        self.draw(cx);
    }

    /// Clicks on the first button whose label begins like this.
    fn click(&self, label: &str, cx: &mut TestAppContext) {
        let mut mouse = VisualTestContext::from_window(self.window, cx);
        let place = mouse.update(|window, cx| {
            window.draw(cx).clear(cx);
            let buttons = window.find_all_by_role(Role::Button);
            let mut labels = buttons.iter().filter(|button| {
                let found = button.label();
                found.is_some_and(|found| found.starts_with(label))
            });
            labels.next().unwrap().bounds().center()
        });
        mouse.simulate_click(place, Modifiers::default());
        mouse.run_until_parked();
    }

    /// What is at the top of the view.
    fn place(&self, cx: &mut TestAppContext) -> Option<Place> {
        let heights = cx.update(|cx| Heights::new(cx));
        let top = -self.view.read_with(cx, |view, _| view.scroll.offset().y);
        self.page(cx, |page| page.place_at(top, &heights))
    }
}

fn code(word: &str) -> String {
    let line = |number: u8| match number {
        1..40 | 90 => format!("let {word}_{number} = 1;\n"),
        _ => format!("// {number}\n"),
    };
    (1..100).map(line).collect::<Vec<_>>().concat()
}

#[gpui_kit::test]
async fn a_click_on_a_heading_folds_the_file(cx: &mut TestAppContext) {
    let setup = Setup::new(cx).await;
    let folded = |cx: &TestAppContext| {
        setup.page(cx, |page| {
            page.files
                .iter()
                .map(|file| file.folded)
                .collect::<Vec<_>>()
        })
    };
    // Far into the second file, whose heading is still in view.
    let heights = cx.update(|cx| Heights::new(cx));
    let second = setup.page(cx, |page| page.top(1, &heights));
    setup.scroll_to(f32::from(second) + 300.0, cx);
    setup.click("b.rs", cx);
    assert_eq!(folded(cx), [false, true, false]);
    // It stays under the pointer.
    let top = setup.view.read_with(cx, |view, _| view.scroll.offset().y);
    assert_eq!(top, -second);
}

#[gpui_kit::test]
async fn the_line_at_the_top_stays_there(cx: &mut TestAppContext) {
    let setup = Setup::new(cx).await;
    // Among the added lines of the second file.
    let heights = cx.update(|cx| Heights::new(cx));
    let second = setup.page(cx, |page| page.top(1, &heights));
    setup.scroll_to(f32::from(second) + 1_000.0, cx);
    let before = setup.place(cx);
    assert!(before.is_some());
    for columns in [Columns::Two, Columns::One] {
        setup.look(cx, |looks| looks.columns = columns);
        assert_eq!(setup.place(cx), before, "{columns:?}");
    }
    // The file above has no changes any more.
    setup.repo.write("a.rs", &code("old"));
    setup.open(cx);
    assert_eq!(setup.page(cx, |page| page.files.len()), 2);
    assert_eq!(setup.place(cx), before);
}

#[gpui_kit::test]
async fn long_lines_are_broken_if_wanted(cx: &mut TestAppContext) {
    let setup = Setup::new(cx).await;
    let long = "word ".repeat(200);
    setup.repo.write("a.rs", &code(&long));
    setup.open(cx);
    let rows =
        |cx: &TestAppContext| setup.page(cx, |page| page.files[0].lines().unwrap().rows.len());
    let before = rows(cx);
    assert!(setup.look(cx, |looks| looks.wraps = true));
    let broken = rows(cx);
    assert!(broken > before, "{before} rows became {broken}");
    // Each piece belongs to the whole line.
    let of_line = setup.page(cx, |page| {
        let lines = page.files[0].lines().unwrap();
        let row = (0..broken).find(|row| lines.piece(*row) == 1).unwrap();
        lines.rows_of_line(row)
    });
    assert!(of_line.len() > 1, "{of_line:?}");
    setup.look(cx, |looks| looks.wraps = false);
    assert_eq!(rows(cx), before);
}

#[gpui_kit::test]
async fn tabs_are_as_wide_as_the_user_wants(cx: &mut TestAppContext) {
    let setup = Setup::new(cx).await;
    setup.repo.write("a.rs", "\tone\n");
    setup.open(cx);
    let width =
        |cx: &TestAppContext| setup.page(cx, |page| page.files[0].lines().unwrap().sheet.tab);
    assert_eq!(width(cx), 4);
    // The text has to be prepared again.
    assert!(!setup.look(cx, |looks| looks.tab = Within::nearest(8)));
    setup.open(cx);
    assert_eq!(width(cx), 8);
}

#[gpui_kit::test]
async fn a_newer_diff_keeps_what_is_known(cx: &mut TestAppContext) {
    let setup = Setup::new(cx).await;
    setup.view.update(cx, |view, cx| view.toggle(2, cx));
    let sheets = |cx: &TestAppContext| setup.page(cx, Page::sheets);
    let before = sheets(cx);
    setup.repo.write("b.rs", &code("newer"));
    setup.open(cx);
    let after = sheets(cx);
    let same = |file: usize| Arc::ptr_eq(&before[file].1, &after[file].1);
    assert_eq!([same(0), same(1), same(2)], [true, false, true]);
    assert!(setup.page(cx, |page| page.files[2].folded));
}

#[gpui_kit::test]
async fn a_very_large_file_waits_for_the_user(cx: &mut TestAppContext) {
    let setup = Setup::new(cx).await;
    setup.repo.write("a.rs", &"x\n".repeat(LARGE + 1));
    setup.open(cx);
    let is_large = |page: &Page| matches!(page.files[0].body, Body::Large(_));
    assert!(setup.page(cx, is_large));
    setup.click("Show it", cx);
    while setup.page(cx, is_large) {
        cx.run_until_parked();
        std::thread::yield_now();
    }
    let rows = setup.page(cx, |page| {
        page.files[0].lines().map(|lines| lines.rows.len())
    });
    assert!(rows > Some(LARGE));
}

#[gpui_kit::test]
async fn colours_come_for_what_is_in_sight(cx: &mut TestAppContext) {
    let setup = Setup::new(cx).await;
    let colored = |file: usize| {
        move |page: &Page| match &page.files[file].body {
            Body::Lines(lines) => lines.colors.len() == lines.sheet.lines.len(),
            Body::Note | Body::Large(_) => false,
        }
    };
    while !setup.page(cx, colored(0)) {
        cx.run_until_parked();
        std::thread::yield_now();
    }
    assert!(!setup.page(cx, colored(2)));
}
