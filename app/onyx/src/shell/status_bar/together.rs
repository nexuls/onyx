//! What a status bar tells about a talk that several people see: to its speaker, or to a guest.

use gpui_kit::{App, Context, Entity, Subscription};
use onyx_guests_ui::{Sharing, StatusParts, Visiting, status_parts, visit_parts};
use onyx_ui::components::FittedRow;

use super::{Rank, StatusBar};
use crate::sharing;
use crate::tab::TabView;

/// Which side of the talk is in the pane.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Side {
    /// The speaker view is in front, and may be shared.
    Speaker(Entity<Sharing>),
    /// The talk of somebody else.
    Guest(Entity<Visiting>),
}

impl Side {
    pub(super) fn of(tab: &TabView, cx: &App) -> Option<Self> {
        if let Some(visit) = tab.visit() {
            return Some(Self::Guest(visit.read(cx).visiting().clone()));
        }
        let guests = sharing::guests(cx).filter(|_| tab.is_presenting(cx));
        guests.map(Self::Speaker)
    }

    fn parts(&self, cx: &App) -> Option<StatusParts> {
        match self {
            Self::Speaker(sharing) => status_parts(sharing, cx),
            Self::Guest(visiting) => visit_parts(visiting, cx),
        }
    }
}

/// The talk in front, which draws the bar again when it changes.
pub(super) struct Together {
    side: Side,
    _changes: Subscription,
}

impl StatusBar {
    pub(super) fn follow_talk(&mut self, side: Option<Side>, cx: &mut Context<Self>) {
        if self.talk.as_ref().map(|it| &it.side) == side.as_ref() {
            return;
        }
        self.talk = side.map(|side| Together {
            _changes: match &side {
                Side::Speaker(it) => cx.observe(it, |_, _, cx| cx.notify()),
                Side::Guest(it) => cx.observe(it, |_, _, cx| cx.notify()),
            },
            side,
        });
        cx.notify();
    }

    pub(super) fn with_talk(&self, row: FittedRow, cx: &App) -> FittedRow {
        let Some(parts) = self.talk.as_ref().and_then(|it| it.side.parts(cx)) else {
            return row;
        };
        let row = match parts.slides {
            Some(slides) => row.right(Rank::Working as u8, slides),
            None => row,
        };
        row.right(Rank::People as u8, parts.people)
            .right(Rank::Here as u8, parts.connection)
    }
}
