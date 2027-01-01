//! Shows folders and files that somebody outside of the window has asked for.

use gpui_kit::{Context, Window};
use onyx_core::{AbsPath, Destination, EntryName};
use onyx_workbench::TabContent;

use super::Files;

impl Files {
    /// Opens a tab for each folder, or goes to the one that shows it already.
    pub(crate) fn arrive(
        &mut self,
        places: Vec<Destination>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for Stop { folder, chosen } in stops(places) {
            let tab = self.show_only_once(&TabContent::Folder(folder), window, cx);
            if !chosen.is_empty()
                && let Some(view) = tab.read(cx).files().cloned()
            {
                view.update(cx, |view, cx| view.choose(chosen, cx));
            }
        }
    }
}

/// A folder, and what to choose in it.
#[derive(Debug, PartialEq, Eq)]
struct Stop {
    folder: AbsPath,
    chosen: Vec<EntryName>,
}

/// Files of one folder need only one tab.
fn stops(places: Vec<Destination>) -> Vec<Stop> {
    let mut stops: Vec<Stop> = Vec::new();
    for place in places {
        let (folder, name) = match place {
            Destination::Inside(folder) => (folder, None),
            // Nothing is around the top of a drive, so it can only be entered.
            Destination::Beside(path) => match (path.parent(), path.name()) {
                (Some(parent), Some(name)) => (parent, Some(name)),
                _ => (path, None),
            },
        };
        if let Some(stop) = stops.iter_mut().find(|stop| stop.folder == folder) {
            stop.chosen.extend(name);
        } else {
            let chosen = name.into_iter().collect();
            stops.push(Stop { folder, chosen });
        }
    }
    stops
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_of_one_folder_share_a_tab() {
        let root = AbsPath::parse(std::env::temp_dir()).unwrap();
        let name = |name: &str| EntryName::parse(name).unwrap();
        let (docs, photos) = (root.join(&name("docs")), root.join(&name("photos")));
        let stops = stops(vec![
            Destination::Beside(docs.join(&name("a"))),
            Destination::Inside(photos.clone()),
            Destination::Beside(docs.join(&name("b"))),
        ]);
        let chosen = |folder, names: &[&str]| Stop {
            folder,
            chosen: names.iter().map(|one| name(one)).collect(),
        };
        assert_eq!(stops, [chosen(docs, &["a", "b"]), chosen(photos, &[])]);
    }
}
