//! [`Pilot`]: what we know about the browser, and how messages go to it.
//!
//! One thread has it, so nothing here is shared. Each page has a session, which is a word
//! that goes along with every message about it. Frames that the browser keeps in processes
//! of their own have sessions too, and belong to the tab around them.

use std::collections::BTreeMap;
use std::process::ChildStdin;
use std::sync::mpsc;

use async_channel::Sender;
use onyx_core::AbsPath;
use serde_json::{Value, json};

use super::paint::Sketch;
use super::tab::Tab;
use super::write;
use crate::browsing::{News, Session, Site, TabId, Target};

/// What an answer of the browser is for.
pub(super) enum Wait {
    /// The page for a tab.
    Made(TabId),
    /// The place for cookies that go with the browser.
    Apart,
    /// The user wanted to go there.
    Went(TabId, String),
    /// What a tab shows that a page has opened.
    Began(TabId),
    /// The pages before and after.
    History(TabId),
    /// Whether the page took a pasted text itself. If not, we write it.
    Pasted(TabId, String),
    /// Whether a text was found.
    Found(TabId),
}

/// A text in a message, or nothing.
pub(super) fn text(of: &Value) -> String {
    of.as_str().unwrap_or_default().to_owned()
}

/// Where tabs are that go with the browser.
#[derive(Default)]
pub(super) enum Apart {
    #[default]
    Nowhere,
    /// These wait for it.
    Asked(Vec<TabId>),
    Here(String),
}

pub(super) struct Pilot {
    pipe: ChildStdin,
    news: Sender<(TabId, News)>,
    pub(super) pictures: mpsc::Sender<Sketch>,
    pub(super) downloads: AbsPath,
    last: u64,
    pub(super) waiting: BTreeMap<u64, Wait>,
    pub(super) tabs: BTreeMap<TabId, Tab>,
    /// Pages and frames.
    pub(super) sessions: BTreeMap<String, TabId>,
    /// Pages that came before the browser said which order they belong to.
    pub(super) unclaimed: Vec<Arrived>,
    pub(super) apart: Apart,
    /// What is loaded for the user, and under which name.
    pub(super) saving: BTreeMap<String, (TabId, String)>,
    /// Folders with pages of the user, and the name of each in addresses.
    pub(super) sites: Vec<(String, Site)>,
    by_pages: u64,
    pub(super) is_dark: bool,
}

/// A page that the browser has made.
pub(super) struct Arrived {
    pub(super) page: String,
    pub(super) session: String,
    /// The page that opened it.
    pub(super) opener: Option<String>,
}

impl Pilot {
    pub(super) fn new(
        pipe: ChildStdin,
        news: Sender<(TabId, News)>,
        pictures: mpsc::Sender<Sketch>,
        downloads: AbsPath,
    ) -> Self {
        Self {
            pipe,
            news,
            pictures,
            downloads,
            last: 0,
            waiting: BTreeMap::new(),
            tabs: BTreeMap::new(),
            sessions: BTreeMap::new(),
            unclaimed: Vec::new(),
            apart: Apart::default(),
            saving: BTreeMap::new(),
            sites: Vec::new(),
            by_pages: TabId::BY_PAGES,
            is_dark: false,
        }
    }

    /// Asks to hear of every page, and of each before it does anything.
    pub(super) fn begin(&mut self) {
        self.ask("Target.setDiscoverTargets", json!({ "discover": true }));
        self.ask("Target.setAutoAttach", waits_for_us());
        self.save_into_downloads(None);
    }

    /// Lets it write down what it keeps and end.
    pub(super) fn end(&mut self) {
        self.ask("Browser.close", json!({}));
    }

    pub(super) fn save_into_downloads(&mut self, apart: Option<&str>) {
        let folder = self.downloads.as_path().to_string_lossy().into_owned();
        // With names that nothing else has. The app gives the right ones, since the browser
        // would overwrite files.
        let mut how = json!({
            "behavior": "allowAndName",
            "downloadPath": folder,
            "eventsEnabled": true,
        });
        if let Some(apart) = apart {
            how["browserContextId"] = apart.into();
        }
        self.ask("Browser.setDownloadBehavior", how);
    }

    /// Sends a message that is about no page.
    pub(super) fn ask(&mut self, method: &str, with: Value) -> u64 {
        self.send(None, method, with)
    }

    /// Sends a message to a page. Does nothing if there is none yet.
    pub(super) fn to(&mut self, tab: TabId, method: &str, with: Value) -> Option<u64> {
        let session = self.tabs.get(&tab)?.session.clone()?;
        Some(self.send(Some(&session), method, with))
    }

    pub(super) fn send(&mut self, session: Option<&str>, method: &str, with: Value) -> u64 {
        self.last += 1;
        let mut message = json!({ "id": self.last, "method": method });
        message["params"] = with;
        if let Some(session) = session {
            message["sessionId"] = session.into();
        }
        write(&mut self.pipe, &message);
        self.last
    }

    pub(super) fn tell(&self, tab: TabId, news: News) {
        // Fails only if nobody listens any more, and then the orders end as well.
        let _ = self.news.send_blocking((tab, news));
    }

    pub(super) fn next_by_page(&mut self) -> TabId {
        self.by_pages += 1;
        TabId(self.by_pages)
    }

    /// Makes the page for a tab.
    pub(super) fn open(&mut self, tab: TabId, session: Session) {
        let apart = match session {
            Session::Kept => None,
            Session::Passing => match &mut self.apart {
                Apart::Here(apart) => Some(apart.clone()),
                Apart::Asked(tabs) => return tabs.push(tab),
                Apart::Nowhere => {
                    self.apart = Apart::Asked(vec![tab]);
                    let id = self.ask("Target.createBrowserContext", json!({}));
                    self.waiting.insert(id, Wait::Apart);
                    return;
                }
            },
        };
        self.open_in(tab, apart.as_deref());
    }

    pub(super) fn open_in(&mut self, tab: TabId, apart: Option<&str>) {
        let mut how = json!({ "url": "about:blank" });
        if let Some(apart) = apart {
            how["browserContextId"] = apart.into();
        }
        let id = self.ask("Target.createTarget", how);
        self.waiting.insert(id, Wait::Made(tab));
    }

    /// A page is there, and waits until we let it go on.
    pub(super) fn settle(&mut self, id: TabId, arrived: Arrived) {
        let session = arrived.session;
        let Some(tab) = self.tabs.get_mut(&id) else {
            // The user closed the tab before it was there.
            self.ask("Target.closeTarget", json!({ "targetId": arrived.page }));
            return;
        };
        tab.session = Some(session.clone());
        tab.page = arrived.page;
        let early = std::mem::take(&mut tab.early);
        let is_by_page = tab.may_be_early;
        self.sessions.insert(session.clone(), id);
        self.prepare(&session);
        self.to(id, "Page.enable", json!({}));
        self.to(id, "Inspector.enable", json!({}));
        let picks = json!({ "enabled": true });
        self.to(id, "Page.setInterceptFileChooserDialog", picks);
        self.look(id);
        self.darken(id);
        self.stream(id);
        self.send(Some(&session), "Runtime.runIfWaitingForDebugger", json!({}));
        // It may have failed before we listened, and nobody tells us about that now.
        if is_by_page && let Some(asked) = self.to(id, "Page.getFrameTree", json!({})) {
            self.waiting.insert(asked, Wait::Began(id));
        }
        for order in early {
            self.obey(id, order);
        }
    }

    /// What pages and frames have in common.
    pub(super) fn prepare(&mut self, session: &str) {
        let send = |pilot: &mut Self, method, with| pilot.send(Some(session), method, with);
        send(self, "Runtime.enable", json!({}));
        let ours = json!({ "name": "onyxTell", "executionContextName": "onyx" });
        send(self, "Runtime.addBinding", ours);
        let helper = json!({ "source": include_str!("helper.js"), "worldName": "onyx", "runImmediately": true });
        send(self, "Page.enable", json!({}));
        send(self, "Page.addScriptToEvaluateOnNewDocument", helper);
        let page = json!({ "source": include_str!("page.js"), "runImmediately": true });
        send(self, "Page.addScriptToEvaluateOnNewDocument", page);
        let patterns = json!({ "patterns": [{ "urlPattern": super::local::ALL }] });
        send(self, "Fetch.enable", patterns);
        send(self, "Target.setAutoAttach", waits_for_us());
    }

    /// The address for what the user wants to see.
    pub(super) fn address_of(&mut self, target: &Target) -> String {
        match target {
            Target::Web(address) => address.clone(),
            Target::Page(site) => self.local_address(site),
        }
    }
}

/// Pages that open from now on belong to us as well, and stand still at first.
fn waits_for_us() -> Value {
    json!({ "autoAttach": true, "waitForDebuggerOnStart": true, "flatten": true })
}
