//! Leads the tab to another page, and begins anew when the engine or the session changes.

use gpui_kit::{AppContext as _, Context, Task, Window};
use onyx_core::AbsPath;
use onyx_ui::ActiveSettings as _;
use onyx_web::{Address, Choice, Order, Session, Settings, Target, is_part, site_for};

use super::{Trouble, WebEvent, WebView};

impl WebView {
    /// Goes somewhere else.
    pub fn go(&mut self, address: Address, cx: &mut Context<Self>) {
        match address {
            Address::Web(address) => self.visit(Target::Web(address), cx),
            Address::File(file) => self.show_file(file, None, cx),
        }
    }

    pub(super) fn show_file(
        &mut self,
        file: AbsPath,
        around: Option<AbsPath>,
        cx: &mut Context<Self>,
    ) {
        self.sought = Some((file.clone(), around.clone()));
        (self.trouble, self.is_address_old) = (None, true);
        let looked = file.clone();
        let found = cx.background_spawn(async move {
            let is_there = looked.as_path().is_file();
            is_there
                .then(|| site_for(&looked, around.as_ref()))
                .flatten()
        });
        self.finding_file = cx.spawn(async move |view, cx| {
            let site = found.await;
            // Fails when the tab has closed.
            let _ = view.update(cx, |view, cx| match site {
                Some(site) => view.visit(Target::Page(site), cx),
                None => view.fail(
                    &file.as_path().display().to_string(),
                    "There is no such file.",
                    cx,
                ),
            });
        });
        cx.emit(WebEvent::Changed);
        cx.notify();
    }

    fn visit(&mut self, target: Target, cx: &mut Context<Self>) {
        let keeps = cx.settings::<Settings>().keeps_logins;
        let session = match target {
            Target::Web(_) if keeps => Session::Kept,
            Target::Web(_) | Target::Page(_) => Session::Passing,
        };
        if self.is_open && session != self.session {
            self.begin_anew(cx);
        }
        (self.trouble, self.notice, self.find) = (None, None, None);
        (self.sought, self.finding_file) = (None, Task::ready(()));
        self.target = Some(target.clone());
        self.session = session;
        self.is_address_old = true;
        if self.is_open {
            self.send(Order::Visit(target), cx);
        }
        self.is_busy = true;
        cx.emit(WebEvent::Changed);
        cx.notify();
    }

    /// Takes another tab of the engine, since one cannot change its session.
    fn begin_anew(&mut self, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        let old = self.tab;
        self.tab = self.model.update(cx, |model, cx| {
            let tab = model.join(None, this);
            model.leave(old, cx);
            tab
        });
        self.forget_engine(cx);
    }

    /// The engine has ended, and with it all that it knew.
    pub(crate) fn forget_engine(&mut self, cx: &mut Context<Self>) {
        self.is_open = false;
        (self.view, self.question, self.menu) = (None, None, None);
        (self.is_busy, self.can_go) = (false, (false, false));
        self.has_keys = false;
        if let Some(picture) = self.picture.take() {
            cx.drop_image(picture, None);
        }
        cx.notify();
    }

    pub(super) fn fail(&mut self, title: &str, words: &str, cx: &mut Context<Self>) {
        self.trouble = Some(Trouble {
            title: title.to_owned().into(),
            words: words.to_owned().into(),
        });
        self.is_busy = false;
        cx.notify();
    }

    pub(super) fn take_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.address.read(cx).value();
        let settings = cx.settings::<Settings>();
        let home = AbsPath::parse(std::env::home_dir().unwrap_or_default()).ok();
        if let Some(address) = Address::parse(&typed, settings.search, home.as_ref()) {
            if settings.engine == Choice::UsersBrowser {
                return cx.emit(WebEvent::OutsideWanted(address));
            }
            window.focus(&self.focus, cx);
            self.go(address, cx);
        }
    }

    /// A file was saved. The page is shown anew if it is made of it.
    pub fn note_saved(&mut self, file: &AbsPath, cx: &mut Context<Self>) {
        if let Some(Target::Page(site)) = &self.target
            && is_part(site, file)
        {
            self.load_again(cx);
        }
    }

    /// Loads the page again, as after it was saved.
    pub fn load_again(&mut self, cx: &mut Context<Self>) {
        if let Some((file, around)) = self.sought.clone() {
            self.show_file(file, around, cx);
        } else if self.is_open && self.trouble.is_none() {
            self.send(Order::Reload, cx);
        } else if let Some(target) = self.target.clone() {
            self.visit(target, cx);
        }
    }
}
