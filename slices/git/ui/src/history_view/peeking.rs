//! When the card about a commit comes and goes. It waits until the pointer rests on a
//! commit, stays while the pointer moves over to it, and reads the rest of the commit
//! only then.

use std::time::Duration;

use gpui_kit::{Context, Pixels, SharedString, Task, Window};
use onyx_git::{Commit, CommitId, Summarizing, WebPage};

use super::card::{BESIDE, WIDTH};
use super::flight::Flight;
use super::message::Message;
use super::{HistoryView, PATIENCE};
use crate::numbers::Numbers;

/// The pointer often only crosses the list.
const REST: Duration = Duration::from_millis(450);
/// From one commit to the next while a card is there already. Long enough to cross a few
/// on the way to the card.
const NEXT: Duration = Duration::from_millis(120);
/// The way from the list to the card.
const GRACE: Duration = Duration::from_millis(200);

/// What the pointer is on, and the card that belongs to it.
#[derive(Default)]
pub(super) struct Peeking {
    row: Option<CommitId>,
    on_card: bool,
    pub(super) shown: Option<Card>,
    /// Takes the place of the one that is shown as soon as it is read.
    coming: Option<Card>,
    /// Fades out below the one that is shown.
    pub(super) leaving: Option<Card>,
    /// The movement, while there is a card.
    pub(super) flight: Option<Flight>,
    /// The next change, unless the pointer moves on before.
    timer: Option<Task<()>>,
}

/// Everything in a card.
pub(super) struct Card {
    pub(super) commit: Commit,
    /// The address of the author, once it is read.
    pub(super) email: Option<SharedString>,
    /// What follows the subject.
    pub(super) message: Option<Message>,
    pub(super) numbers: Option<Numbers>,
    pub(super) page: Option<WebPage>,
    /// Whether that is all.
    pub(super) is_read: bool,
    _reading: Task<()>,
}

impl HistoryView {
    /// The pointer came to a commit, or left it.
    pub(super) fn point_at(&mut self, id: &CommitId, over: bool, cx: &Context<Self>) {
        // One can be entered before the other is left.
        if over {
            self.peeking.row = Some(id.clone());
        } else if self.peeking.row.as_ref() == Some(id) {
            self.peeking.row = None;
        }
        self.plan(cx);
    }

    pub(super) fn point_at_card(&mut self, over: bool, cx: &Context<Self>) {
        self.peeking.on_card = over;
        self.plan(cx);
    }

    /// Takes the card away until the pointer comes to another commit.
    pub(super) fn stop_peeking(&mut self, cx: &mut Context<Self>) {
        self.peeking = Peeking::default();
        cx.notify();
    }

    fn plan(&mut self, cx: &Context<Self>) {
        let peeking = &mut self.peeking;
        peeking.timer = None;
        peeking.coming = None;
        if peeking.on_card {
            return;
        }
        let shown = peeking.shown.as_ref().map(|card| &card.commit.id);
        let (wait, next) = match (&peeking.row, shown) {
            (Some(row), Some(shown)) if row == shown => return,
            (None, None) => return,
            (Some(row), None) => (REST, Some(row.clone())),
            (Some(row), Some(_)) => (NEXT, Some(row.clone())),
            (None, Some(_)) => (GRACE, None),
        };
        let timer = cx.background_executor().timer(wait);
        peeking.timer = Some(cx.spawn(async move |view, cx| {
            timer.await;
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| match next {
                Some(id) => view.peek(&id, cx),
                None => view.stop_peeking(cx),
            });
        }));
    }

    /// Prepares the card. It comes once it is read, or without the rest if that takes long.
    fn peek(&mut self, id: &CommitId, cx: &Context<Self>) {
        let commit = self.position(id).and_then(|position| self.commit(position));
        let (Some(commit), Some((repository, _))) = (commit.cloned(), &self.about) else {
            return;
        };
        let (sender, answer) = async_channel::bounded(1);
        let job = Summarizing::start(repository.clone(), id.clone(), move |summary| {
            // Prepared here, since there can be many files.
            let summary = summary.map(|summary| {
                summary.map(|summary| {
                    let body = &summary.details.body;
                    let message = (!body.is_empty()).then(|| Message::new(body));
                    let email = summary.details.commit.email;
                    let email = (!email.is_empty()).then(|| SharedString::from(email));
                    (email, message, Numbers::of(&summary.changed), summary.page)
                })
            });
            // Fails when nobody waits any more.
            let _ = sender.send_blocking(summary);
        });
        let read = id.clone();
        let reading = cx.spawn(async move |view, cx| {
            let answer = answer.recv().await;
            drop(job);
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| {
                match answer {
                    Ok(Ok(Some((email, message, numbers, page)))) => {
                        // It may be shown already, while another one is on its way.
                        let peeking = &mut view.peeking;
                        let mut cards = peeking.coming.iter_mut().chain(&mut peeking.shown);
                        if let Some(card) = cards.find(|card| card.commit.id == read) {
                            card.email = email;
                            card.message = message;
                            card.numbers = numbers;
                            card.page = page;
                            card.is_read = true;
                        }
                    }
                    Ok(Err(error)) => log::warn!("could not read a commit: {error}"),
                    // It is gone, or the thread is.
                    Ok(Ok(None)) | Err(_) => {}
                }
                let coming = view.peeking.coming.as_ref();
                if coming.is_none_or(|card| card.commit.id == read) {
                    view.bring_card(cx);
                }
            });
        });
        self.peeking.coming = Some(Card {
            commit,
            email: None,
            message: None,
            numbers: None,
            page: None,
            is_read: false,
            _reading: reading,
        });
        let patience = cx.background_executor().timer(PATIENCE);
        self.peeking.timer = Some(cx.spawn(async move |view, cx| {
            patience.await;
            // Fails when the view is gone.
            let _ = view.update(cx, Self::bring_card);
        }));
    }

    fn bring_card(&mut self, cx: &mut Context<Self>) {
        if let Some(card) = self.peeking.coming.take() {
            self.peeking.leaving = self.peeking.shown.replace(card);
        }
        cx.notify();
    }

    /// The card, and how far its commit is below the top of the window. Nothing if the
    /// pointer is elsewhere, which nobody hears of while the list is not on screen.
    pub(super) fn card_in_sight(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<(CommitId, Pixels)> {
        let card = self.peeking.shown.as_ref()?;
        let position = self.position(&card.commit.id)?;
        let scroll = self.scroll.0.borrow();
        let (list, offset) = (scroll.base_handle.bounds(), scroll.base_handle.offset());
        let pointer = window.mouse_position();
        let reach = list.left()..list.right() + BESIDE + WIDTH;
        #[expect(clippy::cast_precision_loss, reason = "exact up to 16 million rows")]
        let top = list.top() + offset.y + self.ground.commit(cx) * position as f32;
        reach
            .contains(&pointer.x)
            .then(|| (card.commit.id.clone(), top))
    }
}
