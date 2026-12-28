//! Tells the app that a talk goes on, for a line that leads back to it.

use gpui_kit::{App, BorrowAppContext as _, Context, Global, Subscription, WeakEntity};

use super::{Presentation, TalkStep};

/// Where the talk stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TalkNow {
    /// The slide that is on, counted from 0.
    pub slide: usize,
    /// How many there are.
    pub count: usize,
}

/// The talk that was moved last, if any goes on.
#[derive(Default)]
struct Talks(Option<(WeakEntity<Presentation>, TalkNow)>);

impl Global for Talks {}

/// The talk that goes on.
#[must_use]
pub fn talk_now(cx: &App) -> Option<TalkNow> {
    let (talk, now) = cx.try_global::<Talks>()?.0.as_ref()?;
    talk.upgrade().map(|_| *now)
}

/// Runs when a talk begins or ends, or shows another slide.
pub fn follow_talk<T: 'static>(
    cx: &mut Context<T>,
    follow: impl Fn(&mut T, &mut Context<T>) + 'static,
) -> Subscription {
    cx.observe_global::<Talks>(follow)
}

/// Asks for the tab of the talk that goes on.
pub fn show_speaker_view(cx: &mut App) {
    let talks = cx.try_global::<Talks>();
    let talk = talks.and_then(|talks| talks.0.as_ref()?.0.upgrade());
    if let Some(talk) = talk {
        talk.update(cx, |_, cx| cx.emit(TalkStep::SpeakerWanted));
    }
}

impl Presentation {
    /// Says where it stands now.
    pub(super) fn tell(&self, cx: &mut Context<Self>) {
        let now = TalkNow {
            slide: self.show.slide(),
            count: self.show.count(),
        };
        let this = cx.weak_entity();
        let known = cx.try_global::<Talks>().and_then(|it| it.0.as_ref());
        if known.is_none_or(|(talk, before)| *talk != this || *before != now) {
            cx.update_default_global(|talks: &mut Talks, _| talks.0 = Some((this, now)));
        }
    }

    /// It is over, unless another one has begun meanwhile.
    pub(super) fn fall_silent(cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        cx.update_default_global(|talks: &mut Talks, _| {
            talks.0.take_if(|(talk, _)| *talk == this);
        });
    }
}
