//! The lists that a page opens, and the menu of the right button.

use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClipboardItem, Context, DismissEvent, Entity, Focusable as _, Pixels, Point,
    Subscription, WeakEntity, Window, anchored, deferred, point, px,
};
use onyx_core::AbsPath;
use onyx_ui::tokens::space;
use onyx_ui::{MenuCommands as _, menu_row};
use onyx_web::{Address, MenuItem, Order, Target};

use super::{WebEvent, WebView};
use crate::actions::{EditSource, FindOnPage, GoBack, GoForward, LoadAgain, OpenOutside};

/// A list of the page, or the menu of the right button.
pub(super) struct Menu {
    about: About,
    open: Option<(Entity<PopupMenu>, Point<Pixels>, Subscription)>,
}

enum About {
    List {
        at: (f64, f64),
        width: f64,
        items: Vec<MenuItem>,
    },
    Page {
        link: Option<Link>,
    },
}

/// Where a link leads.
#[derive(Clone)]
pub(super) struct Link {
    /// As it can be written down.
    words: String,
    /// What Onyx may open of it.
    open: Option<Address>,
}

impl Menu {
    pub(super) const fn list(at: (f64, f64), width: f64, items: Vec<MenuItem>) -> Self {
        let about = About::List { at, width, items };
        Self { about, open: None }
    }

    pub(super) const fn context(link: Option<Link>) -> Self {
        let about = About::Page { link };
        Self { about, open: None }
    }

    /// Whether it still has to be drawn for the first time.
    pub(super) const fn waits(&self) -> bool {
        self.open.is_none()
    }
}

impl WebView {
    pub(super) fn read_link(&self, link: String, file: Option<PathBuf>) -> Link {
        let file = file.and_then(|file| AbsPath::parse(file).ok());
        // A website that knows where a file is must not get it opened.
        let is_local = matches!(self.target, Some(Target::Page(_)));
        match file.filter(|_| is_local) {
            Some(file) => Link {
                words: file.as_path().display().to_string(),
                open: Some(Address::File(file)),
            },
            None => Link {
                open: Address::parse_exact(&link).filter(|it| matches!(it, Address::Web(_))),
                words: link,
            },
        }
    }

    /// The page does not want its list any more.
    pub(super) fn close_list(&mut self) {
        let is_list = |menu: &Menu| matches!(menu.about, About::List { .. });
        self.menu = self.menu.take().filter(|menu| !is_list(menu));
    }

    pub(super) fn open_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = &self.menu else {
            return;
        };
        let this = cx.weak_entity();
        let (place, popup) = match &menu.about {
            About::List { at, width, items } => {
                #[allow(clippy::cast_possible_truncation, reason = "screens are small enough")]
                let side = |length: f64| px((length * self.zoom) as f32);
                let place = self.place.get().origin + point(side(at.0), side(at.1));
                let (items, width) = (items.clone(), side(*width));
                let popup = PopupMenu::build(window, cx, move |menu, _, _| {
                    let menu = menu.scrollable(true).max_h(px(320.0));
                    choices(menu, items, &this).min_w(width)
                });
                (place, popup)
            }
            About::Page { link } => {
                let way = link.clone();
                let is_file = self.file().is_some();
                let focus = self.focus.clone();
                let popup = PopupMenu::build(window, cx, move |menu, _, _| {
                    let menu = menu.action_context(focus);
                    match way {
                        Some(link) => for_link(menu, link, &this),
                        None => for_page(menu, is_file, &this),
                    }
                });
                (window.mouse_position(), popup)
            }
        };
        let gone = cx.subscribe_in(&popup, window, |view, _, _: &DismissEvent, window, cx| {
            let menu = view.menu.take();
            // If something was picked, this comes too late to matter.
            if menu.is_some_and(|it| matches!(it.about, About::List { .. })) {
                view.send(Order::Pick(None), cx);
            }
            window.focus(&view.focus, cx);
            cx.notify();
        });
        window.focus(&popup.focus_handle(cx), cx);
        if let Some(menu) = &mut self.menu {
            menu.open = Some((popup, place, gone));
        }
    }

    pub(super) fn menu(&self) -> Option<AnyElement> {
        let (popup, place, _) = self.menu.as_ref()?.open.as_ref()?;
        let menu = anchored()
            .position(*place)
            .snap_to_window_with_margin(space::SMALL)
            .child(popup.clone());
        Some(deferred(menu).with_priority(1).into_any_element())
    }
}

/// The items of a list. The others are headings or switched off.
fn choices(menu: PopupMenu, items: Vec<MenuItem>, view: &WeakEntity<WebView>) -> PopupMenu {
    let items = items.into_iter().zip(0..);
    items.fold(menu, |menu, (item, number)| {
        if !item.available {
            return menu.label(item.label);
        }
        let view = view.clone();
        let icon = if item.chosen {
            IconName::Check
        } else {
            IconName::Dot
        };
        menu.row(menu_row(item.label, icon).on_click(move |_, _, cx| {
            // Fails when the tab has closed.
            let _ = view.update(cx, |view, cx| {
                view.send(Order::Pick(Some(number)), cx);
                view.menu = None;
            });
        }))
    })
}

fn for_link(menu: PopupMenu, link: Link, view: &WeakEntity<WebView>) -> PopupMenu {
    let Link { words, open } = link;
    let tab = open.clone().map(|address| {
        let view = view.clone();
        menu_row("Open in a new tab", IconName::Plus).on_click(move |_, _, cx| {
            // Fails when the tab has closed.
            let _ = view.update(cx, |_, cx| cx.emit(WebEvent::TabWanted(address.clone())));
        })
    });
    let outside = open.map(|address| {
        let view = view.clone();
        menu_row("Open in the default browser", IconName::ExternalLink).on_click(move |_, _, cx| {
            let _ = view.update(cx, |_, cx| {
                cx.emit(WebEvent::OutsideWanted(address.clone()));
            });
        })
    });
    let copy = menu_row("Copy the address", IconName::Link).on_click(move |_, _, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(words.clone()));
    });
    let rows = tab.into_iter().chain(outside).chain([copy]);
    rows.fold(menu, onyx_ui::MenuCommands::row)
}

fn for_page(menu: PopupMenu, is_file: bool, view: &WeakEntity<WebView>) -> PopupMenu {
    let key = |label: &'static str, icon: IconName, letter: char| {
        let view = view.clone();
        menu_row(label, icon).on_click(move |_, _, cx| {
            // Fails when the tab has closed.
            let _ = view.update(cx, |view, cx| {
                if letter == 'v' {
                    view.send_clipboard(cx);
                }
                view.press_with_control(letter, cx);
            });
        })
    };
    let menu = menu
        .command("Back", IconName::ArrowLeft, GoBack)
        .command("Forward", IconName::ArrowRight, GoForward)
        .command("Load again", IconName::RotateCw, LoadAgain)
        .separator()
        .row(key("Copy", IconName::Copy, 'c'))
        .row(key("Paste", IconName::ClipboardPaste, 'v'))
        .row(key("Select everything", IconName::ListChecks, 'a'))
        .separator()
        .command("Find on the page", IconName::Search, FindOnPage)
        .command(
            "Open in the default browser",
            IconName::ExternalLink,
            OpenOutside,
        );
    if is_file {
        menu.command("Edit the source", IconName::Code, EditSource)
    } else {
        menu
    }
}
