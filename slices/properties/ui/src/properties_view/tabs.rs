//! The tabs at the top of the dialog.

use gpui_kit::Context;
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use onyx_properties::Facts;
use onyx_ui::components::{PageTab, PageTabs};

use super::{Page, PropertiesView};

impl Page {
    /// What the page is called.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Permissions => "Permissions",
            Self::Checksums => "Checksums",
            Self::Details => "Details",
        }
    }

    /// The picture that stands for it.
    #[must_use]
    pub const fn icon(self) -> IconName {
        match self {
            Self::General => IconName::Info,
            Self::Permissions => IconName::KeyRound,
            Self::Checksums => IconName::Hash,
            Self::Details => IconName::Tags,
        }
    }
}

impl PropertiesView {
    /// The pages that have something to say about these files.
    fn there_are(&self, facts: &Facts) -> Vec<Page> {
        let mut pages = vec![Page::General, Page::Permissions];
        if self.file().is_some() {
            pages.push(Page::Checksums);
        }
        // Many files have hardly ever the same camera or title.
        if facts.single().is_some() {
            pages.push(Page::Details);
        }
        pages
    }

    pub(super) fn tabs(&self, facts: &Facts, cx: &Context<Self>) -> impl IntoElement + use<> {
        let tabs = self.there_are(facts).into_iter().map(|page| PageTab {
            page,
            title: page.title(),
            icon: page.icon(),
        });
        let view = cx.weak_entity();
        let id = ("page-mark", cx.entity_id());
        PageTabs::new(id, self.page, tabs.collect(), move |page, window, cx| {
            // Fails when the dialog was closed.
            let _ = view.update(cx, |view, cx| view.turn_to(page, window, cx));
        })
    }
}
