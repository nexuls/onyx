//! [`Page`]: the pages of the settings, and how a search finds them.

use gpui_kit::App;
use gpui_kit::assets::IconName;
use onyx_ui::ShortcutGroup;

use super::setting::{Section, count, narrowed, starts_words};
use super::{SettingsView, pages};

/// One page of the dialog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Page {
    /// The start, new tabs, and how things are written.
    #[default]
    General,
    /// Themes, letters and movement.
    Appearance,
    /// Icon packs.
    Icons,
    /// The places, and what is around the files.
    Sidebar,
    /// How folders are shown.
    Files,
    /// What is asked before files are changed.
    Operations,
    /// Which files open elsewhere.
    Apps,
    /// The preview and the small pictures.
    Preview,
    /// Texts.
    Editor,
    /// Shells.
    Terminal,
    /// Films and music.
    Player,
    /// Repositories.
    Git,
    /// What draws pages, and where they open.
    Browser,
    /// Every key and what it does.
    Shortcuts,
    /// The files behind all this.
    Advanced,
}

/// The pages in their order, below quiet headings.
pub(super) const GROUPS: [(&str, &[Page]); 5] = [
    (
        "Onyx",
        &[Page::General, Page::Appearance, Page::Icons, Page::Sidebar],
    ),
    ("Files", &[Page::Files, Page::Operations, Page::Apps]),
    (
        "Contents",
        &[
            Page::Preview,
            Page::Editor,
            Page::Terminal,
            Page::Player,
            Page::Git,
        ],
    ),
    ("Web", &[Page::Browser]),
    ("More", &[Page::Shortcuts, Page::Advanced]),
];

impl Page {
    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Icons => "Icons",
            Self::Sidebar => "Sidebar and layout",
            Self::Files => "Folders",
            Self::Operations => "File operations",
            Self::Apps => "Default apps",
            Self::Preview => "Preview",
            Self::Editor => "Editor",
            Self::Terminal => "Terminal",
            Self::Player => "Player",
            Self::Git => "Git",
            Self::Browser => "Browser",
            Self::Shortcuts => "Keyboard shortcuts",
            Self::Advanced => "Advanced",
        }
    }

    pub(super) const fn icon(self) -> IconName {
        match self {
            Self::General => IconName::SlidersHorizontal,
            Self::Appearance => IconName::Palette,
            Self::Icons => IconName::Shapes,
            Self::Sidebar => IconName::PanelLeft,
            Self::Files => IconName::Folder,
            Self::Operations => IconName::Copy,
            Self::Apps => IconName::AppWindow,
            Self::Preview => IconName::Eye,
            Self::Editor => IconName::SquarePen,
            Self::Terminal => IconName::SquareTerminal,
            Self::Player => IconName::Film,
            Self::Git => IconName::GitBranch,
            Self::Browser => IconName::Globe,
            Self::Shortcuts => IconName::Keyboard,
            Self::Advanced => IconName::Wrench,
        }
    }

    /// What people may call the page as a whole. Lower case.
    const fn words(self) -> &'static str {
        match self {
            Self::General => "settings startup",
            Self::Appearance => "themes theme colours colors look",
            Self::Icons => "icon packs theme files folders system look",
            Self::Sidebar => "places window",
            Self::Files => "files view",
            Self::Operations => "copy move delete",
            Self::Apps => "open with applications types",
            Self::Preview => "thumbnails documents",
            Self::Editor => "text code",
            Self::Terminal => "shell console",
            Self::Player => "films videos music",
            Self::Git => "repositories versions",
            Self::Browser => "web internet pages websites html engine",
            Self::Shortcuts => "keys keybindings hotkeys help",
            Self::Advanced => "expert",
        }
    }

    /// Whether the page itself is about `query`, which is trimmed lower case.
    pub(super) fn is_about(self, query: &str) -> bool {
        starts_words(query, &[&self.title().to_lowercase(), self.words()])
    }
}

impl SettingsView {
    /// What is searched for: trimmed and in lower case. Empty for nothing.
    pub(super) fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_lowercase()
    }

    /// The lines of a page that a search leaves. All of them if it is for the page.
    pub(super) fn sections(&self, page: Page, query: &str, cx: &App) -> Vec<Section> {
        let sections = pages::sections(self, page, cx);
        if page.is_about(query) {
            sections
        } else {
            narrowed(sections, query)
        }
    }

    /// How many lines a search finds on a page, or `None` for the page as a whole.
    pub(super) fn found_on(&self, page: Page, query: &str, cx: &App) -> Option<usize> {
        if page.is_about(query) {
            return None;
        }
        let shortcuts = self.shortcuts.iter().filter(|_| page == Page::Shortcuts);
        let shortcuts = shortcuts.map(|group| shortcuts_about(group, query, cx));
        Some(count(&self.sections(page, query, cx)) + shortcuts.sum::<usize>())
    }

    /// The pages that a search leaves, in their order, with how much it finds there.
    pub(super) fn found(&self, cx: &App) -> Vec<(Page, Option<usize>)> {
        let query = self.query(cx);
        let pages = GROUPS.iter().flat_map(|(_, pages)| *pages).copied();
        let pages = pages.map(|page| (page, self.found_on(page, &query, cx)));
        pages.filter(|(_, found)| *found != Some(0)).collect()
    }

    /// The page on screen: the chosen one, or the first that was found if the
    /// search hides it. Clearing the search thus leads back.
    pub(super) fn page(&self, found: &[(Page, Option<usize>)]) -> Option<Page> {
        let mut pages = found.iter().map(|(page, _)| *page);
        let chosen = pages.clone().find(|page| *page == self.chosen);
        chosen.or_else(|| pages.next())
    }
}

/// How many lines of the group are about it. All of them if the group is.
pub(super) fn shortcuts_about(group: &ShortcutGroup, query: &str, cx: &App) -> usize {
    if group.title.to_lowercase().contains(query) {
        return group.shortcuts.len();
    }
    let shortcuts = group.shortcuts.iter();
    shortcuts
        .filter(|shortcut| shortcut.is_about(query, cx))
        .count()
}
