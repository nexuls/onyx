//! [`Setting`]: one line of the settings, which can be searched, drawn and reset.
//!
//! The pages describe their lines first, and only those that the search leaves are drawn.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, IntoElement, SharedString, Window, div};
use onyx_ui::components::{Room, SettingsGroup, SettingsRow, icon_button};
use onyx_ui::tokens::space;

/// Puts something back to how it is usually.
pub(super) type Reset = Rc<dyn Fn(&mut Window, &mut App)>;

/// One line.
pub(super) struct Setting {
    title: SharedString,
    about: Option<SharedString>,
    /// What else people may call it. Lower case.
    words: &'static str,
    /// Only there if it was changed.
    reset: Option<Reset>,
    control: Box<dyn FnOnce() -> AnyElement>,
    room: Width,
}

/// Where the control of a line is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Width {
    /// Beside its name.
    Beside,
    /// Below its name, as wide as the page.
    Whole,
}

impl Setting {
    pub(super) fn new<E: IntoElement>(
        title: impl Into<SharedString>,
        control: impl FnOnce() -> E + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            about: None,
            words: "",
            reset: None,
            control: Box::new(|| control().into_any_element()),
            room: Width::Beside,
        }
    }

    /// A quiet line that explains it.
    pub(super) fn about(mut self, about: impl Into<SharedString>) -> Self {
        self.about = Some(about.into());
        self
    }

    /// Other names, for the search.
    pub(super) const fn words(mut self, words: &'static str) -> Self {
        self.words = words;
        self
    }

    /// Gives the control all the width, below the name.
    pub(super) const fn wide(mut self) -> Self {
        self.room = Width::Whole;
        self
    }

    /// How to put it back, if it was changed.
    pub(super) fn reset(mut self, reset: Option<Reset>) -> Self {
        self.reset = reset;
        self
    }

    /// Whether it is about `query`, which is trimmed lower case.
    fn is_about(&self, query: &str) -> bool {
        let title = self.title.to_lowercase();
        let about = self.about.as_ref().map(|about| about.to_lowercase());
        let words = [&title, about.as_deref().unwrap_or(""), self.words];
        starts_words(query, &words)
    }

    fn draw(self) -> AnyElement {
        let title = self.title.clone();
        let mut row = SettingsRow::new(self.title);
        if let Some(about) = self.about {
            row = row.about(about);
        }
        // Beside its control in any width, not above it.
        let beside = div().flex().items_center().gap(space::SMALL).min_w_0();
        let reset = self.reset.map(|reset| {
            let name = SharedString::from(format!("Reset “{title}”"));
            icon_button(name.clone(), IconName::RotateCcw, Room::Row)
                .tooltip(name)
                .flex_none()
                .on_click(move |_, window, cx| reset(window, cx))
        });
        let (beside, control) = (beside.children(reset), (self.control)());
        match self.room {
            Width::Beside => row.child(beside.child(control)).into_any_element(),
            Width::Whole => {
                let below = div().pb(space::MEDIUM).child(control);
                div()
                    .child(row.child(beside))
                    .child(below)
                    .into_any_element()
            }
        }
    }
}

/// Whether each word of `query` is the start of one of these words. Only starts count, or
/// "tab" would find "comfortable".
pub(super) fn starts_words(query: &str, texts: &[&str]) -> bool {
    query.split_whitespace().all(|start| {
        let words = texts.iter().flat_map(|text| text.split_whitespace());
        words
            .map(|word| word.trim_start_matches(|letter: char| !letter.is_alphanumeric()))
            .any(|word| word.starts_with(start))
    })
}

/// Lines that belong together.
pub(super) struct Section {
    title: &'static str,
    about: Option<&'static str>,
    rows: Vec<Setting>,
}

impl Section {
    pub(super) const fn new(title: &'static str, rows: Vec<Setting>) -> Self {
        Self {
            title,
            about: None,
            rows,
        }
    }

    pub(super) const fn about(mut self, about: &'static str) -> Self {
        self.about = Some(about);
        self
    }

    /// Leaves the lines about `query`, or all of them if the section itself is.
    fn narrowed(mut self, query: &str) -> Option<Self> {
        if !starts_words(query, &[&self.title.to_lowercase()]) {
            self.rows.retain(|row| row.is_about(query));
        }
        (!self.rows.is_empty()).then_some(self)
    }

    pub(super) fn draw(self) -> SettingsGroup {
        let mut group = SettingsGroup::new(self.title);
        if let Some(about) = self.about {
            group = group.about(about);
        }
        group.children(self.rows.into_iter().map(Setting::draw))
    }
}

/// What a search leaves of a page.
pub(super) fn narrowed(sections: Vec<Section>, query: &str) -> Vec<Section> {
    let sections = sections.into_iter();
    sections.filter_map(|it| it.narrowed(query)).collect()
}

/// How many lines there are.
pub(super) fn count(sections: &[Section]) -> usize {
    sections.iter().map(|section| section.rows.len()).sum()
}

/// Everything that puts a changed line back.
pub(super) fn resets(sections: &[Section]) -> Vec<Reset> {
    let rows = sections.iter().flat_map(|section| &section.rows);
    rows.filter_map(|row| row.reset.clone()).collect()
}

#[cfg(test)]
mod tests {
    use gpui_kit::div;

    use super::*;

    #[test]
    fn a_search_looks_at_the_starts_of_words() {
        let row = || {
            let row = Setting::new("Show hidden files", div).about("Names that start with a dot.");
            row.words("invisible")
        };
        for found in ["", "hid", "files show", "dot", "invis"] {
            assert!(row().is_about(found), "{found}");
        }
        for other in ["idden", "hidden theme", "nothing"] {
            assert!(!row().is_about(other), "{other}");
        }
    }

    #[test]
    fn a_section_that_is_meant_itself_stays_whole() {
        let section = || {
            let rows = vec![Setting::new("Layout", div), Setting::new("Sort by", div)];
            vec![Section::new("Folders", rows)]
        };
        let left = |query| count(&narrowed(section(), query));
        assert_eq!((left("folders"), left("sort"), left("film")), (2, 1, 0));
        assert!(narrowed(section(), "film").is_empty());
    }
}
