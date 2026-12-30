//! Connects a presentation with the guests who see it from another place (TLK-02, TLK-03, TLK-08, TLK-09).
//!
//! The two slices know nothing of each other. [`SharedTalk`] tells the guests what the
//! audience sees, has the presentation do what a guest wants, and makes the pictures of the
//! slides. There is one presentation at a time, so there is one of these.

use std::collections::BTreeSet;

use gpui_kit::{AnyView, App, AppContext as _, Context, Entity, Global, Subscription, Task};
use onyx_guests::talk::{Detail, Note, Scene, View};
use onyx_guests::{Address, Drawn, Settings};
use onyx_guests_ui::{Front, GuestsPanel, RemoteControl, Sharing, SharingEvent, SignalBanner};
use onyx_preview::Shade;
use onyx_preview_ui::{PanelPlace, Stand, TalkHandle, TalkNews};
use onyx_settings::General;
use onyx_ui::{ActiveSettings as _, follow_settings};

use self::drawing::Drawing;
use self::order::nearest;

mod drawing;
mod order;
mod strain;

/// The presentation that goes on, with its guests.
pub(crate) struct SharedTalk {
    talk: TalkHandle,
    sharing: Entity<Sharing>,
    button: Entity<RemoteControl>,
    panel: Entity<GuestsPanel>,
    /// Makes the pictures. Runs only while the talk is shared.
    pictures: Task<()>,
    /// What guests were told of drawings.
    drawing: Drawing,
    /// Where the panel is now.
    place: Option<PanelPlace>,
    _events: [Subscription; 6],
}

/// Keeps it while it goes on. Afterwards it has the task that tells the guests goodbye.
enum Now {
    Presenting(Entity<SharedTalk>),
    Ending(Task<()>),
}

impl Global for Now {}

/// Where guests are met if the user has chosen no other place, from `.env`.
pub(crate) const MEETING_POINT: &str = env!("ONYX_MEETING_POINT");

/// The same as an address. Tests never go there.
pub(crate) fn usual_meeting_point() -> Option<Address> {
    if cfg!(test) {
        return None;
    }
    Address::parse(MEETING_POINT).ok()
}

/// Guests hear of the end also when Onyx is closed.
pub(crate) fn init(cx: &mut App) {
    cx.on_app_quit(|cx| {
        let ending = finish(cx);
        async move {
            if let Some(task) = ending {
                task.await;
            }
        }
    })
    .detach();
}

/// Lets a presentation that has begun be shared. Nothing goes out before the user says so.
pub(crate) fn follow(talk: TalkHandle, cx: &mut App) {
    if let Some(before) = finish(cx) {
        before.detach();
    }
    let stand = talk.stand(cx);
    let count = whole(talk.deck(cx).pages().len());
    let Some(view) = View::new(0, whole(stand.slide), count, scene(stand)) else {
        return log::error!("a presentation without slides cannot be shared");
    };
    let shared = cx.new(|cx| SharedTalk::new(talk, view, cx));
    cx.set_global(Now::Presenting(shared));
}

/// The guests of the presentation that goes on.
pub(crate) fn guests(cx: &App) -> Option<Entity<Sharing>> {
    match cx.try_global::<Now>()? {
        Now::Presenting(shared) => Some(shared.read(cx).sharing.clone()),
        Now::Ending(_) => None,
    }
}

/// Whether the audience sees the slide that is on.
#[cfg(test)]
pub(crate) fn is_seen(cx: &App) -> bool {
    matches!(cx.try_global(), Some(Now::Presenting(it)) if it.read(cx).talk.is_seen(cx))
}

/// Ends the sharing of the presentation, if there is one, and gives what tells the guests.
fn finish(cx: &mut App) -> Option<Task<()>> {
    if !cx.has_global::<Now>() {
        return None;
    }
    match cx.remove_global::<Now>() {
        Now::Ending(task) => Some(task),
        Now::Presenting(shared) => {
            let sharing = shared.read(cx).sharing.clone();
            Some(sharing.update(cx, Sharing::end))
        }
    }
}

impl SharedTalk {
    fn new(talk: TalkHandle, view: View, cx: &mut Context<Self>) -> Self {
        let sharing = cx.new(|cx| {
            let now = cx.background_executor().now();
            Sharing::new(
                view,
                talk.is_seen(cx),
                talk.time(cx),
                now,
                usual_meeting_point(),
            )
        });
        let events = [
            talk.on_news(cx, Self::hear),
            talk.on_end(cx, |shared, cx| {
                // Another one would have taken our place, so this is about us.
                let ending = shared.sharing.update(cx, Sharing::end);
                cx.set_global(Now::Ending(ending));
            }),
            cx.subscribe(&sharing, |shared, _, event, cx| shared.obey(event, cx)),
            follow_settings::<Settings, _>(cx, |shared, cx| shared.describe(cx)),
            cx.observe(&sharing, |shared, _, cx| shared.arrange(cx)),
            follow_settings::<General, _>(cx, |shared, cx| shared.sign(cx)),
        ];
        let button = cx.new(|cx| {
            let mut button = RemoteControl::new(sharing.clone(), cx);
            button.set_sign(!cx.settings::<General>().status_bars, cx);
            button
        });
        talk.set_button(AnyView::from(button.clone()), cx);
        let banner = cx.new(|cx| SignalBanner::of_talk(sharing.clone(), cx));
        talk.set_banner(AnyView::from(banner), cx);
        Self {
            panel: cx.new(|cx| GuestsPanel::new(sharing.clone(), cx)),
            button,
            place: None,
            talk,
            sharing,
            pictures: Task::ready(()),
            drawing: Drawing::default(),
            _events: events,
        }
    }

    /// The tabs of the panel stand above the notes, or its list instead of them.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        let sharing = self.sharing.read(cx);
        let place = sharing.front().map(|front| match front {
            Front::Guests => PanelPlace::InsteadOfNotes,
            Front::Notes if sharing.has_knock() => PanelPlace::Urgent,
            Front::Notes => PanelPlace::AboveNotes,
        });
        // The connections are measured all the time, and move nothing.
        if place == self.place {
            return;
        }
        self.place = place;
        let panel = place.map(|place| (AnyView::from(self.panel.clone()), place));
        self.talk.set_panel(panel, cx);
    }

    /// Without status bars, the button tells how good the connection is.
    fn sign(&self, cx: &mut Context<Self>) {
        let has_sign = !cx.settings::<General>().status_bars;
        self.button.update(cx, |it, cx| it.set_sign(has_sign, cx));
    }

    fn hear(&mut self, news: TalkNews, cx: &mut Context<Self>) {
        match news {
            TalkNews::Leaves => self.sharing.update(cx, |it, _| it.leaves()),
            TalkNews::Seen { stand, is_drawn } => {
                let drawn = if is_drawn { Drawn::Yes } else { Drawn::Failed };
                let slide = whole(stand.slide);
                self.sharing
                    .update(cx, |it, cx| it.seen(slide, scene(stand), drawn, cx));
            }
            TalkNews::Time => {
                let (passed, is_running) = self.talk.time(cx);
                self.sharing
                    .update(cx, |it, cx| it.time(passed, is_running, cx));
            }
            TalkNews::Drawn => self.tell_drawings_soon(cx),
            TalkNews::Deck => {
                let count = whole(self.talk.deck(cx).pages().len());
                self.sharing.update(cx, |it, _| it.renew(count));
                self.give_slides(cx);
            }
        }
    }

    fn obey(&mut self, event: &SharingEvent, cx: &mut Context<Self>) {
        match event {
            SharingEvent::Began => {
                self.give_slides(cx);
                self.tell_all_drawings(cx);
            }
            SharingEvent::Touched(touch) => self.touch(touch, cx),
            SharingEvent::Rested => self.talk.rest(cx),
            SharingEvent::Ended => self.pictures = Task::ready(()),
            SharingEvent::Wanted(view) => {
                let Ok(slide) = usize::try_from(view.slide()) else {
                    return;
                };
                let empty = match view.scene() {
                    Scene::Slide => None,
                    Scene::Black => Some(Shade::Black),
                    Scene::White => Some(Shade::White),
                };
                self.talk.go(Stand { slide, empty }, cx);
            }
        }
    }

    /// Hands over all slides: first the words, and then the pictures one after the other, so
    /// that those for the audience never wait for long.
    fn give_slides(&mut self, cx: &mut Context<Self>) {
        if !self.sharing.read(cx).is_shared() {
            return;
        }
        let deck = self.talk.deck(cx);
        self.sharing.read(cx).begin_slides();
        self.describe(cx);
        let number = self.sharing.read(cx).deck();
        let mut left: BTreeSet<usize> = (0..deck.pages().len()).collect();
        self.pictures = cx.spawn(async move |shared, cx| {
            loop {
                // The speaker may have gone on meanwhile.
                let Ok(now) = shared.read_with(cx, |it, cx| it.talk.stand(cx).slide) else {
                    return;
                };
                let Some(slide) = nearest(&left, now) else {
                    return;
                };
                left.remove(&slide);
                let shot = cx.background_spawn(deck.shot(slide)).await;
                let Some(shot) = shot else {
                    log::warn!("slide {} cannot be sent to guests", slide + 1);
                    continue;
                };
                let given = shared.read_with(cx, |shared, cx| {
                    let (sharing, slide) = (shared.sharing.read(cx), whole(slide));
                    sharing.picture(number, slide, Detail::Small, shot.small);
                    sharing.picture(number, slide, Detail::Full, shot.full);
                });
                if given.is_err() {
                    return;
                }
            }
        });
    }

    /// Tells the size of all slides, and the notes if guests may see them.
    fn describe(&self, cx: &App) {
        let deck = self.talk.deck(cx);
        let shows_notes = cx.settings::<Settings>().shows_notes;
        let sharing = self.sharing.read(cx);
        for (slide, size) in deck.pages().iter().enumerate() {
            let note = deck.note(slide).filter(|_| shows_notes);
            let note = note.map(|it| Note::from(it.to_owned()));
            sharing.describe(whole(slide), (size.width, size.height), note);
        }
    }
}

const fn scene(stand: Stand) -> Scene {
    match stand.empty {
        None => Scene::Slide,
        Some(Shade::Black) => Scene::Black,
        Some(Shade::White) => Scene::White,
    }
}

/// No document has more pages.
fn whole(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_meeting_point_is_an_address() {
        assert!(MEETING_POINT.is_empty() || Address::parse(MEETING_POINT).is_ok());
    }
}
