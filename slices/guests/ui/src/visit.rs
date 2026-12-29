//! [`Visiting`]: the talk of somebody else, which one guest here sees (TLK-07).
//!
//! It holds the rules and the network of one visit at a time. The slides go on to whoever
//! shows them, with a [`VisitEvent`].

mod buttons;
mod connection;
mod door;
mod drawing;
mod heard;
mod panel;
#[cfg(any(test, feature = "test-support"))]
pub mod pretended;
#[cfg(test)]
mod tests;
mod words;

use std::time::{Duration, Instant};

use gpui_kit::{AppContext as _, Context, EventEmitter, Task};
use onyx_guests::talk::{FromGuest, GuestName, Note, Scene, TalkState, Whole};
use onyx_guests::{
    Address, Call, Gone, Guest, Invitation, Quality, Seat, Settings, Stage, Waiting,
};
use onyx_ui::ActiveSettings as _;

pub use self::buttons::VisitButtons;
pub use self::connection::visit_parts;
pub use self::door::VisitDoor;
pub use self::panel::VisitPanel;
pub(crate) use self::words::End;
use crate::Front;

/// How often the rules look at the clock.
const TICK: Duration = Duration::from_secs(1);

/// Whether somebody here is a guest, with everything that belongs to that.
pub struct Visiting {
    /// Where to meet if neither the link nor the settings say another place.
    usual: Option<Address>,
    phase: Phase,
    /// What was typed last, to ask again with it.
    typed: Option<(Invitation, GuestName)>,
    /// How many slides are here, and how many there are.
    loaded: (usize, usize),
    front: Front,
    /// Whether they look at all numbers of the connection.
    shows_numbers: bool,
}

enum Phase {
    /// Nothing has begun.
    Outside,
    On(Box<Visit>),
    Over(End),
}

struct Visit {
    guest: Guest,
    call: Call,
    /// Why nobody hears us now.
    lost: Option<Gone>,
    quality: Option<Quality>,
    /// Sends what the hand does, a few times in a second.
    hand: Option<Task<()>>,
    _told: Task<()>,
    _tick: Task<()>,
}

/// What the host has said about a slide.
#[derive(Clone, Debug, PartialEq)]
pub struct Described {
    /// Which state of the file it is of.
    pub deck: u32,
    /// The first one has 0.
    pub slide: u32,
    /// Width and height in points, unchecked.
    pub size: (f32, f32),
    /// What the speaker wrote, if guests may see that.
    pub note: Option<Note>,
}

/// What belongs on the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum VisitEvent {
    /// Another visit has begun. What came before does not belong to it.
    Began,
    /// Something was told about a slide.
    Described(Described),
    /// The picture of a slide has come.
    Picture(Whole),
    /// What is drawn is something else now. See [`Visiting::board`].
    Drawn,
}

impl EventEmitter<VisitEvent> for Visiting {}

impl Visiting {
    /// Begins outside. No network is touched before somebody joins.
    #[must_use]
    pub const fn new(usual: Option<Address>) -> Self {
        Self {
            usual,
            phase: Phase::Outside,
            typed: None,
            loaded: (0, 0),
            front: Front::Notes,
            shows_numbers: false,
        }
    }

    // What the guest does

    /// Knocks at the talk with this code.
    pub(crate) fn join(&mut self, to: Invitation, name: GuestName, cx: &mut Context<Self>) {
        self.leave(cx).detach();
        self.typed = Some((to.clone(), name.clone()));
        self.phase = match self.call(to, name, cx) {
            Ok(visit) => Phase::On(Box::new(visit)),
            Err(end) => Phase::Over(end),
        };
        (self.front, self.shows_numbers) = (Front::Notes, false);
        cx.emit(VisitEvent::Began);
        cx.notify();
    }

    /// The same as before.
    pub(crate) fn join_again(&mut self, cx: &mut Context<Self>) {
        if let Some((to, name)) = self.typed.clone() {
            self.join(to, name, cx);
        }
    }

    fn call(&self, to: Invitation, name: GuestName, cx: &Context<Self>) -> Result<Visit, End> {
        let settings = cx.settings::<Settings>();
        let place = to.address.or_else(|| settings.meeting.clone());
        let place = place.or_else(|| self.usual.clone());
        let place = place.ok_or(End::NoMeetingPoint)?;
        let (call, told) = Call::start(place, to.code, settings.direct()).map_err(|error| {
            log::error!("nobody can be visited: {error}");
            End::NoNetwork
        })?;
        // It is said as soon as there is a connection.
        let (guest, _hello) = Guest::join(name, cx.background_executor().now());
        let listening = cx.spawn(async move |this, cx| {
            while let Ok(it) = told.recv().await {
                if this.update(cx, |this, cx| this.hear(it, cx)).is_err() {
                    return;
                }
            }
        });
        let ticking = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, Self::tick).is_err() {
                    return;
                }
            }
        });
        Ok(Visit {
            guest,
            call,
            lost: None,
            quality: None,
            hand: None,
            _told: listening,
            _tick: ticking,
        })
    }

    /// Goes, and gives what is done as soon as the host knows. Has to be called before this
    /// is dropped, since the host would wait for them otherwise.
    pub fn leave(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let before = std::mem::replace(&mut self.phase, Phase::Over(End::Left));
        let Phase::On(visit) = before else {
            self.phase = before;
            return Task::ready(());
        };
        visit.call.say(FromGuest::Leave);
        cx.notify();
        cx.background_spawn(async move { visit.call.finish() })
    }

    /// Goes back to the code and the name.
    pub(crate) fn go_outside(&mut self, cx: &mut Context<Self>) {
        self.leave(cx).detach();
        self.phase = Phase::Outside;
        cx.notify();
    }

    pub(crate) fn ask_for_control(&mut self, cx: &mut Context<Self>) {
        if let Phase::On(visit) = &self.phase {
            visit.call.say(FromGuest::AskForControl);
            cx.notify();
        }
    }

    /// The guest would like everybody to see this.
    pub fn want(&mut self, slide: u32, scene: Scene, cx: &mut Context<Self>) {
        self.act(cx, |guest, now| guest.want(slide, scene, now));
        cx.notify();
    }

    /// Goes to the notes or to the guests.
    pub fn turn_to(&mut self, front: Front, cx: &mut Context<Self>) {
        self.front = front;
        cx.notify();
    }

    pub(crate) fn show_numbers(&mut self, shows: bool, cx: &mut Context<Self>) {
        self.shows_numbers = shows;
        cx.notify();
    }

    /// Goes from anywhere to the numbers, and from there back to the notes.
    pub(crate) fn toggle_numbers(&mut self, cx: &mut Context<Self>) {
        let shows = !(self.front == Front::Guests && self.shows_numbers);
        self.shows_numbers = shows;
        self.turn_to(if shows { Front::Guests } else { Front::Notes }, cx);
    }

    /// So many slides are here, of so many.
    pub fn set_loaded(&mut self, loaded: usize, count: usize, cx: &mut Context<Self>) {
        if self.loaded != (loaded, count) {
            self.loaded = (loaded, count);
            cx.notify();
        }
    }

    // What there is to see

    /// Which tab beside the slides is open.
    #[must_use]
    pub const fn front(&self) -> Front {
        self.front
    }

    /// The place of the guest, and whether they can do something there now.
    pub(crate) fn seat(&self) -> Option<(&Seat, bool)> {
        let Phase::On(visit) = &self.phase else {
            return None;
        };
        match visit.guest.stage() {
            Stage::In(seat) => Some((seat, true)),
            Stage::Returning(seat) => Some((seat, false)),
            Stage::Knocking | Stage::AtDoor | Stage::Out(_) => None,
        }
    }

    /// Where the talk stands, once the guest is in and has heard of it.
    #[must_use]
    pub fn state(&self) -> Option<&TalkState> {
        self.seat()?.0.state()
    }

    /// Whether the guest can go to another slide now.
    #[must_use]
    pub fn has_control(&self) -> bool {
        self.seat()
            .is_some_and(|(seat, is_in)| is_in && seat.has_control())
    }

    /// Whether they can tell the speaker something now.
    pub(crate) fn can_signal(&self, now: Instant) -> bool {
        self.seat()
            .is_some_and(|(seat, is_in)| is_in && !seat.rests(now))
    }

    /// How long the talk goes on.
    #[must_use]
    pub fn time(&self, now: Instant) -> Option<Duration> {
        self.seat()?.0.time(now)
    }

    /// Whether there is something that the guest should read at once.
    #[must_use]
    pub fn is_troubled(&self, now: Instant) -> bool {
        self.trouble(now).is_some()
    }

    fn is_waiting_long(&self, now: Instant) -> bool {
        self.seat()
            .is_some_and(|(seat, _)| seat.waiting(now) == Waiting::Long)
    }
}
