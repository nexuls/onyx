//! Tests of the way from a new version to the restart, with a release on this computer.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::{AppContext as _, Entity, TestAppContext};
use onyx_core::AbsPath;
use onyx_testkit::Tree;
use onyx_ui::change_settings;
use onyx_updates::testing::{NEW, Signer, release, serve};

use super::*;

struct Copy {
    tree: Tree,
    model: Entity<UpdateModel>,
    events: Rc<RefCell<Vec<UpdateEvent>>>,
}

/// A copy of version 0.1.0 that finds 9.0.0. `sent` is what the server really sends for it.
fn copy(sent: &[u8], cx: &mut TestAppContext) -> Copy {
    let tree = Tree::new(&["Onyx.AppImage = the old version"]);
    let installed = Installed::AppImage(AbsPath::parse(tree.at("Onyx.AppImage")).unwrap());
    let source = release(&Signer::new(), &installed, sent);
    let (model, events) = model(source, installed, cx);
    Copy {
        tree,
        model,
        events,
    }
}

fn model(
    source: Source,
    installed: Installed,
    cx: &mut TestAppContext,
) -> (Entity<UpdateModel>, Rc<RefCell<Vec<UpdateEvent>>>) {
    // Its threads may wake the interface at any time.
    cx.executor().allow_parking();
    let events = Rc::new(RefCell::new(Vec::new()));
    let own = "0.1.0".parse().unwrap();
    let model = cx.new(|_| UpdateModel::new(source, Arc::new(move || installed.clone()), own));
    let heard = Rc::clone(&events);
    cx.update(|cx| {
        cx.subscribe(&model, move |_, event: &UpdateEvent, _| {
            heard.borrow_mut().push(event.clone());
        })
        .detach();
    });
    (model, events)
}

#[track_caller]
fn wait_for(model: &Entity<UpdateModel>, title: &str, cx: &mut TestAppContext) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        let now = model.read_with(cx, |model, _| model.title());
        if now == title {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "{now}, not {title}"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[gpui_kit::test]
fn the_user_is_asked_before_the_download_and_before_the_restart(cx: &mut TestAppContext) {
    let Copy {
        tree,
        model,
        events,
    } = copy(NEW, cx);
    let old = || std::fs::read(tree.at("Onyx.AppImage")).unwrap();
    model.update(cx, UpdateModel::go_on);
    wait_for(&model, "Onyx 9.0.0 is available", cx);
    model.update(cx, UpdateModel::go_on);
    wait_for(&model, "Onyx 9.0.0 is ready", cx);
    assert!(events.borrow().is_empty());

    model.update(cx, UpdateModel::go_on);
    cx.run_until_parked();
    assert!(matches!(events.borrow()[..], [UpdateEvent::InstallWanted]));
    assert_eq!(old(), b"the old version", "the app has to agree first");

    model.update(cx, UpdateModel::install);
    wait_for(&model, "Onyx 9.0.0 is ready", cx);
    assert!(matches!(events.borrow()[1..], [UpdateEvent::Installed(_)]));
    assert_eq!(old(), NEW);
}

#[gpui_kit::test]
fn a_file_that_is_not_ours_is_refused_with_words(cx: &mut TestAppContext) {
    let Copy { tree, model, .. } = copy(b"the bad version", cx);
    model.update(cx, UpdateModel::go_on);
    wait_for(&model, "Onyx 9.0.0 is available", cx);
    model.update(cx, UpdateModel::go_on);
    wait_for(&model, "Onyx 9.0.0 was not installed", cx);
    let about = model.read_with(cx, |model, _| model.about()).unwrap();
    assert!(about.contains("signature"), "{about}");
    let old = std::fs::read(tree.at("Onyx.AppImage")).unwrap();
    assert_eq!(old, b"the old version");
}

#[gpui_kit::test]
fn it_looks_by_itself_unless_the_user_does_not_want_that(cx: &mut TestAppContext) {
    let model = copy(NEW, cx).model;
    let shown = |cx: &mut TestAppContext| model.read_with(cx, |model, _| model.is_shown());
    cx.update(|cx| change_settings::<Settings>(cx, |settings| settings.looks = false));
    model.update(cx, UpdateModel::look_regularly);
    cx.executor().advance_clock(FIRST);
    cx.run_until_parked();
    assert_eq!(model.read_with(cx, |model, _| model.title()), "Onyx 0.1.0");

    cx.update(|cx| change_settings::<Settings>(cx, |settings| settings.looks = true));
    cx.executor().advance_clock(LATER);
    wait_for(&model, "Onyx 9.0.0 is available", cx);
    assert!(shown(cx));
    // The same one is not news on the next day.
    model.update(cx, UpdateModel::hide);
    cx.executor().advance_clock(LATER);
    cx.run_until_parked();
    let offer = model.read_with(cx, |model, _| model.state.offer().cloned());
    model.update(cx, |model, cx| model.hear(offer, cx));
    assert!(!shown(cx));
}

#[gpui_kit::test]
fn no_answer_is_only_told_to_who_has_asked(cx: &mut TestAppContext) {
    let nobody = Source::at(&serve(Vec::new()), Signer::new().key());
    let (model, _) = model(nobody, Installed::Otherwise, cx);
    model.update(cx, UpdateModel::go_on);
    wait_for(&model, "There was no answer about updates", cx);
    // The settings say it. A card would not help.
    assert!(!model.read_with(cx, |model, _| model.is_shown()));
}
