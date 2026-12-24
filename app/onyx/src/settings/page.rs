//! [`Page`]: the pages of the settings, and how a search finds them.

use gpui_kit::App;
use gpui_kit::assets::IconName;
use onyx_ui::ShortcutGroup;

use super::SettingsView;

/// One page of the dialog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Page {
    /// Themes.
    #[default]
    Appearance,
    /// Icon packs.
    Icons,
    /// How folders are shown.
    Files,
    /// Every key and what it does.
    Shortcuts,
}

/// The pages in their order, below quiet headings.
pub(super) const GROUPS: [(&str, &[Page]); 2] = [
    ("Preferences", &[Page::Appearance, Page::Icons, Page::Files]),
    ("Help", &[Page::Shortcuts]),
];

impl Page {
    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Icons => "Icons",
            Self::Files => "Files",
            Self::Shortcuts => "Keyboard shortcuts",
        }
    }

    pub(super) const fn icon(self) -> IconName {
        match self {
            Self::Appearance => IconName::Palette,
            Self::Icons => IconName::Shapes,
            Self::Files => IconName::Folder,
            Self::Shortcuts => IconName::Keyboard,
        }
    }

    /// What people may call the things on the page. Lower case.
    const fn words(self) -> &'static str {
        match self {
            Self::Appearance => "themes colours colors dark light system gtk kde look",
            Self::Icons => "icon packs theme files folders system look",
            Self::Files => {
                "folders list grid view layout height of rows density compact regular \
                 comfortable size of tiles sort by name modified order direction \
                 ascending descending show hidden files sidebar"
            }
            Self::Shortcuts => "keys keybindings hotkeys help",
        }
    }

    /// Whether the page itself is about `query`, which is trimmed lower case.
    /// Only starts of words count, or "tab" would find "comfortable".
    pub(super) fn is_about(self, query: &str) -> bool {
        let title = self.title().to_lowercase();
        query.split_whitespace().all(|start| {
            let mut words = title.split(' ').chain(self.words().split(' '));
            words.any(|word| word.starts_with(start))
        })
    }
}

impl SettingsView {
    /// What is searched for: trimmed and in lower case. Empty for nothing.
    pub(super) fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_lowercase()
    }

    pub(super) fn is_found(&self, page: Page, query: &str, cx: &App) -> bool {
        page.is_about(query)
            || (page == Page::Shortcuts
                && self
                    .shortcuts
                    .iter()
                    .any(|group| group_is_about(group, query, cx)))
    }

    /// The pages that a search leaves, in their order.
    pub(super) fn found(&self, cx: &App) -> Vec<Page> {
        let query = self.query(cx);
        let pages = GROUPS.iter().flat_map(|(_, pages)| *pages).copied();
        pages
            .filter(|page| self.is_found(*page, &query, cx))
            .collect()
    }

    /// The page on screen: the chosen one, or the first that was found if the
    /// search hides it. Clearing the search thus leads back.
    pub(super) fn page(&self, cx: &App) -> Option<Page> {
        let found = self.found(cx);
        let chosen = found.iter().find(|page| **page == self.chosen);
        chosen.or(found.first()).copied()
    }
}

fn group_is_about(group: &ShortcutGroup, query: &str, cx: &App) -> bool {
    let mut shortcuts = group.shortcuts.iter();
    group.title.to_lowercase().contains(query)
        || shortcuts.any(|shortcut| shortcut.is_about(query, cx))
}
