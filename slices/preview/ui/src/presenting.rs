//! [`Presentation`]: a document, or pictures of one, as a talk in full screen (PRV-14).
//!
//! It is held by the document that it was started from, and by its two views. One shows the
//! slides to the audience, in a window. The other takes the place of the document in its tab,
//! and has the next slide, the notes and the time. Both only draw what is here, so that they
//! always agree.
//!
//! A guest has the same with pictures from the speaker, but only the view in the tab. See `role`.

use gpui_kit::prelude::*;
use gpui_kit::{ActivityGuard, App, Context, Entity, EventEmitter, SharedString, Task, Window};
use onyx_preview::{
    Awake, Deck, Desk, Ink, Leaving, Move, Scene, Show, Stopwatch, TalkCommand, Tool, keep_awake,
};

pub use self::drawn::Lasers;
pub use self::guest_talk::{GuestStand, GuestTalk};
use self::hand::Hand;
pub use self::now::{TalkNow, follow_talk, show_speaker_view, talk_now};
use self::role::{Role, Stage};
pub use self::shared::{PanelPlace, Stand, TalkHandle, TalkNews};
pub(crate) use self::talk_view::TalkView;
use self::touch::Others;
pub use self::touch::{Brush, Touch};
use self::windows::{Part, close};

mod arrangement;
pub(crate) mod commands;
mod drawing;
mod drawn;
mod floating;
mod grid_view;
mod guest_talk;
mod hand;
mod header;
mod laser;
mod links;
mod notes;
mod now;
mod options;
mod pointer;
mod pointing;
mod pulling;
mod role;
mod seen;
mod shared;
mod slide_view;
mod speaker;
mod strip;
mod talk_view;
#[cfg(test)]
mod tests;
mod thumb;
mod title;
mod toolbox;
mod tools;
mod touch;
mod windows;
mod writing;

/// A talk that goes on.
pub(crate) struct Presentation {
    name: SharedString,
    deck: Deck,
    show: Show,
    watch: Stopwatch,
    hand: Hand,
    others: Others,
    desk: Desk,
    ink: Ink,
    /// How many slides of the grid are beside each other.
    columns: usize,
    /// Where the grid was opened, or a number typed. Nobody else has to see that.
    asked_in: Part,
    /// Whose talk it is.
    role: Role,
    is_over: bool,
    /// For those who show it to others.
    shared: shared::Shared,
    /// Dropped with this, which lets the screen go dark again.
    _awake: Task<(Option<Awake>, Option<ActivityGuard>)>,
}

/// What the tab has to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TalkStep {
    /// The tab shows the speaker view from now on.
    Began,
    /// The speaker wants to see that tab.
    SpeakerWanted,
    /// The tab shows the document again.
    Ended,
}

impl EventEmitter<TalkStep> for Presentation {}

impl Presentation {
    /// Begins a talk with a slide. The slides go to another screen, if there is one.
    pub(crate) fn start(
        name: SharedString,
        deck: Deck,
        ink: Ink,
        slide: usize,
        window: &Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let home = window.display(cx).map(|it| it.id());
        let mut displays = cx.displays().into_iter().map(|it| it.id());
        let elsewhere = displays.find(|it| home.is_some_and(|home| home != *it));
        let opener = window.window_handle();
        let this = cx.new(|cx| {
            let role = Role::Speaker(Stage {
                opener,
                home,
                slides: None,
                _closed: Self::follow_windows(cx),
            });
            let watch = Stopwatch::start(cx.background_executor().now());
            Self::new(name, deck, ink, slide, watch, role, cx)
        });
        this.update(cx, |this, cx| {
            this.open_slides(elsewhere.or(home), cx);
            this.tell(cx);
            this.leave_sight(cx);
        });
        this
    }

    fn new(
        name: SharedString,
        deck: Deck,
        ink: Ink,
        slide: usize,
        watch: Stopwatch,
        role: Role,
        cx: &App,
    ) -> Self {
        Self {
            name,
            show: Show::new(slide, deck.pages().len()),
            deck,
            watch,
            hand: Hand::default(),
            others: Others::default(),
            desk: tools::last_desk(cx),
            ink,
            columns: 1,
            asked_in: Part::default(),
            role,
            is_over: false,
            shared: shared::Shared::default(),
            _awake: stay_awake(cx),
        }
    }

    /// The slide that is on.
    pub(crate) const fn slide(&self) -> usize {
        self.show.slide()
    }

    /// What was drawn, so that the next talk about the document has it as well.
    pub(crate) fn ink(&self) -> Ink {
        self.ink.clone()
    }

    /// The file has changed. The talk goes on with the new state.
    pub(crate) fn renew(&mut self, deck: Deck, cx: &mut Context<Self>) {
        self.rest_guest(cx);
        self.show.resize(deck.pages().len());
        self.deck = deck;
        self.leave_sight(cx);
        cx.emit(TalkNews::Deck);
        self.tell(cx);
        cx.notify();
    }

    fn go(&mut self, way: Move, cx: &mut Context<Self>) {
        self.obey(TalkCommand::Go(way), cx);
    }

    fn go_to(&mut self, slide: usize, cx: &mut Context<Self>) {
        self.obey(TalkCommand::GoTo(slide), cx);
    }

    fn digit(&mut self, digit: u8, part: Part, cx: &mut Context<Self>) {
        self.asked_in = part;
        self.obey(TalkCommand::Digit(digit), cx);
    }

    /// Opens or closes the grid here. One that is open elsewhere comes here.
    fn toggle_grid(&mut self, part: Part, cx: &mut Context<Self>) {
        let is_open = matches!(self.show.scene(), Scene::Grid { .. });
        if std::mem::replace(&mut self.asked_in, part) == part || !is_open {
            self.obey(TalkCommand::ToggleGrid, cx);
        }
        cx.notify();
    }

    /// The only way to another slide or scene, whoever wants it.
    fn obey(&mut self, command: TalkCommand, cx: &mut Context<Self>) {
        self.change(cx, |show| show.obey(command));
    }

    fn change(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Show)) {
        if self.role.is_guest() {
            return self.wish(cx, change);
        }
        let before = self.stand();
        change(&mut self.show);
        let now = self.stand();
        if before.slide != now.slide {
            // The dot comes back when the pointer moves, and does not mark what nobody meant.
            self.hold(self.hand.tool, cx);
            self.rest_guest(cx);
            self.tell(cx);
        }
        if before != now {
            self.leave_sight(cx);
        }
        cx.notify();
    }

    /// Takes away what is in front of the slide. With nothing left, it ends the talk, but not
    /// from the tab: there Escape is pressed for many reasons.
    fn leave(&mut self, part: Part, cx: &mut Context<Self>) {
        if self.show.scene() == Scene::Slide && self.hand.tool != Tool::Pointer {
            // The first press only puts the tool away.
            self.hold(Tool::Pointer, cx);
        } else if self.role.is_guest() {
            return self.wish(cx, |show| {
                show.leave();
            });
        } else if self.show.leave() == Leaving::Ends && part == Part::Audience {
            self.end(cx);
        }
        cx.notify();
    }

    pub(crate) fn end(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.is_over, true) {
            return;
        }
        if let Some(window) = self.role.stage_mut().and_then(|it| it.slides.take()) {
            close(window, cx);
        }
        Self::fall_silent(cx);
        cx.emit(TalkStep::Ended);
    }
}

/// Keeps the screen on, and the computer from sleeping.
fn stay_awake(cx: &App) -> Task<(Option<Awake>, Option<ActivityGuard>)> {
    let reason = "A presentation is shown";
    let sleep = cx.prevent_idle_sleep(reason);
    // Tests have no business with the desktop they run on.
    let screen = (!cfg!(test)).then(|| cx.background_spawn(async move { keep_awake(reason) }));
    cx.spawn(async move |_| {
        let screen = match screen {
            Some(screen) => screen.await.map(Some),
            None => Ok(None),
        };
        let sleep = sleep.await;
        if let Err(error) = &screen {
            log::warn!("the screen may go dark during the talk: {error}");
        }
        if let Err(error) = &sleep {
            log::info!("the computer may sleep during the talk: {error:#}");
        }
        (screen.unwrap_or_default(), sleep.ok())
    })
}
