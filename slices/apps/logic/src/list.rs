//! [`AppList`]: the apps on offer, what is searched for, and which one is marked.

use onyx_platform::apps::{App, Offer};

/// Why an app is in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// It opens the files if nobody chooses.
    Usual,
    /// It says that it opens files of this type.
    Fitting,
    /// It opens files, but perhaps not these.
    Other,
}

/// The apps in the order they are shown, the likeliest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppList {
    apps: Vec<(Fit, App)>,
    /// The positions in `apps` of those that match the search.
    found: Vec<usize>,
    /// A position in `found`. There is nothing there when nothing was found.
    marked: usize,
}

impl From<Offer> for AppList {
    fn from(offer: Offer) -> Self {
        let with = |fit| move |app| (fit, app);
        let usual = offer.usual.into_iter().map(with(Fit::Usual));
        let fitting = offer.fitting.into_iter().map(with(Fit::Fitting));
        let others = offer.others.into_iter().map(with(Fit::Other));
        let apps: Vec<_> = usual.chain(fitting).chain(others).collect();
        Self {
            found: (0..apps.len()).collect(),
            apps,
            marked: 0,
        }
    }
}

impl AppList {
    /// Leaves only apps with every word of the text in their title. The first of
    /// them is marked, so that Enter takes what is on top.
    pub fn search(&mut self, text: &str) {
        let text = text.to_lowercase();
        let found = self.apps.iter().enumerate().filter(|(_, (_, app))| {
            let title = app.title.to_lowercase();
            text.split_whitespace().all(|word| title.contains(word))
        });
        self.found = found.map(|(position, _)| position).collect();
        self.marked = 0;
    }

    /// How many apps were found.
    #[must_use]
    pub fn count(&self) -> usize {
        self.found.len()
    }

    /// The app at a position of the list on screen.
    #[must_use]
    pub fn get(&self, position: usize) -> Option<(Fit, &App)> {
        let (fit, app) = self.apps.get(*self.found.get(position)?)?;
        Some((*fit, app))
    }

    /// The position that Enter means.
    #[must_use]
    pub const fn marked(&self) -> usize {
        self.marked
    }

    /// Moves the mark, at most to either end.
    pub fn step(&mut self, by: isize) {
        let last = self.found.len().saturating_sub(1);
        self.marked = self.marked.saturating_add_signed(by).min(last);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> AppList {
        let app = |title: &str| App {
            id: title.into(),
            title: title.into(),
            icon: None,
        };
        AppList::from(Offer {
            kind: None,
            usual: Some(app("Text Editor")),
            fitting: vec![app("Writer"), app("Vim")],
            others: vec![app("Image Editor")],
        })
    }

    fn titles(list: &AppList) -> Vec<&str> {
        let apps = (0..list.count()).filter_map(|position| list.get(position));
        apps.map(|(_, app)| app.title.as_str()).collect()
    }

    #[test]
    fn the_usual_app_is_on_top() {
        let list = list();
        let all = ["Text Editor", "Writer", "Vim", "Image Editor"];
        assert_eq!(titles(&list), all);
        assert_eq!(list.get(0).unwrap().0, Fit::Usual);
        assert_eq!(list.get(3).unwrap().0, Fit::Other);
        assert_eq!(list.get(4), None);
    }

    #[test]
    fn a_search_leaves_what_has_all_its_words() {
        let mut list = list();
        list.step(1);
        list.search("ed IM");
        assert_eq!((titles(&list), list.marked()), (vec!["Image Editor"], 0));
        list.search("nothing");
        assert_eq!((list.count(), list.get(list.marked())), (0, None));
        list.search(" ");
        assert_eq!(list.count(), 4);
    }

    #[test]
    fn the_mark_stops_at_the_ends() {
        let mut list = list();
        list.step(-1);
        assert_eq!(list.marked(), 0);
        list.step(9);
        assert_eq!(list.marked(), 3);
        AppList::default().step(1);
    }
}
