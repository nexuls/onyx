//! [`Board`]: what is drawn on all slides, on both sides of the line (TLK-09).
//!
//! The host has one with what is there, and turns each new state into a few [`Change`]s. A
//! guest has one as well, and takes them one after the other, so that both are the same.

use std::collections::BTreeMap;
use std::sync::Arc;

use onyx_talk::{Change, Mark, Place};

/// Marks that are sent at once, in bytes. A message can be 64 KB long.
const AT_ONCE: usize = 48 * 1024;
/// More than anybody draws in a talk. A host that sends more means no good.
const MOST_SLIDES: usize = 10_000;
/// The same for the marks of one slide.
const MOST_MARKS: usize = 20_000;

/// Where the lasers point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dots {
    /// The slide that they are on.
    pub slide: u32,
    /// That of the speaker.
    pub speaker: Option<Place>,
    /// That of the guest who has control.
    pub guest: Option<Place>,
}

/// What is drawn on all slides. A mark that has not changed stays the same in memory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    slides: BTreeMap<u32, Vec<Arc<Mark>>>,
    dots: Dots,
}

impl Board {
    /// What is on a slide, from the lowest to the uppermost.
    #[must_use]
    pub fn on(&self, slide: u32) -> &[Arc<Mark>] {
        self.slides.get(&slide).map_or(&[], Vec::as_slice)
    }

    /// The slides that something was drawn on. It may be gone already.
    pub fn slides(&self) -> impl Iterator<Item = (u32, &[Arc<Mark>])> {
        self.slides
            .iter()
            .map(|(slide, on)| (*slide, on.as_slice()))
    }

    /// Where the lasers point.
    #[must_use]
    pub const fn dots(&self) -> Dots {
        self.dots
    }

    /// Everything on a slide is this now. Gives what others have to be told of that.
    pub(crate) fn draw(&mut self, slide: u32, now: Vec<Mark>) -> Vec<Change> {
        let before = self.slides.entry(slide).or_default();
        let is_same = |(a, b): &(&Arc<Mark>, &Mark)| ***a == **b;
        let first = before.iter().zip(&now).take_while(is_same).count();
        let rest = before[first..].iter().rev().zip(now[first..].iter().rev());
        let last = rest.take_while(is_same).count();
        let (gone, new) = (before.len() - first - last, now.len() - first - last);
        let new: Vec<_> = now.into_iter().skip(first).take(new).collect();
        let mut changes = Vec::new();
        if gone == new.len() {
            // Lines that go on, of the speaker and of a guest at the same time.
            for (at, mark) in (first..).zip(new) {
                changes.extend(go_on(slide, at, &mut before[at], mark));
            }
        } else {
            let marks: Vec<_> = new.iter().cloned().map(Arc::new).collect();
            before.splice(first..first + gone, marks);
            put(slide, first, gone, new, &mut changes);
        }
        changes
    }

    /// The lasers point there now.
    pub(crate) fn point(&mut self, dots: Dots) -> Option<Change> {
        let is_new = std::mem::replace(&mut self.dots, dots) != dots;
        is_new.then_some(change_of(dots))
    }

    /// Everything that somebody has to be told who knows nothing of it.
    pub(crate) fn whole(&self) -> Vec<Change> {
        let mut changes = vec![Change::Blank];
        for (slide, marks) in &self.slides {
            let marks: Vec<_> = marks.iter().map(|it| Mark::clone(it)).collect();
            if !marks.is_empty() {
                put(*slide, 0, 0, marks, &mut changes);
            }
        }
        if self.dots != Dots::default() {
            changes.push(change_of(self.dots));
        }
        changes
    }

    /// Changes as the host says. `false` if that makes no sense here, and nothing is changed.
    pub(crate) fn take(&mut self, change: Change) -> bool {
        match change {
            Change::Blank => *self = Self::default(),
            Change::Dots {
                slide,
                speaker,
                guest,
            } => {
                self.dots = Dots {
                    slide,
                    speaker,
                    guest,
                }
            }
            Change::Marks {
                slide,
                at,
                gone,
                marks,
            } => {
                let is_known = self.slides.contains_key(&slide);
                if !is_known && self.slides.len() >= MOST_SLIDES {
                    return false;
                }
                let on = self.slides.entry(slide).or_default();
                let (at, gone) = (place(at), place(gone));
                let Some(end) = at.checked_add(gone).filter(|end| *end <= on.len()) else {
                    return false;
                };
                if on.len() - gone + marks.len() > MOST_MARKS {
                    return false;
                }
                on.splice(at..end, marks.into_iter().map(Arc::new));
            }
            Change::Grow { slide, at, points } => {
                let on = self.slides.get_mut(&slide);
                let Some(mark) = on.and_then(|it| it.get_mut(place(at))) else {
                    return false;
                };
                let mut longer = Mark::clone(mark);
                let Mark::Stroke { points: before, .. } = &mut longer else {
                    return false;
                };
                before.extend(points);
                // A new one, so that whoever has painted the old one sees the difference.
                *mark = Arc::new(longer);
            }
        }
        true
    }
}

const fn change_of(dots: Dots) -> Change {
    let Dots {
        slide,
        speaker,
        guest,
    } = dots;
    Change::Dots {
        slide,
        speaker,
        guest,
    }
}

/// A number from a message, which is far away if it does not fit.
fn place(number: u32) -> usize {
    usize::try_from(number).unwrap_or(usize::MAX)
}

fn number(place: usize) -> u32 {
    u32::try_from(place).unwrap_or(u32::MAX)
}

/// One mark is another one now.
fn go_on(slide: u32, at: usize, before: &mut Arc<Mark>, now: Mark) -> Option<Change> {
    if **before == now {
        return None;
    }
    let change = match (&**before, &now) {
        (
            Mark::Stroke {
                points: old,
                tint,
                width,
            },
            Mark::Stroke {
                points,
                tint: now_tint,
                width: now_width,
            },
        ) if (tint, width) == (now_tint, now_width) && points.starts_with(old) => Change::Grow {
            slide,
            at: number(at),
            points: points[old.len()..].to_vec(),
        },
        _ => Change::Marks {
            slide,
            at: number(at),
            gone: 1,
            marks: vec![now.clone()],
        },
    };
    *before = Arc::new(now);
    Some(change)
}

/// Puts marks at a place, in as many messages as they need.
fn put(slide: u32, at: usize, gone: usize, marks: Vec<Mark>, changes: &mut Vec<Change>) {
    let (mut at, mut gone) = (at, gone);
    let mut marks = marks.into_iter().peekable();
    loop {
        let (mut part, mut bytes) = (Vec::new(), 0);
        while let Some(mark) = marks.next_if(|it| part.is_empty() || bytes + long(it) < AT_ONCE) {
            bytes += long(&mark);
            part.push(mark);
        }
        let next = at + part.len();
        changes.push(Change::Marks {
            slide,
            at: number(at),
            gone: number(gone),
            marks: part,
        });
        (at, gone) = (next, 0);
        if marks.peek().is_none() {
            return;
        }
    }
}

/// About how many bytes a mark has in a message, and never too few.
fn long(mark: &Mark) -> usize {
    match mark {
        Mark::Stroke { points, .. } => 100 + points.len() * 20,
        Mark::Shape { .. } => 200,
        Mark::Text { words, .. } => 200 + words.len() * 6,
    }
}

#[cfg(test)]
mod tests;
