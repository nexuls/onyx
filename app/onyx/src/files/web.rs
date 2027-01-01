//! Opens pages of the web and of this computer in tabs, and does what those tabs cannot.

use gpui_kit::{App, AppContext as _, Context, Entity, Window};
use onyx_core::AbsPath;
use onyx_ui::ActiveSettings as _;
use onyx_web::{Address, Choice, LinksOpen, PagesOpen, Settings, is_page};
use onyx_web_ui::{Goal, WebEvent, WebView};

use super::reading::Spot;
use super::{Files, FilesEvent, Place};
use crate::own_app::View;
use crate::tab::TabView;

/// Whether the user only looks at files one after the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Quiet {
    /// Then no other program may come to the front.
    Yes,
    No,
}

impl Place {
    /// The folder in which the user works. A page in it may use all of it.
    pub(super) fn around(&self) -> Option<AbsPath> {
        match self {
            Self::Explorer => None,
            Self::Geode(folder) => Some(folder.clone()),
        }
    }
}

impl Files {
    /// Opens a tab for the web.
    pub(crate) fn open_browser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings = cx.settings::<Settings>();
        let start = Address::parse(&settings.start_page, settings.search, self.home.as_ref());
        if settings.engine == Choice::UsersBrowser {
            let home = || Address::Web(settings.search.home().into());
            return open_outside(&start.unwrap_or_else(home), cx);
        }
        let goal = start.map_or(Goal::Nothing, Goal::Address);
        self.open_web(goal, Spot::Front, window, cx);
    }

    fn open_web(&mut self, goal: Goal, spot: Spot, window: &mut Window, cx: &mut Context<Self>) {
        let content = TabView::new_web(goal, self.folder(cx), true, window, cx);
        let tab = cx.new(|_| content);
        self.listen(&tab, window, cx);
        match spot {
            Spot::Front => self.show_new(tab, window, cx),
            Spot::Behind => self.change(window, cx, |workspace| {
                workspace.focused_mut().tabs.open_behind(tab);
            }),
        }
    }

    /// Whether pages open in the browser of the user.
    pub(super) fn uses_outside(cx: &App) -> bool {
        cx.settings::<Settings>().engine == Choice::UsersBrowser
    }

    /// The view for a file that is a page, if the user wants to see it as one. Others keep
    /// theirs.
    pub(super) fn page_or(view: View, file: &AbsPath, quiet: Quiet, cx: &App) -> View {
        let is_wanted = cx.settings::<Settings>().pages == PagesOpen::Browser;
        let stays_here = quiet == Quiet::No || !Self::uses_outside(cx);
        if view == View::Text && is_wanted && stays_here && is_page(file) {
            View::Page
        } else {
            view
        }
    }

    /// Goes where a link leads that is not on a page of the web.
    pub(crate) fn follow_address(
        &mut self,
        address: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let settings = cx.settings::<Settings>();
        let is_here = settings.links == LinksOpen::Onyx && settings.engine != Choice::UsersBrowser;
        match Address::parse_exact(address) {
            Some(address @ Address::Web(_)) if is_here => {
                self.open_web(Goal::Address(address), Spot::Front, window, cx);
            }
            Some(Address::Web(_) | Address::File(_)) | None => cx.open_url(address),
        }
    }

    /// Shows pages anew that may use this file, since it was saved.
    pub(super) fn load_pages_with(&self, file: &AbsPath, cx: &mut Context<Self>) {
        for tab in self.tabs(cx) {
            let page = tab.read(cx).web().cloned();
            if let Some(page) = page {
                page.update(cx, |page, cx| page.note_saved(file, cx));
            }
        }
    }

    pub(super) fn on_web_event(
        &mut self,
        view: &Entity<WebView>,
        event: &WebEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            WebEvent::Changed => self.workspace.update(cx, |_, cx| cx.notify()),
            WebEvent::TabCame { tab, behind } => {
                let spot = if *behind { Spot::Behind } else { Spot::Front };
                self.open_web(Goal::Came(*tab), spot, window, cx);
            }
            WebEvent::TabWanted(address) => {
                let goal = Goal::Address(address.clone());
                self.open_web(goal, Spot::Behind, window, cx);
            }
            WebEvent::Done => {
                let tabs = self.tabs(cx);
                // No page may close the window.
                let is_alone = tabs.len() < 2;
                let mut tabs = tabs.into_iter().filter(|_| !is_alone);
                if let Some(tab) = tabs.find(|tab| tab.read(cx).web() == Some(view)) {
                    self.close_anyway(&tab, window, cx);
                }
            }
            WebEvent::SourceWanted(file) => self.edit(file.clone(), window, cx),
            WebEvent::FolderWanted(file) => self.show_in_folder(file.clone(), window, cx),
            WebEvent::OutsideWanted(address) => open_outside(address, cx),
            WebEvent::SettingsWanted => cx.emit(FilesEvent::BrowserSettingsWanted),
        }
    }
}

/// Lets the browser of the user show it. For a file, that is the app that the system has for
/// pages.
pub(super) fn open_outside(address: &Address, cx: &App) {
    match address {
        Address::Web(address) => cx.open_url(address),
        Address::File(file) => cx.open_with_system(file.as_path()),
    }
}
