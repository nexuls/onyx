//! [`Ink`]: what was drawn on the slides during a talk (PRV-14).
//!
//! It is not a part of the file and is never saved. It stays until it is cleared, or until
//! the document is closed.

use std::collections::BTreeMap;
use std::sync::Arc;

pub use mark::{Form, LINE, Mark, Pen, Shape, Spot};

mod mark;
mod near;
#[cfg(test)]
mod tests;

/// Steps back that are kept for each slide.
const STEPS: usize = 100;

/// The marks of a slide, from the lowest to the uppermost. A view can tell by the pointer
/// whether it has painted them already.
pub type Marks = Arc<Vec<Arc<Mark>>>;

/// What is drawn on each slide, and what was there before.
#[derive(Clone, Debug, Default)]
pub struct Ink(BTreeMap<usize, Sheet>);

#[derive(Clone, Debug, Default)]
struct Sheet {
    now: Marks,
    before: Vec<Marks>,
    /// What was taken back.
    after: Vec<Marks>,
}

impl Sheet {
    fn change(&mut self, change: impl FnOnce(&mut Vec<Arc<Mark>>)) {
        let mut marks = Vec::clone(&self.now);
        change(&mut marks);
        if self.before.len() == STEPS {
            self.before.remove(0);
        }
        self.before
            .push(std::mem::replace(&mut self.now, Arc::new(marks)));
        self.after.clear();
    }
}

impl Ink {
    /// What is on a slide.
    #[must_use]
    pub fn on(&self, slide: usize) -> Marks {
        self.0
            .get(&slide)
            .map_or_else(Marks::default, |sheet| Arc::clone(&sheet.now))
    }

    /// The slides that something was drawn on. It may be gone already.
    pub fn slides(&self) -> impl Iterator<Item = (usize, &Marks)> {
        self.0.iter().map(|(slide, sheet)| (*slide, &sheet.now))
    }

    /// Shows what was drawn elsewhere, where the steps back are known as well.
    pub fn show(&mut self, slide: usize, marks: Marks) {
        self.0.entry(slide).or_default().now = marks;
    }

    /// Whether nothing is drawn on any slide.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.values().all(|sheet| sheet.now.is_empty())
    }

    /// Whether there is something to take back on a slide.
    #[must_use]
    pub fn has_before(&self, slide: usize) -> bool {
        self.0.get(&slide).is_some_and(|it| !it.before.is_empty())
    }

    /// Whether something was taken back on a slide.
    #[must_use]
    pub fn has_after(&self, slide: usize) -> bool {
        self.0.get(&slide).is_some_and(|it| !it.after.is_empty())
    }

    /// Draws something, unless there is nothing to see of it.
    pub fn add(&mut self, slide: usize, mark: Mark) {
        if mark.is_seen() {
            let sheet = self.0.entry(slide).or_default();
            sheet.change(|marks| marks.push(Arc::new(mark)));
        }
    }

    /// How much is drawn on all slides, see [`Mark::weight`].
    #[must_use]
    pub fn weight(&self) -> usize {
        let marks = self.0.values().flat_map(|sheet| sheet.now.iter());
        marks.map(|mark| mark.weight()).sum()
    }

    /// The same of one slide.
    #[must_use]
    pub fn weight_on(&self, slide: usize) -> usize {
        self.on(slide).iter().map(|mark| mark.weight()).sum()
    }

    /// Takes away what something round touches on its way from one place to another. Tells
    /// whether there was anything.
    pub fn erase(&mut self, slide: usize, way: (Spot, Spot), reach: f32) -> bool {
        let Some(sheet) = self.0.get_mut(&slide) else {
            return false;
        };
        let touches = |mark: &Arc<Mark>| mark.is_touched(way, reach);
        let has_any = sheet.now.iter().any(touches);
        if has_any {
            sheet.change(|marks| marks.retain(|mark| !touches(mark)));
        }
        has_any
    }

    /// The uppermost words at a place, to change them.
    #[must_use]
    pub fn words_at(&self, slide: usize, spot: Spot) -> Option<Arc<Mark>> {
        let is_there = |mark: &&Arc<Mark>| {
            matches!(***mark, Mark::Text { .. }) && mark.is_touched((spot, spot), 0.0)
        };
        self.on(slide).iter().rev().find(is_there).cloned()
    }

    /// The uppermost words that begin at a place. It may be off by a trifle, since numbers
    /// lose some digits on their way to another computer.
    #[must_use]
    pub fn words_from(&self, slide: usize, spot: Spot) -> Option<Arc<Mark>> {
        let begins = |mark: &&Arc<Mark>| match ***mark {
            Mark::Text { at, .. } => (at.x - spot.x).abs().max((at.y - spot.y).abs()) < 0.05,
            Mark::Stroke { .. } | Mark::Shape { .. } => false,
        };
        self.on(slide).iter().rev().find(begins).cloned()
    }

    /// Puts something in the place of a mark, as one step. If there is nothing to see of
    /// it, the mark is only taken away.
    pub fn replace(&mut self, slide: usize, old: &Arc<Mark>, new: Mark) {
        if **old == new {
            return;
        }
        if let Some(sheet) = self.0.get_mut(&slide) {
            sheet.change(|marks| {
                let place = marks.iter().position(|mark| Arc::ptr_eq(mark, old));
                match (place, new.is_seen()) {
                    (Some(place), true) => marks[place] = Arc::new(new),
                    (Some(place), false) => drop(marks.remove(place)),
                    (None, true) => marks.push(Arc::new(new)),
                    (None, false) => {}
                }
            });
        }
    }

    /// Takes away everything on a slide.
    pub fn clear(&mut self, slide: usize) {
        if let Some(sheet) = self.0.get_mut(&slide).filter(|it| !it.now.is_empty()) {
            sheet.change(Vec::clear);
        }
    }

    /// Takes away everything on all slides. Each one can be brought back.
    pub fn clear_all(&mut self) {
        let slides: Vec<_> = self.0.keys().copied().collect();
        for slide in slides {
            self.clear(slide);
        }
    }

    /// Takes back the last step on a slide.
    pub fn undo(&mut self, slide: usize) {
        if let Some(sheet) = self.0.get_mut(&slide)
            && let Some(before) = sheet.before.pop()
        {
            sheet.after.push(std::mem::replace(&mut sheet.now, before));
        }
    }

    /// Does again what was taken back last.
    pub fn redo(&mut self, slide: usize) {
        if let Some(sheet) = self.0.get_mut(&slide)
            && let Some(after) = sheet.after.pop()
        {
            sheet.before.push(std::mem::replace(&mut sheet.now, after));
        }
    }
}
