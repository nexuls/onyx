//! [`TalkHandle`]: a talk for those outside of this slice, who show it to somebody in another
//! place and let them control it (TLK-02).
//!
//! They hear what the audience sees, and only when it sees it. What they bring along, such as
//! a list of guests, stands in the speaker view, but this slice does not know what it is.

use std::time::Duration;

use gpui_kit::{AnyView, App, Context, Entity, EventEmitter, Subscription, Task};
use onyx_preview::{Deck, Scene, Shade, Show, TalkCommand};

use super::{Presentation, TalkStep};

/// A window that waits longer for a frame is not in sight: it is covered, or on another
/// workspace. The system draws those once in a second, or never. Nobody sees the slide there,
/// so nobody has to wait for it.
const FRAME: Duration = Duration::from_millis(100);
/// The same for the picture of a slide, which can take long in a window that is in sight.
const PICTURE: Duration = Duration::from_secs(2);

/// What a slide needs before the audience can see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Needs {
    /// The window has to be drawn.
    Frame,
    /// Its picture has to be made.
    Picture,
}

/// A talk that goes on, or has ended meanwhile.
#[derive(Clone)]
pub struct TalkHandle(pub(super) Entity<Presentation>);

/// A slide, or an empty screen in front of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stand {
    /// Counted from 0.
    pub slide: usize,
    /// The colour of the screen, if it is empty.
    pub empty: Option<Shade>,
}

impl Stand {
    pub(super) const fn of(show: &Show) -> Self {
        let empty = match show.scene() {
            Scene::Empty(shade) => Some(shade),
            Scene::Slide | Scene::Grid { .. } => None,
        };
        let slide = show.slide();
        Self { slide, empty }
    }
}

/// What happens in a talk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TalkNews {
    /// It has left what the audience sees, and something else is on its way.
    Leaves,
    /// The audience sees this. It is said again after each [`TalkHandle::go`], also if that
    /// has changed nothing.
    Seen {
        /// What it sees.
        stand: Stand,
        /// `false` if the slide cannot be drawn, and it is told so.
        is_drawn: bool,
    },
    /// The time was stopped, set back, or goes on.
    Time,
    /// What is drawn on the slides is something else, or a laser has moved. This is said very
    /// often. See [`TalkHandle::drawn`].
    Drawn,
    /// The file has changed. All slides may look different.
    Deck,
}

/// Where the panel of others stands in the speaker view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelPlace {
    /// Above the notes. It is left out where there is no room for notes.
    AboveNotes,
    /// The same, but it is always shown, since somebody waits for an answer.
    Urgent,
    /// Instead of the notes, with all the room there is.
    InsteadOfNotes,
}

impl EventEmitter<TalkNews> for Presentation {}

/// What others have added to the speaker view, and what the audience has got to see.
#[derive(Default)]
pub(super) struct Shared {
    /// In the line above.
    pub(super) button: Option<AnyView>,
    /// Beside the slide.
    pub(super) panel: Option<(AnyView, PanelPlace)>,
    /// Over the slide in the speaker view.
    pub(super) banner: Option<AnyView>,
    /// `None` while something is on its way.
    seen: Option<Stand>,
    /// What it needs next. It does not wait for that for ever.
    waiting: Option<(Needs, Task<()>)>,
}

impl Presentation {
    /// What the audience sees, or will see in a moment. How the speaker looks for a slide is
    /// nobody's business.
    pub(super) const fn stand(&self) -> Stand {
        Stand::of(&self.show)
    }

    /// Something else is on its way to the audience.
    pub(super) fn leave_sight(&mut self, cx: &mut Context<Self>) {
        self.shared.seen = None;
        self.wait_for(Needs::Frame, cx);
        cx.emit(TalkNews::Leaves);
    }

    /// Counts what is on its way as seen after a while, whatever becomes of this.
    pub(super) fn wait_for(&mut self, needs: Needs, cx: &Context<Self>) {
        let most = match needs {
            Needs::Frame => FRAME,
            Needs::Picture => PICTURE,
        };
        let waiting = cx.spawn(async move |talk, cx| {
            cx.background_executor().timer(most).await;
            let _ = talk.update(cx, |talk: &mut Self, cx| {
                log::debug!("nobody sees the slides now: no {needs:?} in {most:?}");
                talk.saw(talk.stand(), true, cx);
            });
        });
        self.shared.waiting = Some((needs, waiting));
    }

    /// The picture is there, and a frame would show it.
    pub(super) fn has_picture(&mut self, cx: &Context<Self>) {
        if matches!(self.shared.waiting, Some((Needs::Picture, _))) {
            self.wait_for(Needs::Frame, cx);
        }
    }

    pub(super) const fn is_seen(&self) -> bool {
        self.shared.seen.is_some()
    }

    /// The audience sees this. It may be out of date already.
    pub(super) fn saw(&mut self, stand: Stand, is_drawn: bool, cx: &mut Context<Self>) {
        if stand == self.stand() && !self.is_seen() {
            self.shared.seen = Some(stand);
            self.shared.waiting = None;
            cx.emit(TalkNews::Seen { stand, is_drawn });
        }
    }
}

impl TalkHandle {
    pub(crate) const fn new(talk: Entity<Presentation>) -> Self {
        Self(talk)
    }

    /// What the audience sees, or will see in a moment.
    #[must_use]
    pub fn stand(&self, cx: &App) -> Stand {
        self.0.read(cx).stand()
    }

    /// Whether it sees that already.
    #[must_use]
    pub fn is_seen(&self, cx: &App) -> bool {
        self.0.read(cx).is_seen()
    }

    /// The slides.
    #[must_use]
    pub fn deck(&self, cx: &App) -> Deck {
        self.0.read(cx).deck.clone()
    }

    /// How long it goes on, and whether that is being counted.
    #[must_use]
    pub fn time(&self, cx: &App) -> (Duration, bool) {
        let watch = self.0.read(cx).watch;
        let now = cx.background_executor().now();
        (watch.passed(now), watch.is_running())
    }

    /// Goes there, as if the speaker had. [`TalkNews::Seen`] tells when it is done.
    pub fn go(&self, to: Stand, cx: &mut App) {
        self.0.update(cx, |talk, cx| {
            let is_there = talk.stand() == to && talk.is_seen();
            // Also takes the grid away that may be in front of it.
            talk.change(cx, |show| {
                show.obey(TalkCommand::GoTo(to.slide));
                if let Some(shade) = to.empty {
                    show.obey(TalkCommand::ToggleEmpty(shade));
                }
            });
            if is_there {
                talk.shared.seen = None;
                talk.saw(to, true, cx);
            }
        });
    }

    /// Adds a button to the line above the speaker view.
    pub fn set_button(&self, button: AnyView, cx: &mut App) {
        self.0.update(cx, |talk, cx| {
            talk.shared.button = Some(button);
            cx.notify();
        });
    }

    /// Puts something beside the slide in the speaker view, or takes it away.
    pub fn set_panel(&self, panel: Option<(AnyView, PanelPlace)>, cx: &mut App) {
        self.0.update(cx, |talk, cx| {
            talk.shared.panel = panel;
            cx.notify();
        });
    }

    /// Puts something over the slide in the speaker view, which the audience never sees. It
    /// may be empty most of the time.
    pub fn set_banner(&self, banner: AnyView, cx: &mut App) {
        self.0.update(cx, |talk, cx| {
            talk.shared.banner = Some(banner);
            cx.notify();
        });
    }

    /// Hears what happens.
    pub fn on_news<T: 'static>(
        &self,
        cx: &mut Context<T>,
        mut hear: impl FnMut(&mut T, TalkNews, &mut Context<T>) + 'static,
    ) -> Subscription {
        cx.subscribe(&self.0, move |this, _, news: &TalkNews, cx| {
            hear(this, *news, cx);
        })
    }

    /// Hears that it has ended.
    pub fn on_end<T: 'static>(
        &self,
        cx: &mut Context<T>,
        mut end: impl FnMut(&mut T, &mut Context<T>) + 'static,
    ) -> Subscription {
        cx.subscribe(&self.0, move |this, _, step: &TalkStep, cx| {
            if *step == TalkStep::Ended {
                end(this, cx);
            }
        })
    }
}
