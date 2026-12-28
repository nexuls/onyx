//! [`TalkCommand`]: everything that changes where a talk stands. Keys, buttons and clicks all
//! become one of these, so there is only one way in.

use super::{Move, Shade, Show};

/// What somebody wants of a talk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TalkCommand {
    /// Through the slides, or through the grid while that is open.
    Go(Move),
    /// To a slide, counted from 0. What is in front of it goes away.
    GoTo(usize),
    /// One more digit of the number of a slide.
    Digit(u8),
    /// To the number that was typed, or to what is chosen in the grid. Without either it
    /// goes on, as some remote controls send Enter.
    Enter,
    /// Empties the screen, or shows the slide again.
    ToggleEmpty(Shade),
    /// Opens or closes the grid.
    ToggleGrid,
}

impl Show {
    /// Does it.
    pub fn obey(&mut self, command: TalkCommand) {
        match command {
            TalkCommand::Go(way) => self.go(way),
            TalkCommand::GoTo(slide) => self.go_to(slide),
            TalkCommand::Digit(digit) => self.digit(digit),
            TalkCommand::Enter => self.enter(),
            TalkCommand::ToggleEmpty(shade) => self.toggle_empty(shade),
            TalkCommand::ToggleGrid => self.toggle_grid(),
        }
    }
}
