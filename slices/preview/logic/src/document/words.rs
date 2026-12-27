//! [`Words`]: the text on a page, and where each letter is.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::Place;

#[cfg(test)]
mod tests;

/// A rectangle on a page, in points from its upper left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Area {
    /// Its left edge.
    pub left: f32,
    /// Its upper edge.
    pub top: f32,
    /// Its right edge.
    pub right: f32,
    /// Its lower edge.
    pub bottom: f32,
}

/// The text on a page, in the order for reading.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Words {
    pub(crate) text: String,
    /// One for each letter.
    pub(crate) areas: Vec<Area>,
    pub(crate) links: Vec<PageLink>,
}

/// A place on a page that leads somewhere.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageLink {
    /// Where it can be pressed.
    pub area: Area,
    /// Where it leads.
    pub target: Target,
}

/// Where a link leads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    /// To a place in the same document.
    Place(Place),
    /// To an address for the browser or for mail.
    Web(String),
}

impl Area {
    /// The one between two corners, whichever they are.
    pub(crate) fn between(one: (f32, f32), other: (f32, f32)) -> Self {
        Self {
            left: one.0.min(other.0),
            top: one.1.min(other.1),
            right: one.0.max(other.0),
            bottom: one.1.max(other.1),
        }
    }

    /// How far a point is away. Other lines count more than other letters.
    fn distance(&self, (across, down): (f32, f32)) -> f32 {
        let beside = (self.left - across).max(across - self.right).max(0.0);
        let above = (self.top - down).max(down - self.bottom).max(0.0);
        above.mul_add(4.0, beside)
    }

    fn is_on_line_with(&self, other: &Self) -> bool {
        let shared = self.bottom.min(other.bottom) - self.top.max(other.top);
        shared > (self.bottom - self.top).min(other.bottom - other.top) * 0.5
    }

    fn with(&self, other: &Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    fn is_fine(&self) -> bool {
        let all = [self.left, self.top, self.right, self.bottom];
        all.into_iter().all(f32::is_finite)
    }
}

impl Words {
    pub(crate) fn push(&mut self, letter: char, area: Area) {
        self.text.push(letter);
        self.areas.push(area);
    }

    /// Whether most letters are so small that they cannot be read in the largest zoom.
    pub(crate) fn are_tiny(&self) -> bool {
        const TINY: f32 = 3.0;
        let is_tiny = |area: &&Area| area.bottom - area.top < TINY;
        self.areas.iter().filter(is_tiny).count() * 2 > self.areas.len()
    }

    /// `None` if it makes no sense. It comes from a helper that may have been taken over.
    pub(crate) fn checked(mut self, pages: usize) -> Option<Self> {
        let is_fine =
            self.areas.len() == self.text.chars().count() && self.areas.iter().all(Area::is_fine);
        self.links.retain(|link| {
            link.area.is_fine()
                && match &link.target {
                    Target::Place(place) => place.fits(pages),
                    Target::Web(_) => true,
                }
        });
        is_fine.then_some(self)
    }

    /// How many letters there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.areas.len()
    }

    /// Whether there is no text, as on a scan.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.areas.is_empty()
    }

    /// All links, later ones above earlier ones.
    #[must_use]
    pub fn links(&self) -> &[PageLink] {
        &self.links
    }

    /// Everything that is written on the page.
    #[must_use]
    pub fn all(&self) -> &str {
        &self.text
    }

    /// Whether a point is on a letter, or right beside one.
    #[must_use]
    pub fn is_text_at(&self, point: (f32, f32)) -> bool {
        self.areas.iter().any(|area| area.distance(point) < 2.0)
    }

    /// The place between two letters that is nearest to a point.
    #[must_use]
    pub fn between_letters_at(&self, point: (f32, f32)) -> usize {
        let areas = self.areas.iter().enumerate();
        let nearest = areas
            .min_by(|(_, one), (_, other)| one.distance(point).total_cmp(&other.distance(point)));
        nearest.map_or(0, |(number, area)| {
            let is_behind = point.0 > f32::midpoint(area.left, area.right);
            number + usize::from(is_behind)
        })
    }

    /// The word around a place between letters.
    #[must_use]
    pub fn word_at(&self, place: usize) -> Range<usize> {
        let letters: Vec<char> = self.text.chars().collect();
        let place = place.min(letters.len().saturating_sub(1));
        let is_part = |at: &usize| {
            let letter = letters.get(*at);
            letter.is_some_and(|it| it.is_alphanumeric() || *it == '_')
        };
        let start = (0..place).rev().take_while(is_part).last();
        let end = (place..letters.len()).take_while(is_part).last();
        start.unwrap_or(place)..end.map_or(place, |end| end + 1)
    }

    /// The line around a place between letters.
    #[must_use]
    pub fn line_at(&self, place: usize) -> Range<usize> {
        let place = place.min(self.len().saturating_sub(1));
        let Some(line) = self.areas.get(place) else {
            return 0..0;
        };
        let is_part = |at: &usize| {
            self.areas
                .get(*at)
                .is_some_and(|it| line.is_on_line_with(it))
        };
        let start = (0..place).rev().take_while(is_part).last();
        let end = (place..self.len()).take_while(is_part).last();
        start.unwrap_or(place)..end.map_or(place, |end| end + 1)
    }

    /// The text of some letters.
    #[must_use]
    pub fn text(&self, letters: Range<usize>) -> String {
        self.text
            .chars()
            .skip(letters.start)
            .take(letters.len())
            .collect()
    }

    /// Where some letters are, one rectangle for each line.
    #[must_use]
    pub fn lines(&self, letters: Range<usize>) -> Vec<Area> {
        let mut lines: Vec<Area> = Vec::new();
        for area in self.areas.get(letters).unwrap_or_default() {
            // The ends of lines have no size.
            if area.bottom - area.top < 1.0e-3 {
                continue;
            }
            match lines.last_mut() {
                Some(line) if line.is_on_line_with(area) => *line = line.with(area),
                _ => lines.push(*area),
            }
        }
        lines
    }
}

/// Finds words in the text of a page, and says which letters they are. Large and small
/// letters are the same, and so are spaces and the ends of lines.
#[must_use]
pub fn find_in(text: &str, wanted: &str) -> Vec<Range<usize>> {
    let wanted = wanted.split_whitespace().collect::<Vec<_>>().join(" ");
    let wanted: Vec<char> = wanted.chars().map(plain).collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let letters: Vec<char> = text.chars().map(plain).collect();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(rest) = letters.get(at..)
        && rest.len() >= wanted.len()
    {
        if rest.starts_with(&wanted) {
            found.push(at..at + wanted.len());
            at += wanted.len();
        } else {
            at += 1;
        }
    }
    found
}

/// One letter for one, so that places stay the same.
fn plain(letter: char) -> char {
    if letter.is_whitespace() {
        return ' ';
    }
    let mut small = letter.to_lowercase();
    match (small.next(), small.next()) {
        (Some(small), None) => small,
        _ => letter,
    }
}
