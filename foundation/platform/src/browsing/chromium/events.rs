//! Hears what the browser says, and tells the app what matters of it.

use serde_json::{Value, json};

use super::local;
use super::pilot::{Apart, Arrived, Pilot, Wait, text};
use super::tab::Tab;
use crate::browsing::news::{Kind, Saved};
use crate::browsing::{News, TabId};

impl Pilot {
    pub(super) fn hear(&mut self, message: &Value) {
        if let Some(id) = message["id"].as_u64() {
            if let Some(wait) = self.waiting.remove(&id) {
                self.take_answer(wait, message);
            } else if let Some(error) = message.get("error") {
                log::debug!("the browser refused something: {error}");
            }
            return;
        }
        let with = &message["params"];
        let method = message["method"].as_str().unwrap_or_default();
        let Some(session) = message["sessionId"].as_str() else {
            return self.hear_browser(method, with);
        };
        if let Some(tab) = self.sessions.get(session).copied() {
            self.hear_page(tab, session, method, with);
        }
    }

    fn take_answer(&mut self, wait: Wait, message: &Value) {
        let result = &message["result"];
        match wait {
            Wait::Made(tab) => {
                let page = text(&result["targetId"]);
                // Usually it came before this answer.
                let at = self.unclaimed.iter().position(|it| it.page == page);
                if let Some(at) = at {
                    let arrived = self.unclaimed.swap_remove(at);
                    self.settle(tab, arrived);
                } else if let Some(tab) = self.tabs.get_mut(&tab) {
                    tab.page = page;
                }
            }
            Wait::Apart => {
                let apart = text(&result["browserContextId"]);
                self.save_into_downloads(Some(&apart));
                let before = std::mem::replace(&mut self.apart, Apart::Here(apart.clone()));
                if let Apart::Asked(tabs) = before {
                    for tab in tabs {
                        self.open_in(tab, Some(&apart));
                    }
                }
            }
            Wait::Went(tab, address) => {
                // Loading something for the user ends the loading of a page as well.
                let why = text(&result["errorText"]);
                if !why.is_empty() && why != "net::ERR_ABORTED" {
                    self.tell(tab, News::Failed { address, why });
                }
            }
            Wait::Began(tab) => {
                let failed = text(&result["frameTree"]["frame"]["unreachableUrl"]);
                self.begins_again(tab, &failed);
            }
            Wait::History(tab) => self.take_history(tab, result),
            Wait::Pasted(tab, pasted) => {
                // It is `false` if the page has dealt with it.
                if result["result"]["value"] != false {
                    self.to(tab, "Input.insertText", json!({ "text": pasted }));
                }
            }
            Wait::Found(tab) => {
                let found = result["result"]["value"] == true;
                self.tell(tab, News::Found(found));
            }
        }
    }

    fn hear_browser(&mut self, method: &str, with: &Value) {
        match method {
            "Target.attachedToTarget" => {
                let info = &with["targetInfo"];
                let arrived = Arrived {
                    page: text(&info["targetId"]),
                    session: text(&with["sessionId"]),
                    opener: info["openerId"].as_str().map(str::to_owned),
                };
                self.arrive(&text(&info["type"]), arrived);
            }
            "Target.targetDestroyed" => {
                if let Some(tab) = self.tab_with_page(&with["targetId"]) {
                    self.tell(tab, News::Done);
                }
            }
            "Browser.downloadWillBegin" => {
                let name = text(&with["suggestedFilename"]);
                let tab = self.tab_with_page(&with["frameId"]);
                if let Some(tab) = tab.or_else(|| self.tabs.keys().next().copied()) {
                    self.saving.insert(text(&with["guid"]), (tab, name.clone()));
                    self.tell(tab, News::Saved(Saved::Began(name)));
                }
            }
            "Browser.downloadProgress" if with["state"] != "inProgress" => {
                let guid = text(&with["guid"]);
                let Some((tab, name)) = self.saving.remove(&guid) else {
                    return;
                };
                let saved = if with["state"] == "completed" {
                    let at = self.downloads.as_path().join(&guid);
                    Saved::Unnamed { at, name }
                } else {
                    Saved::Failed("the connection ended".into())
                };
                self.tell(tab, News::Saved(saved));
            }
            _ => {}
        }
    }

    fn tab_with_page(&self, page: &Value) -> Option<TabId> {
        let page = page.as_str().filter(|page| !page.is_empty())?;
        let mut tabs = self.tabs.iter();
        tabs.find(|(_, tab)| tab.page == page).map(|(id, _)| *id)
    }

    /// Something new waits for us.
    fn arrive(&mut self, kind: &str, arrived: Arrived) {
        if kind != "page" {
            // Helpers of pages, which need nothing of us.
            let session = arrived.session;
            self.send(Some(&session), "Runtime.runIfWaitingForDebugger", json!({}));
            return;
        }
        let ours = self.tabs.iter().find(|(_, tab)| tab.page == arrived.page);
        if let Some(id) = ours.map(|(id, _)| *id) {
            return self.settle(id, arrived);
        }
        if self.waiting.values().any(|it| matches!(it, Wait::Made(_))) && arrived.opener.is_none() {
            return self.unclaimed.push(arrived);
        }
        // A page has opened it.
        let opener = arrived.opener.as_deref().map(Value::from);
        let opener = opener.and_then(|page| self.tab_with_page(&page));
        // The browser opens one of its own at the start.
        let is_wanted = !self.sessions.is_empty();
        let opener = opener.or_else(|| self.tabs.keys().next().copied());
        let Some(opener) = opener.filter(|_| is_wanted) else {
            self.ask("Target.closeTarget", json!({ "targetId": arrived.page }));
            return;
        };
        let id = self.next_by_page();
        let (view, address) = self
            .tabs
            .get(&opener)
            .map(|tab| (tab.view, tab.address.clone()))
            .unzip();
        let Some(view) = view else {
            return;
        };
        let mut tab = Tab::new(view);
        // What a page may see, the one that it opens may see as well.
        tab.address = address.unwrap_or_default();
        tab.may_be_early = true;
        self.tabs.insert(id, tab);
        self.tell(opener, News::TabCame(id));
        self.settle(id, arrived);
    }

    /// A tab that a page opens may begin to load before we can answer, and fails. Then it
    /// does so again, once.
    fn begins_again(&mut self, id: TabId, failed: &str) -> bool {
        let Some(tab) = self.tabs.get_mut(&id) else {
            return false;
        };
        let was_early = tab.may_be_early && !failed.is_empty();
        if was_early {
            tab.may_be_early = false;
        }
        let may = was_early && local::is_local(failed) && local::is_local(&tab.address);
        if may {
            self.go(id, failed.to_owned());
        }
        may
    }

    fn hear_page(&mut self, id: TabId, session: &str, method: &str, with: &Value) {
        let Some(tab) = self.tabs.get_mut(&id) else {
            return;
        };
        match method {
            "Page.screencastFrame" => {
                let number = json!({ "sessionId": with["sessionId"] });
                // Fails only if its thread has ended, and then so does all of this.
                let _ = self.pictures.send((id, text(&with["data"])));
                let side = |name: &str| with["metadata"][name].as_f64().unwrap_or_default();
                let again = tab.needs_retake((side("deviceWidth"), side("deviceHeight")));
                self.send(Some(session), "Page.screencastFrameAck", number);
                if again {
                    self.stream(id);
                }
            }
            "Fetch.requestPaused" => self.answer_request(id, session, with),
            "Runtime.bindingCalled" => self.hear_helper(id, session, with),
            "Runtime.executionContextCreated" => {
                let context = &with["context"];
                if context["name"] == "onyx" && context["auxData"]["frameId"] == tab.page.as_str() {
                    tab.context = Some(context["id"].clone());
                }
            }
            "Page.frameStartedLoading" | "Page.frameStoppedLoading"
                if with["frameId"] == tab.page.as_str() =>
            {
                tab.is_busy = method == "Page.frameStartedLoading";
                self.look_up_history(id);
            }
            "Page.frameNavigated" if with["frame"].get("parentId").is_none() => {
                let frame = &with["frame"];
                let failed = text(&frame["unreachableUrl"]);
                if self.begins_again(id, &failed) {
                    return;
                }
                let Some(tab) = self.tabs.get_mut(&id) else {
                    return;
                };
                // The page that tells about an error comes late. The user may have asked for
                // the next one by then, which needs what the tab was allowed.
                if failed.is_empty() {
                    (tab.ours, tab.may_be_early) = (false, false);
                    tab.address = text(&frame["url"]);
                }
                (tab.list, tab.chooser) = (None, None);
                self.look_up_history(id);
            }
            "Page.navigatedWithinDocument" if with["frameId"] == tab.page.as_str() => {
                tab.address = text(&with["url"]);
                self.look_up_history(id);
            }
            "Page.javascriptDialogOpening" => {
                let kind = match with["type"].as_str().unwrap_or_default() {
                    "alert" => Kind::Alert,
                    "prompt" => Kind::Prompt,
                    "beforeunload" => Kind::Leave,
                    _ => Kind::Confirm,
                };
                let (text, usual) = (text(&with["message"]), text(&with["defaultPrompt"]));
                self.tell(id, News::Question { kind, text, usual });
            }
            "Page.fileChooserOpened" => {
                tab.chooser = Some(with["backendNodeId"].clone());
                let several = with["mode"] == "selectMultiple";
                self.tell(id, News::FilesWanted { several });
            }
            "Inspector.targetCrashed" => self.tell(id, News::Crashed),
            "Target.attachedToTarget" => {
                let child = text(&with["sessionId"]);
                if with["targetInfo"]["type"] == "iframe" {
                    self.sessions.insert(child.clone(), id);
                    self.prepare(&child);
                }
                self.send(Some(&child), "Runtime.runIfWaitingForDebugger", json!({}));
            }
            "Target.detachedFromTarget" => {
                self.sessions
                    .remove(with["sessionId"].as_str().unwrap_or_default());
            }
            _ => {}
        }
    }
}
