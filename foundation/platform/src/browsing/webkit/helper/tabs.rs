//! Makes and ends tabs, and does what the app orders.

use std::cell::Cell;
use std::ffi::{c_int, c_uint};
use std::ptr;
use std::rc::Rc;

use super::desk::{Desk, Tab};
use super::ffi::{self as c, Ptr};
use super::pace::Tick;
use super::{classes, pages, signals};
use crate::browsing::orders::{Order, Session, TabId, Viewport};

pub(super) fn obey(id: TabId, order: Order) {
    if let Order::Open {
        session,
        view,
        dark,
    } = order
    {
        set_dark(dark);
        if let Some(tab) = open(id, Origin::App(session)) {
            tab.look(view);
        }
        return;
    }
    let Some(tab) = Desk::tab(id) else {
        return;
    };
    // SAFETY: the tab holds what belongs to it, and we hold the tab.
    unsafe {
        match order {
            Order::Open { .. } => {}
            Order::Close => {
                Desk::with(|desk| desk.tabs.borrow_mut().remove(&id));
                tab.close();
            }
            Order::Visit(target) => {
                let address = c::text(&pages::address_of(&target));
                tab.ours.set(true);
                c::webkit_web_view_load_uri(tab.web, address.as_ptr());
            }
            Order::Back => c::webkit_web_view_go_back(tab.web),
            Order::Forward => c::webkit_web_view_go_forward(tab.web),
            Order::Reload => {
                tab.ours.set(true);
                c::webkit_web_view_reload(tab.web);
            }
            Order::Stop => c::webkit_web_view_stop_loading(tab.web),
            Order::Look(view) => tab.look(view),
            Order::Show(visible) => c::wpe_view_set_visible(tab.view, visible.into()),
            Order::Focus(true) => c::wpe_view_focus_in(tab.view),
            Order::Focus(false) => c::wpe_view_focus_out(tab.view),
            Order::Dark(dark) => set_dark(dark),
            Order::Move { at, held } => tab.move_to(at, held),
            Order::Press {
                button,
                down,
                at,
                held,
            } => tab.press(button, down, at, held),
            Order::Scroll { by, at, held } => tab.scroll(by, at, held),
            Order::Key { key, down, held } => tab.key(&key, down, held),
            Order::Clipboard(text) => {
                Desk::with(|desk| classes::set_clipboard(desk.display, &text));
            }
            Order::Answer(answer) => tab.answer(&answer),
            Order::Pick(item) => tab.pick(item),
            Order::Files(files) => tab.give_files(&files),
            Order::Find { text, back } => tab.find(&text, back),
        }
    }
}

/// Who wants a tab.
#[derive(Clone, Copy)]
pub(super) enum Origin<'a> {
    App(Session),
    /// A page that opens a window. Both know each other afterwards, as those for signing in
    /// need it. Only while the page asks for it can there be such a tab.
    Page(&'a Tab),
}

/// Makes a tab, or gives `None` if the library cannot.
pub(super) fn open(id: TabId, origin: Origin<'_>) -> Option<Rc<Tab>> {
    let (display, context) = Desk::with(|desk| (desk.display, desk.context()))?;
    let session = match origin {
        Origin::App(session) => session,
        Origin::Page(page) => page.session,
    };
    let properties = match origin {
        Origin::App(session) => {
            let session = Desk::with(|desk| desk.session(session))?;
            vec![
                (c"display", display),
                (c"web-context", context),
                (c"network-session", session),
            ]
        }
        Origin::Page(page) => vec![(c"related-view", page.web)],
    };
    let names: Vec<_> = properties.iter().map(|(name, _)| name.as_ptr()).collect();
    let mut values = vec![c::Value::default(); properties.len()];
    // SAFETY: names and values are equally many and live during the calls. The page is ours
    // afterwards, until the tab is closed, and its view and window live as long as it does.
    let (web, view, top) = unsafe {
        for (value, (_, object)) in values.iter_mut().zip(&properties) {
            c::g_value_init(value, c::g_object_get_type());
            c::g_value_set_object(value, *object);
        }
        let count = c_uint::try_from(properties.len()).unwrap_or_default();
        let kind = c::webkit_web_view_get_type();
        let web = c::g_object_new_with_properties(kind, count, names.as_ptr(), values.as_ptr());
        for value in &mut values {
            c::g_value_unset(value);
        }
        if web.is_null() {
            return None;
        }
        let view = c::webkit_web_view_get_wpe_view(web);
        let top = if view.is_null() {
            ptr::null_mut()
        } else {
            c::wpe_view_get_toplevel(view)
        };
        if top.is_null() {
            c::g_object_unref(web);
            return None;
        }
        draw_at_any_pace(web);
        (web, view, top)
    };
    let tab = Rc::new(Tab {
        id,
        session,
        web,
        view,
        top,
        tick: Tick::new(id),
        pointer: Cell::new((-1.0, -1.0)),
        buttons: Cell::new(0),
        ours: Cell::new(false),
        question: Cell::new(ptr::null_mut()),
        menu: Cell::new(ptr::null_mut()),
        files: Cell::new(ptr::null_mut()),
    });
    Desk::with(|desk| desk.tabs.borrow_mut().insert(id, Rc::clone(&tab)));
    // SAFETY: all of them live. The tab is known already, as these may call back.
    unsafe {
        classes::take_over_view(view, top);
        signals::listen(&tab);
        c::wpe_view_set_visible(view, 1);
        c::wpe_view_map(view);
    }
    Some(tab)
}

/// WebKit has a switch that holds pages at 60 pictures a second.
unsafe fn draw_at_any_pace(web: Ptr) {
    // SAFETY: the list is ours to free, and what is in it lives as long as the list.
    unsafe {
        let settings = c::webkit_web_view_get_settings(web);
        let features = c::webkit_settings_get_all_features();
        for index in 0..c::webkit_feature_list_get_length(features) {
            let feature = c::webkit_feature_list_get(features, index);
            if c::read(c::webkit_feature_get_identifier(feature)).contains("Near60FPS") {
                c::webkit_settings_set_feature_enabled(settings, feature, 0);
            }
        }
        c::webkit_feature_list_unref(features);
    }
}

fn set_dark(dark: bool) {
    let mut error = ptr::null_mut();
    let source_is_app = 1;
    // SAFETY: the display lives for ever, and the text during the call.
    Desk::with(|desk| unsafe {
        let settings = c::wpe_display_get_settings(desk.display);
        let key = c"/wpe-platform/dark-mode".as_ptr();
        c::wpe_settings_set_boolean(settings, key, dark.into(), source_is_app, &raw mut error);
        c::g_clear_error(&raw mut error);
    });
}

impl Tab {
    pub(super) fn look(&self, view: Viewport) {
        let side = |length: u32| c_int::try_from(length.max(1)).unwrap_or(c_int::MAX);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "no screen is as fast as the largest number"
        )]
        let thousandths = (view.rate.clamp(24.0, 500.0) * 1000.0) as c_int;
        // SAFETY: the window lives as long as the tab, and the screen for ever.
        unsafe {
            Desk::with(|desk| {
                desk.period.set(1_000_000_000 / i64::from(thousandths));
                c::wpe_screen_set_refresh_rate(desk.screen, thousandths);
            });
            c::wpe_toplevel_scale_changed(self.top, view.scale.clamp(0.25, 8.0));
            c::wpe_toplevel_resize(self.top, side(view.width), side(view.height));
        }
    }

    fn find(&self, text: &str, back: bool) {
        // Without regard to capitals, and around the end.
        let options = 1 | 1 << 4 | u32::from(back) << 3;
        let words = c::text(text);
        // SAFETY: the page lives, and the text during the call.
        unsafe {
            let finder = c::webkit_web_view_get_find_controller(self.web);
            if text.is_empty() {
                c::webkit_find_controller_search_finish(finder);
            } else {
                c::webkit_find_controller_search(finder, words.as_ptr(), options, 1000);
            }
        }
    }

    /// Ends the page. Nobody may use the tab afterwards.
    pub(super) fn close(&self) {
        self.forget_wants();
        self.tick.end();
        // SAFETY: it was ours since the tab was made, and its view goes with it.
        unsafe { c::g_object_unref(self.web) };
    }
}
