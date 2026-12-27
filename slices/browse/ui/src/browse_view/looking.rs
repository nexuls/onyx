//! What the quick preview needs of the folder behind it (PRV-02): which file it shall show,
//! and the way to the next one.

use std::time::Instant;

use gpui_kit::Context;
use onyx_browse::{Click, Row, Step};

use super::BrowseView;
use crate::BrowseEvent;

impl BrowseView {
    /// Space shows the file for a moment, unless it is part of a name that is being typed.
    pub(super) fn ask_for_look(&self, cx: &mut Context<Self>) {
        if self.naming.is_some() || self.typing.goes_on(Instant::now()) {
            cx.propagate();
        } else if self.selection.count() > 0 {
            cx.emit(BrowseEvent::LookWanted);
        }
    }

    /// The file or folder that Enter would open, if anything is chosen.
    #[must_use]
    pub fn in_question(&self) -> Option<&Row> {
        let is_chosen = self.selection.count() > 0;
        self.selection
            .cursor()
            .filter(|_| is_chosen)
            .map(|row| &**row)
    }

    /// Chooses the file next to the one that was chosen last, in the order on screen.
    pub fn go_by(&mut self, files: isize, cx: &mut Context<Self>) {
        self.step(Step::By(files), Click::Only, cx);
    }

    /// The same, but some lines further down, or up if negative.
    pub fn go_by_lines(&mut self, lines: isize, cx: &mut Context<Self>) {
        self.go_by(lines * self.line(), cx);
    }
}
