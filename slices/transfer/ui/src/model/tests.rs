//! Tests of whole jobs, from the command to what is left to undo.

use std::time::{Duration, Instant};

use gpui_kit::{AppContext as _, Entity, TestAppContext};
use onyx_core::{EntryName, NameRules, NewName};
use onyx_testkit::Tree;
use onyx_transfer::{Choice, FileClip, Intent, PrivateClipboard};

use super::*;
use crate::notice::Offer;

/// A model with files of its own, and a trash that is not the user's.
pub(crate) struct Desk<'a> {
    pub(crate) cx: &'a mut TestAppContext,
    pub(crate) files: Tree,
    pub(crate) model: Entity<TransferModel>,
    events: async_channel::Receiver<TransferEvent>,
}

impl<'a> Desk<'a> {
    pub(crate) fn new(lines: &[&str], cx: &'a mut TestAppContext) -> Self {
        // The threads of the jobs may wake the model at any time.
        cx.executor().allow_parking();
        let files = Tree::new(lines);
        let trash = files.path().join(&EntryName::parse(".trash").unwrap());
        let (sender, events) = async_channel::unbounded();
        let model = cx.new(|_| {
            TransferModel::new(
                Arc::new(PrivateClipboard::default()),
                Trash::new(Some(trash)),
            )
        });
        cx.update(|cx| {
            cx.subscribe(&model, move |_, event: &TransferEvent, _| {
                if *event != TransferEvent::Finished {
                    sender.try_send(event.clone()).unwrap();
                }
            })
            .detach();
        });
        Self {
            cx,
            files,
            model,
            events,
        }
    }

    pub(crate) fn path(&self, name: &str) -> AbsPath {
        AbsPath::parse(self.files.at(name)).unwrap()
    }

    pub(crate) fn items(&self, names: &[&str]) -> NonEmpty<AbsPath> {
        NonEmpty::from_items(names.iter().map(|name| self.path(name))).unwrap()
    }

    pub(crate) fn act(
        &mut self,
        act: impl FnOnce(&mut TransferModel, &mut Context<TransferModel>),
    ) {
        self.cx.update(|cx| self.model.update(cx, act));
        self.cx.run_until_parked();
    }

    #[track_caller]
    pub(crate) fn wait(&mut self, what: &str, done: impl Fn(&TransferModel) -> bool) {
        let start = Instant::now();
        loop {
            self.cx.run_until_parked();
            if self.cx.update(|cx| done(self.model.read(cx))) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "no {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[track_caller]
    fn finish(&mut self) {
        self.wait("end", |model| model.jobs.is_empty());
    }

    /// The files, without the trash.
    pub(crate) fn list(&self) -> Vec<String> {
        let mut list = self.files.list();
        list.retain(|line| !line.starts_with(".trash"));
        list
    }

    fn titles(&mut self) -> Vec<String> {
        self.cx.update(|cx| {
            let notices = self.model.read(cx).notices.iter();
            notices.map(|shown| shown.notice.title.clone()).collect()
        })
    }
}

#[gpui_kit::test]
fn what_is_cut_can_be_pasted_once(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = 1", "docs/"], cx);
    let (items, docs) = (desk.items(&["a"]), desk.path("docs"));
    desk.act(|model, cx| model.put_on_clipboard(items, Intent::Move, cx));
    desk.act(|model, cx| model.paste(docs.clone(), cx));
    // The clipboard is read before the job starts.
    desk.wait("file", |model| !model.is_busy());
    assert_eq!(desk.list(), ["docs/", "docs/a = 1"]);
    let paths = vec![desk.path("docs/a")];
    let moved = TransferEvent::Moved(vec![(desk.path("a"), desk.path("docs/a"))]);
    assert_eq!(desk.events.try_recv(), Ok(moved));
    let arrived = TransferEvent::Arrived { paths, made: false };
    assert_eq!(desk.events.try_recv(), Ok(arrived));

    desk.act(|model, cx| model.paste(docs, cx));
    desk.finish();
    assert_eq!(desk.titles(), ["There are no files on the clipboard"]);
}

#[gpui_kit::test]
fn cut_files_are_known_until_they_are_pasted_or_replaced(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = 1", "b = 2", "docs/"], cx);
    let count = |desk: &mut Desk| desk.cx.update(|cx| desk.model.read(cx).cut().len());
    let (a, both, docs) = (
        desk.items(&["a"]),
        desk.items(&["a", "b"]),
        desk.path("docs"),
    );
    desk.act(|model, cx| model.put_on_clipboard(both, Intent::Move, cx));
    assert_eq!(count(&mut desk), 2);
    desk.act(|model, cx| model.put_on_clipboard(a.clone(), Intent::Copy, cx));
    assert_eq!(count(&mut desk), 0);
    desk.act(|model, cx| model.put_on_clipboard(a.clone(), Intent::Move, cx));
    desk.act(|model, cx| model.check_cut(cx));
    assert_eq!(count(&mut desk), 1);
    // As another app would.
    let copied = FileClip {
        intent: Intent::Copy,
        items: a.clone(),
    };
    desk.act(|model, _| model.clipboard.write(&copied).unwrap());
    desk.act(|model, cx| model.check_cut(cx));
    assert_eq!(count(&mut desk), 0);

    desk.act(|model, cx| model.put_on_clipboard(a, Intent::Move, cx));
    desk.act(|model, cx| model.paste(docs, cx));
    desk.finish();
    assert_eq!(count(&mut desk), 0);
    assert_eq!(desk.list(), ["b = 2", "docs/", "docs/a = 1"]);
}

#[gpui_kit::test]
fn undo_and_redo_walk_through_the_jobs(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = 1", "b = 2"], cx);
    let name = NewName::parse("c", NameRules::Unix).unwrap();
    let item = desk.path("a");
    desk.act(|model, cx| model.run(Request::Rename { item, name }, cx));
    desk.finish();
    let items = desk.items(&["b"]);
    desk.act(|model, cx| model.run(Request::Trash(items), cx));
    desk.finish();
    assert_eq!(desk.list(), ["c = 1"]);
    assert_eq!(desk.titles(), ["Moved “b” to the trash"]);

    desk.act(TransferModel::undo);
    desk.finish();
    assert_eq!(desk.list(), ["b = 2", "c = 1"]);
    // The offer to undo is gone, because it would undo something else now.
    assert_eq!(desk.titles(), ["Undone: moving “b” to the trash"]);
    desk.act(TransferModel::undo);
    desk.finish();
    assert_eq!(desk.list(), ["a = 1", "b = 2"]);
    for _ in 0..3 {
        desk.act(TransferModel::redo);
        desk.finish();
    }
    assert_eq!(desk.list(), ["c = 1"]);
}

#[gpui_kit::test]
fn a_conflict_waits_for_the_answer(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = new", "b = new", "docs/a = old", "docs/b = old"], cx);
    let (items, into) = (desk.items(&["a", "b"]), desk.path("docs"));
    let again = Request::Copy {
        items: items.clone(),
        into: into.clone(),
    };
    desk.act(|model, cx| model.run(Request::Copy { items, into }, cx));
    desk.wait("question", |model| model.asked().is_some());
    let answer = Answer {
        choice: Choice::Replace,
        for_all: true,
    };
    desk.act(|model, cx| model.answer(answer, cx));
    desk.finish();
    assert_eq!(
        desk.list(),
        [
            "a = new",
            "b = new",
            "docs/",
            "docs/a = new",
            "docs/b = new"
        ]
    );

    // Leaving the question stops the job, and nothing is replaced.
    desk.files.write("a", "newer");
    desk.act(|model, cx| model.run(again, cx));
    desk.wait("question", |model| model.asked().is_some());
    desk.act(TransferModel::dismiss);
    desk.finish();
    assert!(desk.list().contains(&"docs/a = new".to_owned()));
    let titles = desk.titles();
    assert_eq!(titles, ["Stopped copying 2 items to “docs”"]);
}

#[gpui_kit::test]
fn nothing_is_deleted_without_a_word(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = 1", "b = 2"], cx);
    let items = desk.items(&["a"]);
    desk.act(|model, cx| model.delete_for_good(items.clone(), cx));
    desk.act(TransferModel::dismiss);
    desk.finish();
    assert_eq!(desk.list(), ["a = 1", "b = 2"]);
    desk.act(|model, cx| model.delete_for_good(items, cx));
    desk.act(TransferModel::confirm);
    desk.finish();
    assert_eq!(desk.list(), ["b = 2"]);
    // It cannot be undone, and does not pretend to be.
    desk.act(TransferModel::undo);
    assert!(!desk.cx.update(|cx| desk.model.read(cx).is_busy()));
}

#[gpui_kit::test]
fn a_drive_without_trash_offers_to_delete(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = 1", ".trash = not a folder"], cx);
    let items = desk.items(&["a"]);
    desk.act(|model, cx| model.run(Request::Trash(items.clone()), cx));
    desk.finish();
    assert!(desk.list().contains(&"a = 1".to_owned()));
    let (id, offer) = desk.cx.update(|cx| {
        let shown = &desk.model.read(cx).notices[0];
        (shown.id, shown.notice.offer.clone())
    });
    assert_eq!(offer, Some(Offer::Delete(items)));
    desk.act(|model, cx| model.accept_offer(id, cx));
    // It still asks.
    desk.wait("question", |model| model.asked().is_some());
}

#[gpui_kit::test]
fn the_window_closes_after_the_last_job(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = 1", "docs/a = 2"], cx);
    let (items, into) = (desk.items(&["a"]), desk.path("docs"));
    desk.act(|model, cx| model.run(Request::Move { items, into }, cx));
    desk.wait("question", |model| model.asked().is_some());
    desk.act(TransferModel::leave);
    // Comes before the conflict, which ends with the job.
    desk.act(TransferModel::confirm);
    desk.finish();
    assert_eq!(desk.events.try_recv(), Ok(TransferEvent::ReadyToClose));
    assert_eq!(desk.list(), ["a = 1", "docs/", "docs/a = 2"]);
}

#[gpui_kit::test]
fn nobody_is_asked_about_jobs_that_are_over(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = 1", "docs/"], cx);
    let (items, into) = (desk.items(&["a"]), desk.path("docs"));
    // Both at once, before the job can end.
    desk.act(|model, cx| {
        model.run(Request::Copy { items, into }, cx);
        model.leave(cx);
    });
    desk.finish();
    assert!(desk.cx.update(|cx| desk.model.read(cx).asked().is_none()));
    let paths = vec![desk.path("docs/a")];
    let arrived = TransferEvent::Arrived { paths, made: false };
    assert_eq!(desk.events.try_recv(), Ok(arrived));
    assert_eq!(desk.events.try_recv(), Ok(TransferEvent::ReadyToClose));

    // What went wrong has to be read first.
    let missing = desk.items(&["missing"]);
    desk.act(|model, cx| {
        model.run(Request::Trash(missing), cx);
        model.leave(cx);
    });
    desk.finish();
    assert!(desk.events.try_recv().is_err());
    assert_eq!(desk.titles().len(), 1);
}
