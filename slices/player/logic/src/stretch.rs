//! [`Stretch`]: makes sound longer or shorter without changing its pitch (PLY-04).
//!
//! It puts short pieces of the sound one after the other, a little further apart in the film
//! than they are heard. Each piece is looked for near its place where it goes on best from
//! the one before, and both are blended. At normal speed the next piece is exactly what
//! follows, so the sound stays as it is, and the speed can change at any moment.

/// A moment of sound for the left and the right ear.
pub(crate) type Frame = [f32; 2];

/// Frames in a second, everywhere in here.
pub(crate) const RATE: f64 = 48_000.0;

/// The length of a piece: 21 ms. Shorter ones cut deep voices, longer ones echo.
pub(crate) const HOP: usize = 1024;

/// How far a piece may be from its place, which is one swing of the deepest voice.
const SEARCH: usize = 480;

/// First only every so many frames are compared.
const COARSE: usize = 4;

pub(crate) struct Stretch {
    /// What was not used up yet.
    input: Vec<Frame>,
    /// The place in the film of its first frame, in seconds.
    first: f64,
    /// Where the piece ends that was heard last.
    follow: usize,
    /// Where the next one should begin.
    ideal: f64,
    /// What would go on from the last piece.
    tail: Vec<Frame>,
    /// How much of the input is real, once it has ended.
    end: Option<usize>,
}

impl Stretch {
    pub(crate) const fn new(from: f64) -> Self {
        Self {
            input: Vec::new(),
            first: from,
            follow: 0,
            ideal: 0.0,
            tail: Vec::new(),
            end: None,
        }
    }

    pub(crate) fn push(&mut self, frames: &[Frame]) {
        self.input.extend_from_slice(frames);
    }

    /// Nothing more comes.
    pub(crate) fn finish(&mut self) {
        if self.end.is_none() {
            self.end = Some(self.input.len());
        }
    }

    /// Too little is there for the next piece.
    pub(crate) fn is_hungry(&self) -> bool {
        self.end.is_none() && self.input.len() < self.needed()
    }

    /// Everything was heard.
    pub(crate) fn is_over(&self) -> bool {
        self.end.is_some_and(|end| self.follow >= end)
    }

    /// The place in the film that is heard next.
    pub(crate) fn place(&self) -> f64 {
        self.first + frames(self.follow) / RATE
    }

    /// Leaves out what comes before this place. It never goes back.
    pub(crate) fn skip_to(&mut self, place: f64) {
        let left_out = (place - self.place()) * RATE;
        if left_out < 1.0 {
            return;
        }
        let from = self.follow + whole(left_out);
        let there = from.min(self.input.len());
        self.input.drain(..there);
        self.first += frames(there) / RATE;
        self.end = self.end.map(|end| end.saturating_sub(there));
        // The rest is on its way, and has to be left out too.
        self.follow = from - there;
        self.ideal = frames(self.follow);
        self.tail.clear();
    }

    fn needed(&self) -> usize {
        self.follow.max(whole(self.ideal)) + SEARCH + 2 * HOP
    }

    /// The next piece, and the place where it begins. `None` while it is hungry or over.
    pub(crate) fn next(&mut self, speed: f64, piece: &mut Vec<Frame>) -> Option<f64> {
        if self.is_hungry() || self.is_over() {
            return None;
        }
        let needed = self.needed();
        if self.input.len() < needed {
            self.input.resize(needed, [0.0; 2]);
        }
        let is_normal = (speed - 1.0).abs() < 1e-6;
        let start = if is_normal || self.tail.is_empty() {
            self.follow
        } else {
            self.best()
        };
        piece.clear();
        let new = &self.input[start..start + HOP];
        if self.tail.is_empty() {
            piece.extend_from_slice(new);
        } else {
            let blended = self.tail.iter().zip(new).enumerate();
            piece.extend(blended.map(|(at, (old, new))| {
                let part = blend(at);
                [0, 1].map(|ear| old[ear] + (new[ear] - old[ear]) * part)
            }));
        }
        let place = self.first + frames(start) / RATE;
        self.follow = start + HOP;
        self.tail.clear();
        self.tail
            .extend_from_slice(&self.input[self.follow..self.follow + HOP]);
        self.ideal = if is_normal {
            frames(self.follow)
        } else {
            self.ideal + frames(HOP) * speed
        };
        self.forget();
        Some(place)
    }

    /// Where the sound goes on best from the last piece, near the ideal place.
    fn best(&self) -> usize {
        let middle = whole(self.ideal);
        let likeness = |start: usize, step: usize| {
            let (mut both, mut energy) = (0.0_f32, 1e-9_f32);
            let new = &self.input[start..start + HOP];
            for (old, new) in self.tail.iter().zip(new).step_by(step) {
                let (old, new) = (old[0] + old[1], new[0] + new[1]);
                both += old * new;
                energy += new * new;
            }
            both / energy.sqrt()
        };
        let best_of = |range: std::ops::RangeInclusive<usize>, step: usize, skip: usize| {
            let places = range.step_by(step).map(|at| (at, likeness(at, skip)));
            places.max_by(|a, b| a.1.total_cmp(&b.1)).map(|(at, _)| at)
        };
        let range = middle.saturating_sub(SEARCH)..=middle + SEARCH;
        let near = best_of(range.clone(), COARSE, 2 * COARSE).unwrap_or(middle);
        let fine = near.saturating_sub(COARSE).max(*range.start())..=near + COARSE;
        let last = *range.end();
        best_of(*fine.start()..=(*fine.end()).min(last), 1, 2).unwrap_or(near)
    }

    /// Lets go of what no piece can need any more.
    fn forget(&mut self) {
        let kept = whole(self.ideal).saturating_sub(SEARCH).min(self.follow);
        // Moving the rest costs more than keeping a little.
        if kept < 8 * HOP {
            return;
        }
        self.input.drain(..kept);
        self.first += frames(kept) / RATE;
        self.follow -= kept;
        self.ideal -= frames(kept);
        self.end = self.end.map(|end| end.saturating_sub(kept));
    }
}

/// How much of the new piece is heard, from nothing to all of it, without a bend.
fn blend(at: usize) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "a piece has 1024 frames")]
    let part = at as f32 / HOP as f32;
    part * part * (3.0 - 2.0 * part)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "that is a thousand years of sound"
)]
pub(crate) const fn frames(count: usize) -> f64 {
    count as f64
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "less than nothing becomes nothing"
)]
fn whole(count: f64) -> usize {
    count.round() as usize
}

#[cfg(test)]
mod tests;
