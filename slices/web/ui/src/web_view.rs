//! [`WebView`]: a tab with a page.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, CursorStyle, Entity, EventEmitter, FocusHandle, Focusable, Pixels,
    RenderImage, SharedString, Subscription, Task, Window,
};
use onyx_core::AbsPath;
use onyx_web::{Address, Order, Session, TabId, Target, Viewport, readable};

use crate::WebModel;

mod asking;
mod bar;
mod finding;
mod hearing;
mod keys;
mod menus;
mod notice;
mod page;
mod pointer;
mod render;
mod visiting;

use asking::Question;
use finding::Find;
use menus::Menu;
use notice::Notice;

/// What a tab shall show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    /// Nothing yet: the user writes an address.
    Nothing,
    /// Whatever this leads to.
    Address(Address),
    /// A file, seen from the folder in which the user works.
    File(AbsPath, Option<AbsPath>),
    /// A tab that a page has opened.
    Came(TabId),
}

/// What only the app can do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebEvent {
    /// The title or the address is another one.
    Changed,
    /// A page has opened a tab, which needs a [`Goal::Came`] to be seen.
    TabCame {
        /// Its number.
        tab: TabId,
        /// Whether the user wants to stay here, as with a held Ctrl.
        behind: bool,
    },
    /// The user wants this in another tab, but stays here.
    TabWanted(Address),
    /// The page is done and the tab can go.
    Done,
    /// The user wants to edit the page.
    SourceWanted(AbsPath),
    /// The user wants to see this file in its folder.
    FolderWanted(AbsPath),
    /// The browser of the user shall show this.
    OutsideWanted(Address),
    /// The user wants to choose another engine.
    SettingsWanted,
}

/// Why there is no page to be seen.
struct Trouble {
    title: SharedString,
    words: SharedString,
}

/// See the module.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own, and all of them can be true together"
)]
pub struct WebView {
    model: Entity<WebModel>,
    tab: TabId,
    /// Whether the engine knows the tab.
    is_open: bool,
    session: Session,
    target: Option<Target>,
    /// A file whose surroundings are still looked at, or that was not there, with the
    /// folder from which it is seen.
    sought: Option<(AbsPath, Option<AbsPath>)>,
    title: SharedString,
    is_busy: bool,
    can_go: (bool, bool),
    picture: Option<Arc<RenderImage>>,
    /// Pictures that came while nobody was looking.
    unseen: u8,
    is_shown: bool,
    trouble: Option<Trouble>,
    notice: Option<Notice>,
    question: Option<Question>,
    menu: Option<Menu>,
    find: Option<Find>,
    cursor: CursorStyle,
    /// Where the page is in the window.
    place: Rc<Cell<Bounds<Pixels>>>,
    view: Option<Viewport>,
    zoom: f64,
    is_dark: bool,
    has_keys: bool,
    /// Whether the last press meant a tab behind this one.
    meant_behind: bool,
    /// A button that went down on the page.
    pressed: Option<gpui_kit::MouseButton>,
    /// What an input method shows before it is done.
    composed: Option<String>,
    address: Entity<InputState>,
    /// The field shows another address than the page has.
    is_address_old: bool,
    focus: FocusHandle,
    finding_file: Task<()>,
    _hears: [Subscription; 3],
}

impl EventEmitter<WebEvent> for WebView {}

impl WebView {
    /// A tab for this.
    pub fn new(goal: Goal, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let model = WebModel::shared(cx);
        let came = if let Goal::Came(tab) = goal {
            Some(tab)
        } else {
            None
        };
        let this = cx.weak_entity();
        let tab = model.update(cx, |model, cx| {
            model.measure(window, cx);
            model.join(came, this)
        });
        let address =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search or write an address"));
        let hears = [
            cx.observe(&model, |_, _, cx| cx.notify()),
            cx.subscribe_in(
                &address,
                window,
                |view, _, event: &InputEvent, window, cx| match event {
                    InputEvent::PressEnter { .. } => view.take_address(window, cx),
                    InputEvent::Blur => {
                        view.is_address_old = true;
                        cx.notify();
                    }
                    InputEvent::Change | InputEvent::Focus => {}
                },
            ),
            cx.on_release(|view, cx| {
                view.model.update(cx, |model, cx| model.leave(view.tab, cx));
                if let Some(picture) = view.picture.take() {
                    cx.drop_image(picture, None);
                }
            }),
        ];
        let mut view = Self {
            tab,
            is_open: came.is_some(),
            session: Session::Passing,
            target: None,
            sought: None,
            title: SharedString::default(),
            is_busy: false,
            can_go: (false, false),
            picture: None,
            unseen: 0,
            is_shown: true,
            trouble: None,
            notice: None,
            question: None,
            menu: None,
            find: None,
            cursor: CursorStyle::Arrow,
            place: Rc::default(),
            view: None,
            zoom: 1.0,
            is_dark: false,
            has_keys: false,
            meant_behind: false,
            pressed: None,
            composed: None,
            address,
            is_address_old: false,
            focus: cx.focus_handle(),
            finding_file: Task::ready(()),
            _hears: hears,
            model,
        };
        match goal {
            Goal::Nothing => {}
            Goal::Address(address) => view.go(address, cx),
            Goal::File(file, around) => view.show_file(file, around, cx),
            Goal::Came(tab) => {
                let early = view.model.update(cx, |model, _| model.take_early(tab));
                for news in early {
                    view.hear(news, cx);
                }
            }
        }
        view
    }

    fn send(&self, order: Order, cx: &App) {
        if self.is_open {
            self.model.read(cx).send(self.tab, order);
        }
    }

    /// What is shown, as an address that leads back to it. `None` for an empty tab.
    #[must_use]
    pub fn address(&self) -> Option<Address> {
        if let Some((file, _)) = &self.sought {
            return Some(Address::File(file.clone()));
        }
        match self.target.as_ref()? {
            Target::Web(address) => Address::parse_exact(address),
            Target::Page(_) => self.file().map(Address::File),
        }
    }

    /// The file of this computer that is shown.
    #[must_use]
    pub fn file(&self) -> Option<AbsPath> {
        if let Some((file, _)) = &self.sought {
            return Some(file.clone());
        }
        match self.target.as_ref()? {
            Target::Page(site) => AbsPath::parse(site.file()?).ok(),
            Target::Web(_) => None,
        }
    }

    /// Whether nothing was visited here yet.
    pub(super) const fn is_empty(&self) -> bool {
        self.target.is_none() && self.sought.is_none() && !self.is_open
    }

    /// What the page calls itself, or else where it is.
    #[must_use]
    pub fn title(&self) -> SharedString {
        if !self.title.is_empty() {
            return self.title.clone();
        }
        let file = self.file().and_then(|file| file.name());
        if let Some(name) = file {
            return name.display().to_string().into();
        }
        let address = self.target.as_ref().map_or_default(readable);
        match address
            .split("://")
            .nth(1)
            .and_then(|it| it.split('/').next())
        {
            Some(host) => host.to_owned().into(),
            None => "New browser tab".into(),
        }
    }
}

impl Focusable for WebView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        // There is nothing else to do in an empty tab.
        if self.is_empty() {
            self.address.focus_handle(cx)
        } else {
            self.focus.clone()
        }
    }
}
