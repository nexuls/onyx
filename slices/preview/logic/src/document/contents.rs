//! [`Contents`]: what is known of a document as soon as it is open.

use serde::{Deserialize, Serialize};

/// Width and height in points, turned as the page is seen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageSize {
    /// From left to right.
    pub width: f32,
    /// From top to bottom.
    pub height: f32,
}

/// Its pages and its outline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contents {
    /// At least one.
    pub pages: Vec<PageSize>,
    /// In the order of the document. Many have none.
    pub outline: Vec<Heading>,
}

/// One line of the outline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heading {
    /// Without ends of lines.
    pub title: String,
    /// 0 for the parts that are in no other.
    pub depth: u8,
    /// Some lead nowhere.
    pub place: Option<Place>,
}

/// A place in a document.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// Counted from 0.
    pub page: usize,
    /// In points below the upper edge of the page.
    pub top: f32,
}

// Numbers that are none are refused when this is read.
impl Eq for Place {}

/// No page of a PDF can be much longer, in points. Programs make what is on it smaller
/// instead.
const LONG: f32 = 10_000.0;

impl Contents {
    /// A page that may have been made smaller to fit into a PDF.
    pub(crate) fn long_page(&self) -> Option<usize> {
        let is_long = |page: &PageSize| page.width.max(page.height) > LONG;
        self.pages.iter().position(is_long)
    }

    /// `None` if it makes no sense. It comes from a helper that may have been taken over.
    pub(crate) fn checked(mut self) -> Option<Self> {
        let is_length = |it: f32| it.is_finite() && (0.1..1.0e6).contains(&it);
        let is_page = |page: &PageSize| is_length(page.width) && is_length(page.height);
        if self.pages.is_empty() || !self.pages.iter().all(is_page) {
            return None;
        }
        for heading in &mut self.outline {
            heading.place = heading.place.filter(|it| it.fits(self.pages.len()));
        }
        Some(self)
    }
}

impl Place {
    pub(crate) fn fits(&self, pages: usize) -> bool {
        self.page < pages && self.top.is_finite()
    }
}
