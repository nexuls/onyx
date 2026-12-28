//! What all players of the app share: the [`Habits`] of the user, and that only one of them
//! is heard. The desktop is told about that one.

use gpui_kit::{App, Context, Entity, EntityId, Global, Subscription, Task, WeakEntity};
use onyx_player::now_playing::{Announcer, Now};
use onyx_player::{Habits, Output};
use onyx_ui::{ActiveSettings as _, change_settings};

use crate::PlayerView;

/// The players that share what they have.
#[derive(Default)]
struct Players {
    /// Nobody is told before something is played.
    desktop: Option<Desktop>,
    /// The one that plays, or did last.
    playing: Option<WeakEntity<PlayerView>>,
}

struct Desktop {
    /// Nothing where the system has no such controls.
    announcer: Option<Announcer>,
    _hearing: Task<()>,
}

impl Global for Players {}

/// How the user likes it. What is changed here is kept until the next start.
pub(crate) fn now(cx: &App) -> Habits {
    cx.settings()
}

pub(crate) fn change(cx: &mut App, change: impl FnOnce(&mut Habits)) {
    change_settings(cx, change);
}

/// The one that plays, or did last.
#[must_use]
pub fn playing(cx: &App) -> Option<Entity<PlayerView>> {
    let players = cx.try_global::<Players>()?;
    players.playing.as_ref()?.upgrade()
}

/// Runs when another player may be the one that plays.
pub fn follow_playing<T: 'static>(
    cx: &mut Context<T>,
    follow: impl Fn(&mut T, &mut Context<T>) + 'static,
) -> Subscription {
    cx.observe_global::<Players>(follow)
}

/// Says that this one plays now. Gives back the one that has to stop for it.
pub(crate) fn take_over(view: &Entity<PlayerView>, cx: &mut App) -> Option<Entity<PlayerView>> {
    let playing = &mut cx.default_global::<Players>().playing;
    let before = playing.replace(view.downgrade())?.upgrade()?;
    (before != *view).then_some(before)
}

/// Tells the desktop. Not about films that are made up, since tests are nobody's business.
pub(crate) fn tell(now: Now, cx: &mut App) {
    if Output::usual() == Output::Nobody {
        return;
    }
    if !self::now(cx).tells_desktop {
        cx.default_global::<Players>().desktop = None;
        return;
    }
    if cx.default_global::<Players>().desktop.is_none() {
        let desktop = Desktop::new(cx);
        cx.default_global::<Players>().desktop = Some(desktop);
    }
    let desktop = cx.default_global::<Players>().desktop.as_ref();
    if let Some(announcer) = desktop.and_then(|desktop| desktop.announcer.as_ref()) {
        announcer.tell(now);
    }
}

/// This player is gone. If the desktop shows it, that ends too.
pub(crate) fn end(view: EntityId, cx: &mut App) {
    let players = cx.default_global::<Players>();
    if (players.playing.as_ref()).is_some_and(|playing| playing.entity_id() == view) {
        (players.playing, players.desktop) = (None, None);
    }
}

impl Desktop {
    fn new(cx: &App) -> Self {
        let (sender, wishes) = async_channel::unbounded();
        let announcer = Announcer::new(move |wish| {
            // Fails when nobody listens any more, and then the controls go as well.
            let _ = sender.try_send(wish);
        });
        let hearing = cx.spawn(async move |cx| {
            while let Ok(wish) = wishes.recv().await {
                cx.update(|cx| {
                    if let Some(playing) = playing(cx) {
                        playing.update(cx, |view, cx| view.grant(wish, cx));
                    }
                });
            }
        });
        Self {
            announcer,
            _hearing: hearing,
        }
    }
}
