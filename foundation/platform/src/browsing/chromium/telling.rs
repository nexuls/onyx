//! What a page and our script beside it tell: where it is, its title, its lists.

use serde_json::{Value, json};

use super::pilot::{Pilot, Wait, text};
use crate::browsing::news::{MenuItem, Pointing};
use crate::browsing::{News, TabId};

impl Pilot {
    pub(super) fn look_up_history(&mut self, id: TabId) {
        if let Some(asked) = self.to(id, "Page.getNavigationHistory", json!({})) {
            self.waiting.insert(asked, Wait::History(id));
        }
    }

    pub(super) fn take_history(&mut self, id: TabId, result: &Value) {
        let Some(tab) = self.tabs.get_mut(&id) else {
            return;
        };
        let pages = result["entries"].as_array().into_iter().flatten();
        let pages = pages.filter_map(|page| Some((page["id"].as_i64()?, text(&page["url"]))));
        let mut pages: Vec<_> = pages.collect();
        let mut at = result["currentIndex"]
            .as_u64()
            .map_or(0, |at| usize::try_from(at).unwrap_or(0));
        // Each tab begins with nothing, and nobody wants to go back to that.
        if pages.len() > 1 && at > 0 && pages[0].1 == "about:blank" {
            pages.remove(0);
            at -= 1;
        }
        let here = pages.get(at).map(|(_, address)| address.clone());
        let loading = News::Loading {
            busy: tab.is_busy,
            back: at > 0,
            forward: at + 1 < pages.len(),
        };
        tab.history = (at, pages);
        if let Some(address) = here.filter(|it| it != "about:blank" && !it.is_empty()) {
            let target = self.target_at(&address);
            self.tell(id, News::At(target));
        }
        self.tell(id, loading);
    }

    /// Something from our script beside a page. That shares a process with the page, so it
    /// is not trusted either.
    pub(super) fn hear_helper(&mut self, id: TabId, session: &str, with: &Value) {
        if with["name"] != "onyxTell" {
            return;
        }
        let said = with["payload"].as_str().unwrap_or_default();
        let Ok((what, value)) = serde_json::from_str::<(String, Value)>(said) else {
            return;
        };
        match what.as_str() {
            "pointer" => {
                let pointing = Pointing::named(value.as_str().unwrap_or_default());
                self.tell(id, News::Pointing(pointing));
            }
            "title" => self.tell(id, News::Title(text(&value))),
            "copied" => self.tell(id, News::Copied(text(&value))),
            "menu" => {
                let link = value.as_str().map(str::to_owned);
                let target = link.as_deref().map(|link| self.target_at(link));
                let file = target.and_then(|target| target.file());
                self.tell(id, News::ContextMenu { link, file });
            }
            "list" => self.open_list(id, session, &with["executionContextId"], &value),
            _ => {}
        }
    }

    fn open_list(&mut self, id: TabId, session: &str, context: &Value, list: &Value) {
        let Some(tab) = self.tabs.get_mut(&id) else {
            return;
        };
        let rows = || list["items"].as_array().into_iter().flatten();
        let numbers = rows()
            .map(|row| row["index"].as_i64().unwrap_or(-1))
            .collect();
        let items = rows().map(|row| MenuItem {
            label: text(&row["label"]),
            chosen: row["chosen"] == true,
            available: row["off"] != true && row["index"].as_i64() >= Some(0),
        });
        let side = |name: &str| list[name].as_f64().unwrap_or_default();
        let at = (tab.pointer.0 + side("left"), tab.pointer.1 + side("top"));
        tab.list = Some((session.to_owned(), context.clone(), numbers));
        let menu = News::Menu {
            at,
            width: side("width"),
            items: items.collect(),
        };
        self.tell(id, menu);
    }
}
