//! Does what the app orders, in the words of the browser.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::keys;
use super::pilot::{Pilot, Wait};
use super::tab::Tab;
use crate::browsing::{Answer, Button, Held, Key, Order, TabId, Viewport};

/// Two presses are a double click if they are that close.
const DOUBLE: (Duration, f64) = (Duration::from_millis(500), 5.0);

impl Pilot {
    pub(super) fn obey(&mut self, id: TabId, order: Order) {
        if let Order::Open {
            session,
            view,
            dark,
        } = order
        {
            self.is_dark = dark;
            self.tabs.insert(id, Tab::new(view));
            return self.open(id, session);
        }
        let Some(tab) = self.tabs.get_mut(&id) else {
            return;
        };
        if tab.session.is_none() && !matches!(order, Order::Close) {
            return tab.early.push(order);
        }
        match order {
            Order::Open { .. } => {}
            Order::Close => self.close(id),
            Order::Visit(target) => {
                let address = self.address_of(&target);
                self.go(id, address);
            }
            Order::Back => self.step(id, false),
            Order::Forward => self.step(id, true),
            Order::Reload => {
                tab.ours = true;
                self.to(id, "Page.reload", json!({}));
            }
            Order::Stop => {
                self.to(id, "Page.stopLoading", json!({}));
            }
            Order::Look(view) => {
                tab.resize(view);
                self.look(id);
                // Otherwise the pictures keep the size that they had.
                self.stream(id);
            }
            Order::Show(shown) => {
                tab.is_shown = shown;
                self.stream(id);
            }
            Order::Focus(has_keys) => {
                let with = json!({ "enabled": has_keys });
                self.to(id, "Emulation.setFocusEmulationEnabled", with);
            }
            Order::Dark(dark) => {
                self.is_dark = dark;
                self.darken(id);
            }
            Order::Move { at, held } => {
                tab.pointer = at;
                let with = mouse("mouseMoved", at, held);
                self.to(id, "Input.dispatchMouseEvent", with);
            }
            Order::Press {
                button,
                down,
                at,
                held,
            } => self.press(id, button, down, at, held),
            Order::Scroll { by, at, held } => {
                tab.pointer = at;
                let mut with = mouse("mouseWheel", at, held);
                with["deltaX"] = (-by.0).into();
                with["deltaY"] = (-by.1).into();
                self.to(id, "Input.dispatchMouseEvent", with);
            }
            Order::Key { key, down, held } => self.key(id, &key, down, held),
            Order::Clipboard(text) => tab.clipboard = text,
            Order::Answer(answer) => {
                let with = match answer {
                    Answer::Yes(text) => json!({ "accept": true, "promptText": text }),
                    Answer::No => json!({ "accept": false }),
                };
                self.to(id, "Page.handleJavaScriptDialog", with);
            }
            Order::Pick(item) => self.pick(id, item),
            Order::Files(files) => {
                if let Some(node) = tab.chooser.take()
                    && !files.is_empty()
                {
                    let files: Vec<_> = files.iter().map(|it| it.to_string_lossy()).collect();
                    let with = json!({ "files": files, "backendNodeId": node });
                    self.to(id, "DOM.setFileInputFiles", with);
                }
            }
            Order::Find { text, back } => self.find(id, &text, back),
        }
    }

    fn close(&mut self, id: TabId) {
        if let Some(tab) = self.tabs.remove(&id)
            && !tab.page.is_empty()
        {
            self.ask("Target.closeTarget", json!({ "targetId": tab.page }));
        }
        self.sessions.retain(|_, tab| *tab != id);
    }

    pub(super) fn go(&mut self, id: TabId, address: String) {
        if let Some(tab) = self.tabs.get_mut(&id) {
            tab.ours = true;
        }
        let asked = self.to(id, "Page.navigate", json!({ "url": address }));
        if let Some(asked) = asked {
            self.waiting.insert(asked, Wait::Went(id, address));
        }
    }

    fn step(&mut self, id: TabId, forward: bool) {
        let Some(tab) = self.tabs.get_mut(&id) else {
            return;
        };
        let (at, pages) = &tab.history;
        let next = if forward {
            at.checked_add(1)
        } else {
            at.checked_sub(1)
        };
        if let Some((entry, _)) = next.and_then(|next| pages.get(next)) {
            let with = json!({ "entryId": entry });
            tab.ours = true;
            self.to(id, "Page.navigateToHistoryEntry", with);
        }
    }

    pub(super) fn look(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get(&id) else {
            return;
        };
        let (
            Viewport {
                width,
                height,
                scale,
                ..
            },
            pixels,
        ) = (tab.view, tab.pixels());
        let with = json!({
            "width": width.max(1),
            "height": height.max(1),
            "deviceScaleFactor": scale,
            "mobile": false,
        });
        self.to(id, "Emulation.setDeviceMetricsOverride", with);
        // Without this, the pictures have the size of a screen with large pixels.
        let with = json!({ "width": pixels.0, "height": pixels.1 });
        self.to(id, "Emulation.setVisibleSize", with);
    }

    pub(super) fn darken(&mut self, id: TabId) {
        let value = if self.is_dark { "dark" } else { "light" };
        let feature = json!({ "name": "prefers-color-scheme", "value": value });
        let with = json!({ "features": [feature] });
        self.to(id, "Emulation.setEmulatedMedia", with);
    }

    /// Starts or ends the stream of pictures.
    pub(super) fn stream(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get(&id) else {
            return;
        };
        let is_shown = tab.is_shown;
        self.to(id, "Page.stopScreencast", json!({}));
        if is_shown {
            let with = json!({ "format": "jpeg", "quality": 92, "everyNthFrame": 1 });
            self.to(id, "Page.startScreencast", with);
        }
    }

    fn press(&mut self, id: TabId, button: Button, down: bool, at: (f64, f64), held: Held) {
        let Some(tab) = self.tabs.get_mut(&id) else {
            return;
        };
        tab.pointer = at;
        if down {
            let now = Instant::now();
            let count = match tab.pressed {
                Some((when, place, count))
                    if now - when < DOUBLE.0
                        && (place.0 - at.0).abs() < DOUBLE.1
                        && (place.1 - at.1).abs() < DOUBLE.1 =>
                {
                    count + 1
                }
                Some(_) | None => 1,
            };
            tab.pressed = Some((now, at, count));
        }
        let count = tab.pressed.map_or(1, |(_, _, count)| count);
        let mut with = mouse(
            if down {
                "mousePressed"
            } else {
                "mouseReleased"
            },
            at,
            held,
        );
        with["button"] = match button {
            Button::Left => "left",
            Button::Middle => "middle",
            Button::Right => "right",
        }
        .into();
        with["clickCount"] = count.into();
        self.to(id, "Input.dispatchMouseEvent", with);
    }

    fn key(&mut self, id: TabId, key: &Key, down: bool, held: Held) {
        // The clipboard of a browser without a window is its own. So we paste.
        if held.control && !held.alt && matches!(key, Key::Writes('v' | 'V')) {
            if down {
                self.paste(id);
            }
            return;
        }
        self.to(id, "Input.dispatchKeyEvent", keys::event(key, down, held));
    }

    /// Offers the text to the page, which may do with it what it likes.
    fn paste(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get(&id) else {
            return;
        };
        let text = tab.clipboard.clone();
        if text.is_empty() {
            return;
        }
        let Some(context) = tab.context.clone() else {
            self.to(id, "Input.insertText", json!({ "text": text }));
            return;
        };
        let with = json!({
            "expression": format!("onyxPaste({})", Value::from(text.as_str())),
            "contextId": context,
            "userGesture": true,
            "returnByValue": true,
        });
        if let Some(asked) = self.to(id, "Runtime.evaluate", with) {
            self.waiting.insert(asked, Wait::Pasted(id, text));
        }
    }

    fn pick(&mut self, id: TabId, item: Option<u32>) {
        let list = self.tabs.get_mut(&id).and_then(|tab| tab.list.take());
        let (Some((session, context, numbers)), Some(item)) = (list, item) else {
            return;
        };
        let number = usize::try_from(item).ok().and_then(|it| numbers.get(it));
        if let Some(number) = number.filter(|number| **number >= 0) {
            let with = json!({
                "expression": format!("onyxPick({number})"),
                "contextId": context,
                "userGesture": true,
            });
            self.send(Some(&session), "Runtime.evaluate", with);
        }
    }

    fn find(&mut self, id: TabId, text: &str, back: bool) {
        let words = Value::from(text);
        let expression = if text.is_empty() {
            "getSelection().removeAllRanges()".to_owned()
        } else {
            format!("window.find({words}, false, {back}, true)")
        };
        let asked = self.to(id, "Runtime.evaluate", json!({ "expression": expression }));
        if let Some(asked) = asked
            && !text.is_empty()
        {
            self.waiting.insert(asked, Wait::Found(id));
        }
    }
}

fn mouse(kind: &str, at: (f64, f64), held: Held) -> Value {
    json!({ "type": kind, "x": at.0, "y": at.1, "modifiers": keys::held_number(held) })
}
