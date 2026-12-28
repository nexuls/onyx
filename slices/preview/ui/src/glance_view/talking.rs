//! A talk about the document in a tab. While it goes on, nothing takes its place.

use gpui_kit::{App, Context};

use super::{GlanceEvent, GlanceView};
use crate::TalkStep;

impl GlanceView {
    /// Offers talks about documents, since there is a tab for the speaker view.
    pub(crate) const fn settle_in_tab(&mut self) {
        self.is_in_tab = true;
    }

    /// Whether the speaker view is here.
    pub(crate) fn is_presenting(&self, cx: &App) -> bool {
        let document = self.document();
        document.is_some_and(|it| it.read(cx).speaker().is_some())
    }

    pub(super) fn follow_talk(&mut self, step: TalkStep, cx: &mut Context<Self>) {
        if step == TalkStep::Ended
            && let Some((path, category)) = self.held_back.take()
        {
            self.show(path, category, cx);
        }
        cx.emit(GlanceEvent::Talk(step));
    }
}
