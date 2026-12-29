//! [`Show`]: where a talk stands: the slide, and what is in front of it (PRV-14).

pub use self::command::TalkCommand;
pub use self::stopwatch::Stopwatch;

mod command;
mod stopwatch;
#[cfg(test)]
mod tests;

/// A talk with at least one slide. Slides are counted from 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Show {
    slide: usize,
    count: usize,
    scene: Scene,
    /// The digits of a number that is not complete yet, as people count.
    typed: Option<usize>,
}

/// What there is to see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// The slide.
    Slide,
    /// Nothing, so that everybody looks at the speaker.
    Empty(Shade),
    /// All slides, to choose one.
    Grid {
        /// The one that Enter would take.
        chosen: usize,
    },
}

/// The colour of an empty screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    /// For dark rooms.
    Black,
    /// For bright ones.
    White,
}

/// A way through the slides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// To the next one.
    On,
    /// To the one before.
    Back,
    /// To the one below, where there are this many beside each other.
    Down(usize),
    /// To the one above.
    Up(usize),
    /// To the first one.
    First,
    /// To the last one.
    Last,
}

/// What Escape has done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    /// It took something away, and the talk goes on.
    GoesOn,
    /// There was nothing left but the slide.
    Ends,
}

impl Show {
    /// Begins at a slide, or at the last one if there are fewer.
    #[must_use]
    pub fn new(slide: usize, count: usize) -> Self {
        let count = count.max(1);
        Self {
            slide: slide.min(count - 1),
            count,
            scene: Scene::Slide,
            typed: None,
        }
    }

    /// The slide that is on, or will be when nothing is in front of it any more.
    #[must_use]
    pub const fn slide(&self) -> usize {
        self.slide
    }

    /// The one after it.
    #[must_use]
    pub fn next(&self) -> Option<usize> {
        Some(self.slide + 1).filter(|next| *next < self.count)
    }

    /// How many there are.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.count
    }

    /// What there is to see.
    #[must_use]
    pub const fn scene(&self) -> Scene {
        self.scene
    }

    /// The number that is being typed.
    #[must_use]
    pub const fn typed(&self) -> Option<usize> {
        self.typed
    }

    /// The file has another number of slides now.
    pub fn resize(&mut self, count: usize) {
        self.count = count.max(1);
        self.slide = self.slide.min(self.count - 1);
        if let Scene::Grid { chosen } = &mut self.scene {
            *chosen = (*chosen).min(self.count - 1);
        }
    }

    /// Goes through the slides, or through the grid while that is open.
    /// Somebody else has gone to this slide. Whoever chooses one among all, or types a number,
    /// can go on with that.
    pub fn slip(&mut self, slide: usize) {
        self.slide = slide.min(self.count - 1);
    }

    fn go(&mut self, way: Move) {
        self.typed = None;
        if let Scene::Grid { chosen } = self.scene {
            let chosen = self.beside(chosen, way);
            self.scene = Scene::Grid { chosen };
            return;
        }
        let way = match way {
            Move::Down(_) => Move::On,
            Move::Up(_) => Move::Back,
            Move::On | Move::Back | Move::First | Move::Last => way,
        };
        self.go_to(self.beside(self.slide, way));
    }

    /// Goes to a slide, and takes away what is in front of it.
    fn go_to(&mut self, slide: usize) {
        *self = Self::new(slide, self.count);
    }

    fn beside(&self, from: usize, way: Move) -> usize {
        let last = self.count - 1;
        match way {
            Move::On => (from + 1).min(last),
            Move::Back => from.saturating_sub(1),
            // There may be nothing below or above.
            Move::Down(columns) => Some(from + columns)
                .filter(|it| *it <= last)
                .unwrap_or(from),
            Move::Up(columns) => from.checked_sub(columns).unwrap_or(from),
            Move::First => 0,
            Move::Last => last,
        }
    }

    /// Takes one more digit of the number of a slide.
    fn digit(&mut self, digit: u8) {
        let before = self.typed.unwrap_or(0);
        let typed = before.saturating_mul(10).saturating_add(digit.into());
        // No document has more slides than that, and it has to fit on the screen.
        self.typed = Some(typed.min(99_999)).filter(|it| *it > 0);
    }

    /// Goes to the number that was typed, or to what is chosen in the grid. Without either
    /// it goes on, as some remote controls send Enter.
    fn enter(&mut self) {
        match (self.typed, self.scene) {
            // People count from one.
            (Some(typed), _) => self.go_to(typed - 1),
            (None, Scene::Grid { chosen }) => self.go_to(chosen),
            (None, Scene::Slide | Scene::Empty(_)) => self.go(Move::On),
        }
    }

    /// Empties the screen, or shows the slide again.
    fn toggle_empty(&mut self, shade: Shade) {
        self.typed = None;
        self.scene = if self.scene == Scene::Empty(shade) {
            Scene::Slide
        } else {
            Scene::Empty(shade)
        };
    }

    /// Opens or closes the grid.
    fn toggle_grid(&mut self) {
        self.typed = None;
        self.scene = match self.scene {
            Scene::Grid { .. } => Scene::Slide,
            Scene::Slide | Scene::Empty(_) => Scene::Grid { chosen: self.slide },
        };
    }

    /// Takes away the number or the grid. An empty screen does not hold up the end.
    pub fn leave(&mut self) -> Leaving {
        if self.typed.take().is_some() {
            return Leaving::GoesOn;
        }
        match self.scene {
            Scene::Grid { .. } => {
                self.scene = Scene::Slide;
                Leaving::GoesOn
            }
            Scene::Slide | Scene::Empty(_) => Leaving::Ends,
        }
    }
}
