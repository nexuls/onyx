//! What a guest reads. The page in the browser says the same in `web/page/js/words.js`.

use std::time::Instant;

use onyx_guests::talk::{Action, Deed, Outcome, Sorry};
use onyx_guests::{Gone, NotMet, Stage};

use super::{Phase, Visiting};

/// Why the visit is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// The guest has gone.
    Left,
    /// The speaker has ended it.
    Over,
    Refused,
    Removed,
    Full,
    Closed,
    /// The other Onyx is older or newer.
    OtherVersion,
    NoMeetingPoint,
    NoNetwork,
}

impl From<Sorry> for End {
    fn from(why: Sorry) -> Self {
        match why {
            Sorry::Refused => Self::Refused,
            Sorry::Removed => Self::Removed,
            Sorry::Full => Self::Full,
            Sorry::Closed => Self::Closed,
            // Whoever is not known knocks again, so nobody reads the second one.
            Sorry::Over | Sorry::Unknown => Self::Over,
            Sorry::OtherVersion(_) => Self::OtherVersion,
        }
    }
}

/// What stands on the page while there are no slides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Page {
    pub(super) title: &'static str,
    pub(super) more: &'static str,
    /// The button that begins again, if that can help.
    pub(super) again: Option<&'static str>,
}

const fn page(title: &'static str, more: &'static str, again: Option<&'static str>) -> Page {
    Page { title, more, again }
}

impl Visiting {
    /// `None` while the code and the name are asked for.
    pub(super) fn page(&self) -> Option<Page> {
        match &self.phase {
            Phase::Outside => None,
            Phase::Over(end) => Some(over(*end)),
            Phase::On(visit) => Some(match visit.lost {
                Some(Gone::Nobody) => page(
                    "Nobody presents with this code",
                    "Check the code. If the speaker has only lost the connection, this goes on \
                     by itself.",
                    None,
                ),
                Some(Gone::NotMet(why)) => not_met(why),
                Some(Gone::Broken | Gone::Over | Gone::Full) | None => {
                    if matches!(visit.guest.stage(), Stage::AtDoor) {
                        page(
                            "Waiting for the speaker",
                            "They have been asked to let you in.",
                            None,
                        )
                    } else {
                        page("Connecting", "This can take a few seconds.", None)
                    }
                }
            }),
        }
    }

    /// What the guest should know at once: that nothing goes on, or that the last act has
    /// come to nothing.
    pub(super) fn trouble(&self, now: Instant) -> Option<&'static str> {
        let (seat, is_in) = self.seat()?;
        if !is_in {
            return Some("Connection lost. Reconnecting");
        }
        if self.is_waiting_long(now) {
            return Some("Waiting for the speaker’s computer");
        }
        match seat.outcome()? {
            Outcome::Done => None,
            Outcome::NotDrawn => Some("The slide was changed, but it cannot be drawn."),
            Outcome::Late => Some("The slide had just changed, so nothing was done."),
            Outcome::NotYours => Some("You have no control any more."),
            Outcome::NoSuchSlide => Some("There is no such slide any more."),
        }
    }
}

const fn over(end: End) -> Page {
    let again = Some("Ask again");
    match end {
        End::Left => page(
            "You have left",
            "The speaker has to let you in again if you come back.",
            again,
        ),
        End::Over => page("The presentation is over", "You can close this tab.", None),
        End::Refused => page(
            "The speaker did not let you in",
            "You can ask again if that was a mistake.",
            again,
        ),
        End::Removed => page(
            "The speaker has ended your visit",
            "You can ask to join again.",
            again,
        ),
        End::Full => page(
            "The presentation is full",
            "There is room again when somebody leaves.",
            again,
        ),
        End::Closed => page(
            "Nobody else can join",
            "The speaker has closed the door. Ask them to open it.",
            again,
        ),
        End::OtherVersion => page(
            "This Onyx does not fit the speaker’s",
            "One of the two is older. Both need the same version.",
            None,
        ),
        End::NoMeetingPoint => page(
            "No meeting point is set",
            "Paste the whole link instead of the code, or enter the address of the meeting \
             point in the settings, under Preview.",
            None,
        ),
        End::NoNetwork => page(
            "There is no network for Onyx",
            "The system does not let Onyx use it.",
            Some("Try again"),
        ),
    }
}

const fn not_met(why: NotMet) -> Page {
    match why {
        NotMet::Silent => page(
            "The meeting point does not answer",
            "Check your connection to the internet. This goes on by itself.",
            None,
        ),
        NotMet::Strange => page(
            "There is no meeting point for this version of Onyx",
            "Paste the whole link of the speaker, or check the address in the settings, under \
             Preview.",
            None,
        ),
        NotMet::Busy => page(
            "The meeting point has too much to do",
            "It is tried again by itself.",
            None,
        ),
    }
}

/// What a guest did last.
pub(super) fn deed(deed: &Deed) -> String {
    let did = match deed.action {
        Action::Next => "went to the next slide",
        Action::Back => "went back",
        Action::First => "went to the first slide",
        Action::Last => "went to the last slide",
        Action::Black => "made the screen black",
        Action::White => "made the screen white",
        Action::Slide => "showed the slide again",
        Action::GoTo(slide) => {
            return format!("{} went to slide {}", deed.who, slide.saturating_add(1));
        }
    };
    format!("{} {did}", deed.who)
}

/// The speaker in the list, where everybody has to see who that is.
pub(super) fn speaker(name: &str) -> String {
    if name == "Host" {
        name.to_owned()
    } else {
        format!("{name} (host)")
    }
}
