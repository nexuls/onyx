//! [`Desk`]: a model to try things on.

use std::time::{Duration, Instant};

use gpui_kit::{Entity, TestAppContext};
use onyx_core::EntryName;
use onyx_testkit::Tree;
use onyx_transfer::PrivateClipboard;

use super::*;

/// A model with files of its own, and a trash that is not the user's.
pub(crate) struct Desk<'a> {
    pub(crate) cx: &'a mut TestAppContext,
    pub(crate) files: Tree,
    pub(crate) model: Entity<TransferModel>,
    pub(super) events: async_channel::Receiver<TransferEvent>,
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

    pub(crate) fn set(&mut self, change: impl FnOnce(&mut Settings)) {
        self.cx.update(|cx| onyx_ui::change_settings(cx, change));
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
    pub(super) fn finish(&mut self) {
        self.wait("end", |model| model.jobs.is_empty());
    }

    /// The files, without the trash.
    pub(crate) fn list(&self) -> Vec<String> {
        let mut list = self.files.list();
        list.retain(|line| !line.starts_with(".trash"));
        list
    }

    pub(super) fn titles(&mut self) -> Vec<String> {
        self.cx.update(|cx| {
            let notices = self.model.read(cx).notices.iter();
            notices.map(|shown| shown.notice.title.clone()).collect()
        })
    }
}
