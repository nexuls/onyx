//! What a job of the `transfer` slice is to those that read and write archives.

use std::ops::ControlFlow;

use onyx_archive::{Packer, Password, Watcher};
use onyx_archive_ui::Asker;
use onyx_core::{AbsPath, ByteSize};
use onyx_transfer::{Amount, Site};

/// Goes between the two slices, on the thread of the job.
pub(super) struct Watch<'a, 's, 'w> {
    pub(super) site: &'a mut Site<'s, 'w>,
    pub(super) asker: &'a Asker,
    pub(super) archive: &'a AbsPath,
}

impl Watcher for Watch<'_, '_, '_> {
    fn go_on(&self) -> ControlFlow<()> {
        self.site.go_on()
    }

    fn read(&mut self, bytes: u64, at: &AbsPath) {
        self.site.done(at, Amount { items: 0, bytes });
    }

    fn problem(&mut self, words: String) {
        self.site.problem(words);
    }

    fn accepts(&mut self, size: ByteSize) -> bool {
        let job = &*self.site;
        self.asker.accepts(self.archive, size, &|| job.go_on())
    }

    fn password(&mut self, again: bool) -> Option<Password> {
        let job = &*self.site;
        self.asker.password(self.archive, again, &|| job.go_on())
    }
}

/// The same for a new archive.
pub(super) struct Pen<'a, 's, 'w>(pub(super) &'a mut Site<'s, 'w>);

impl Packer for Pen<'_, '_, '_> {
    fn go_on(&self) -> ControlFlow<()> {
        self.0.go_on()
    }

    fn expect(&mut self, items: u64, bytes: u64) {
        self.0.expect(Amount { items, bytes });
    }

    fn done(&mut self, at: &AbsPath, items: u64, bytes: u64) {
        self.0.done(at, Amount { items, bytes });
    }

    fn problem(&mut self, words: String) {
        self.0.problem(words);
    }
}
