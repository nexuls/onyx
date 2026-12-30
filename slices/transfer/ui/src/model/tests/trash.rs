//! Tests that put something in the trash.
//!
//! They run on Linux only. On Windows it would be the real one of whoever runs them, and
//! nothing could be found again in it.

use onyx_core::{NameRules, NewName};

use super::*;
use crate::notice::Offer;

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
