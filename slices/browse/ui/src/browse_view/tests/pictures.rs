//! Pictures are asked for only while their files are in sight.

use std::cell::{Cell, RefCell};
use std::future::pending;

use onyx_browse::Layout;
use onyx_testkit::Tree;

use super::*;
use crate::{PictureFound, PictureWanted, Pictures};

/// Counts pictures that somebody waits for.
struct Waiting(Rc<Cell<usize>>);

impl Drop for Waiting {
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}

#[derive(Default)]
struct Asked {
    all: Rc<RefCell<Vec<PictureWanted>>>,
    waiting: Rc<Cell<usize>>,
}

impl Asked {
    /// Pictures that never come.
    fn source(&self) -> Pictures {
        let (all, waiting) = (Rc::clone(&self.all), Rc::clone(&self.waiting));
        Rc::new(move |wanted, cx| {
            all.borrow_mut().push(wanted);
            waiting.set(waiting.get() + 1);
            let waits = Waiting(Rc::clone(&waiting));
            PictureFound::Coming(cx.spawn(async move |_| {
                let _waits = waits;
                pending::<()>().await;
            }))
        })
    }

    fn names(&self) -> Vec<String> {
        let all = self.all.borrow();
        let names = all.iter().filter_map(|wanted| wanted.path.name());
        names.map(|name| name.display().to_string()).collect()
    }
}

#[gpui_kit::test]
async fn pictures_that_scroll_away_are_given_up(cx: &mut TestAppContext) {
    let names: Vec<_> = (100..900)
        .map(|number| format!("in/{number}.png"))
        .collect();
    let mut names: Vec<_> = names.iter().map(String::as_str).collect();
    names.extend(["in/000.rs", "in/001.pdf", "in/002.apk", "in/folder.png/"]);
    let tree = Tree::new(&names);
    // The folder around it has nothing else in it either.
    let folder = AbsPath::parse(tree.at("in")).unwrap();
    let mut screen = Screen::open(folder, cx).await;
    let asked = Asked::default();
    let view = screen.view.clone();
    screen.cx.update(|cx| {
        view.update(cx, |view, cx| {
            let settings = ViewSettings {
                layout: Layout::Grid,
                ..view.settings()
            };
            view.show_as(settings, cx);
            view.set_pictures(Some(asked.source()), cx);
        });
    });
    screen.wait("the folder", BrowseView::is_settled);
    let first = asked.names();
    assert!(
        ["001.pdf", "002.apk", "100.png"]
            .iter()
            .all(|it| first.contains(&(*it).to_owned()))
    );
    assert!(!first.contains(&"000.rs".to_owned()) && !first.contains(&"folder.png".to_owned()));
    assert!(first.len() < 300, "only what is in sight: {}", first.len());
    // Drawing again does not ask again.
    screen.cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    screen.cx.run_until_parked();
    assert_eq!(asked.names().len(), first.len());

    screen.keys("end");
    screen.cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    screen.cx.run_until_parked();
    let all = asked.names();
    assert!(all.contains(&"899.png".to_owned()));
    // The list measures its first line in every frame, which keeps that one.
    let last = all.len() - first.len();
    assert!(
        asked.waiting.get() < last + 20,
        "{} of {last}",
        asked.waiting.get()
    );

    let up = screen
        .view
        .read_with(screen.cx, |view, _| view.folder().parent().unwrap());
    screen
        .cx
        .update(|cx| view.update(cx, |view, cx| view.go_to(up, cx)));
    screen.cx.run_until_parked();
    assert_eq!(asked.waiting.get(), 0);
}
