//! [`GuestTalk`]: the talk of somebody else, whose slides come as pictures (TLK-07).
//!
//! Whoever has the connection says where the talk stands and hands over the slides. This
//! shows them, and tells what a guest with control would like to see.

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    AnyView, App, AppContext as _, Context, Entity, FocusHandle, SharedString, Subscription,
};
use onyx_preview::{Deck, Ink, Received, Stopwatch};

use super::role::{Role, Seat, Wish, shows};
use super::{Presentation, Stand, TalkHandle, TalkView};

/// Where the talk stands, as its speaker says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuestStand {
    /// What the audience sees.
    pub stand: Stand,
    /// How long it goes on.
    pub passed: Duration,
    /// Whether that is being counted.
    pub is_running: bool,
    /// Whether the guest may go to another slide.
    pub has_control: bool,
    /// Whether their hand is heard as well. One that is on an older Onyx is not.
    pub may_draw: bool,
}

/// The view of a guest. It lasts as long as this is kept.
pub struct GuestTalk {
    talk: Entity<Presentation>,
    view: Entity<TalkView>,
}

impl GuestTalk {
    /// Begins with these slides, some of which may still be on their way.
    #[must_use]
    pub fn begin(slides: Rc<Received>, now: GuestStand, cx: &mut App) -> Self {
        let talk = cx.new(|cx| {
            let role = Role::Guest(seat(now));
            let name = SharedString::default();
            let (deck, slide) = (Deck::Received(slides), now.stand.slide);
            Presentation::new(name, deck, Ink::default(), slide, watch(now, cx), role, cx)
        });
        let this = Self {
            view: cx.new(|cx| TalkView::for_speaker(talk.clone(), cx)),
            talk,
        };
        this.follow(now, cx);
        this
    }

    /// The speaker's computer says where the talk stands now.
    pub fn follow(&self, now: GuestStand, cx: &mut App) {
        self.talk.update(cx, |talk, cx| {
            talk.watch = watch(now, cx);
            talk.follow(seat(now), cx);
        });
    }

    /// Takes other slides. Where the talk stands is told right after that.
    pub fn renew(&self, slides: Rc<Received>, now: GuestStand, cx: &mut App) {
        self.talk.update(cx, |talk, _| {
            talk.show = shows(now.stand, slides.count());
            talk.deck = Deck::Received(slides);
        });
        self.follow(now, cx);
    }

    /// The picture of a slide has come.
    pub fn refresh(&self, cx: &mut App) {
        self.talk.update(cx, |_, cx| cx.notify());
    }

    /// Hears what the guest would like everybody to see. Nothing has changed yet.
    pub fn on_wish<T: 'static>(
        &self,
        cx: &mut Context<T>,
        mut hear: impl FnMut(&mut T, Stand, &mut Context<T>) + 'static,
    ) -> Subscription {
        cx.subscribe(&self.talk, move |this, _, Wish(stand), cx| {
            hear(this, *stand, cx);
        })
    }

    /// For what others add to the view.
    #[must_use]
    pub fn handle(&self) -> TalkHandle {
        TalkHandle::new(self.talk.clone())
    }

    /// The slide, the next one, and what stands beside them.
    #[must_use]
    pub fn view(&self) -> AnyView {
        self.view.clone().into()
    }

    /// Whether the slides that belong on the screen are there.
    #[must_use]
    pub fn is_settled(&self, cx: &App) -> bool {
        self.view.read(cx).is_settled(cx)
    }

    /// What gets the keys.
    #[must_use]
    pub fn focus(&self, cx: &App) -> FocusHandle {
        self.view.read(cx).focus().clone()
    }
}

const fn seat(now: GuestStand) -> Seat {
    Seat {
        stand: now.stand,
        has_control: now.has_control,
        may_draw: now.may_draw,
    }
}

fn watch(now: GuestStand, cx: &App) -> Stopwatch {
    Stopwatch::of(now.passed, now.is_running, cx.background_executor().now())
}
