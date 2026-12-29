//! [`Role`]: whose talk this is.
//!
//! A guest has the same view as the speaker, but nothing that they do changes it. It only
//! becomes a [`Wish`], and the view changes when the speaker's computer says so (TLK-07).

use gpui_kit::{AnyWindowHandle, Context, DisplayId, EventEmitter, SharedString, Subscription};
use onyx_preview::{Deck, Scene, Show, TalkCommand};

use super::Presentation;
use super::hand::Hand;
use super::shared::Stand;

pub(super) enum Role {
    /// It is given here.
    Speaker(Stage),
    /// Somebody else gives it.
    Guest(Seat),
}

/// The windows of a speaker.
pub(super) struct Stage {
    /// Where it was started. Without that window there is no app any more.
    pub(super) opener: AnyWindowHandle,
    /// The screen that the speaker looks at.
    pub(super) home: Option<DisplayId>,
    /// The window with the slides, once it is open.
    pub(super) slides: Option<AnyWindowHandle>,
    pub(super) _closed: Subscription,
}

/// What a guest was told last.
pub(super) struct Seat {
    /// What the audience sees.
    pub(super) stand: Stand,
    /// Without control, a guest only watches.
    pub(super) has_control: bool,
    /// Whether the speaker's computer would draw for them.
    pub(super) may_draw: bool,
}

/// A guest with control would like everybody to see this.
pub(super) struct Wish(pub(super) Stand);

impl EventEmitter<Wish> for Presentation {}

impl Role {
    pub(super) const fn is_guest(&self) -> bool {
        matches!(self, Self::Guest(_))
    }

    /// Whether whoever looks at this may go to another slide.
    pub(super) const fn may_choose(&self) -> bool {
        match self {
            Self::Speaker(_) => true,
            Self::Guest(seat) => seat.has_control,
        }
    }

    /// Whether whoever looks at this may do something on the slide.
    pub(super) const fn may_draw(&self) -> bool {
        match self {
            Self::Speaker(_) => true,
            Self::Guest(seat) => seat.has_control && seat.may_draw,
        }
    }

    pub(super) const fn stage(&self) -> Option<&Stage> {
        match self {
            Self::Speaker(stage) => Some(stage),
            Self::Guest(_) => None,
        }
    }

    pub(super) const fn stage_mut(&mut self) -> Option<&mut Stage> {
        match self {
            Self::Speaker(stage) => Some(stage),
            Self::Guest(_) => None,
        }
    }
}

impl Presentation {
    /// Asks for what the change would lead to. Only what nobody else sees is done at once:
    /// looking at all slides, and typing a number.
    pub(super) fn wish(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Show)) {
        let Role::Guest(seat) = &self.role else {
            return;
        };
        if !seat.has_control {
            return;
        }
        let is_grid = |show: &Show| matches!(show.scene(), Scene::Grid { .. });
        let mut show = self.show.clone();
        change(&mut show);
        let wanted = Stand::of(&show);
        if is_grid(&show) || wanted == seat.stand {
            self.show = show;
        } else {
            // Going back from all slides is no wish, also if the screen is empty behind them.
            let is_back = is_grid(&self.show) && wanted.slide == seat.stand.slide;
            self.show = shows(seat.stand, self.show.count());
            if !is_back {
                cx.emit(Wish(wanted));
            }
        }
        cx.notify();
    }

    /// What to say about a slide that has not come yet.
    pub(super) fn missing(&self) -> Option<SharedString> {
        let Deck::Received(slides) = &self.deck else {
            return None;
        };
        let slide = self.slide();
        (!slides.has(slide)).then(|| format!("Slide {} is on its way", slide + 1).into())
    }

    /// The speaker's computer says where the talk stands.
    pub(super) fn follow(&mut self, seat: Seat, cx: &mut Context<Self>) {
        let is_searching = matches!(self.show.scene(), Scene::Grid { .. });
        let slide = self.slide();
        if seat.has_control && is_searching {
            // They go on looking for a slide, whatever happens meanwhile.
            self.show.slip(seat.stand.slide);
        } else if Stand::of(&self.show) != seat.stand || is_searching || !seat.has_control {
            self.show = shows(seat.stand, self.show.count());
        }
        self.role = Role::Guest(seat);
        if !self.role.may_draw() {
            self.hand = Hand::default();
        } else if self.slide() != slide {
            self.hand = Hand::with(self.hand.tool);
        }
        cx.notify();
    }
}

/// A show that stands there.
pub(super) fn shows(stand: Stand, count: usize) -> Show {
    let mut show = Show::new(stand.slide, count);
    if let Some(shade) = stand.empty {
        show.obey(TalkCommand::ToggleEmpty(shade));
    }
    show
}
