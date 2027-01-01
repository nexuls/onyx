//! What WebKit tells about a page.

use std::ffi::{CStr, c_int};
use std::ptr;

use super::deciding::decide;
use super::desk::{Desk, Tab};
use super::ffi::{self as c, Bool, Callback, Ptr, Text};
use super::tabs::{Origin, open};
use super::{pages, tell};
use crate::browsing::news::News;
use crate::browsing::orders::TabId;

/// Errors that are none: the user or a download ended the loading.
const ENDED: [c_int; 2] = [302, 102];

/// Hears a signal. `run` gets the arguments of the signal, then the number of the tab.
macro_rules! hear {
    ($object:expr, $signal:literal, $tab:expr, $run:expr, $kind:ty) => {{
        let run: $kind = $run;
        connect(
            $object,
            $signal,
            $tab,
            std::mem::transmute::<$kind, Callback>(run),
        )
    }};
}

unsafe fn connect(object: Ptr, signal: &CStr, tab: TabId, run: Callback) {
    let data = ptr::without_provenance_mut(usize::try_from(tab.0).unwrap_or_default());
    // SAFETY: whoever calls this gives the function that the signal wants. The connection
    // ends with the object.
    unsafe { c::g_signal_connect_data(object, signal.as_ptr(), run, data, None, 0) };
}

/// The tab that a signal is about.
pub(super) fn tab(data: Ptr) -> Option<std::rc::Rc<Tab>> {
    Desk::tab(TabId(data.addr() as u64))
}

type Plain = unsafe extern "C" fn(Ptr, Ptr);
type With = unsafe extern "C" fn(Ptr, Ptr, Ptr);
type Asks = unsafe extern "C" fn(Ptr, Ptr, Ptr) -> Bool;

/// Connects a tab with everything below.
///
/// # Safety
///
/// What the tab points to lives.
pub(super) unsafe fn listen(of: &Tab) {
    let (web, id) = (of.web, of.id);
    // SAFETY: each function takes what the documentation says about its signal.
    unsafe {
        hear!(web, c"notify::title", id, on_title, With);
        hear!(web, c"notify::uri", id, on_place, With);
        hear!(web, c"notify::is-loading", id, on_loading, With);
        hear!(
            web,
            c"load-changed",
            id,
            on_step,
            unsafe extern "C" fn(Ptr, c_int, Ptr)
        );
        hear!(
            web,
            c"load-failed",
            id,
            on_failure,
            unsafe extern "C" fn(Ptr, c_int, Text, *const c::Error, Ptr) -> Bool
        );
        hear!(
            web,
            c"web-process-terminated",
            id,
            on_end,
            unsafe extern "C" fn(Ptr, c_int, Ptr)
        );
        hear!(
            web,
            c"decide-policy",
            id,
            decide,
            unsafe extern "C" fn(Ptr, Ptr, c_int, Ptr) -> Bool
        );
        hear!(
            web,
            c"create",
            id,
            on_create,
            unsafe extern "C" fn(Ptr, Ptr, Ptr) -> Ptr
        );
        hear!(web, c"close", id, on_close, Plain);
        hear!(web, c"script-dialog", id, on_question, Asks);
        hear!(
            web,
            c"show-option-menu",
            id,
            on_menu,
            unsafe extern "C" fn(Ptr, Ptr, *const c::Rectangle, Ptr) -> Bool
        );
        hear!(web, c"run-file-chooser", id, on_files, Asks);
        hear!(
            web,
            c"context-menu",
            id,
            on_context_menu,
            unsafe extern "C" fn(Ptr, Ptr, Ptr, Ptr) -> Bool
        );
        let finder = c::webkit_web_view_get_find_controller(web);
        hear!(
            finder,
            c"found-text",
            id,
            on_found,
            unsafe extern "C" fn(Ptr, u32, Ptr)
        );
        hear!(finder, c"failed-to-find-text", id, on_not_found, Plain);
    }
}

unsafe extern "C" fn on_title(web: Ptr, _: Ptr, data: Ptr) {
    // SAFETY: the page lives while it calls.
    let title = unsafe { c::read(c::webkit_web_view_get_title(web)) };
    if let Some(tab) = tab(data) {
        tell(tab.id, News::Title(title));
    }
}

unsafe extern "C" fn on_place(web: Ptr, _: Ptr, data: Ptr) {
    // SAFETY: as above.
    let address = unsafe { c::read(c::webkit_web_view_get_uri(web)) };
    if let Some(tab) = tab(data)
        && !address.is_empty()
    {
        tell(tab.id, News::At(pages::target_at(&address)));
    }
}

unsafe extern "C" fn on_loading(_: Ptr, _: Ptr, data: Ptr) {
    if let Some(tab) = tab(data) {
        tab.tell_loading();
    }
}

unsafe extern "C" fn on_step(_: Ptr, _: c_int, data: Ptr) {
    if let Some(tab) = tab(data) {
        tab.tell_loading();
    }
}

impl Tab {
    fn tell_loading(&self) {
        // SAFETY: the page lives as long as the tab.
        let news = unsafe {
            News::Loading {
                busy: c::webkit_web_view_is_loading(self.web) != 0,
                back: c::webkit_web_view_can_go_back(self.web) != 0,
                forward: c::webkit_web_view_can_go_forward(self.web) != 0,
            }
        };
        tell(self.id, news);
    }
}

unsafe extern "C" fn on_failure(
    _: Ptr,
    _: c_int,
    address: Text,
    error: *const c::Error,
    data: Ptr,
) -> Bool {
    // SAFETY: the library passes both for the time of the call.
    let (address, code, why) =
        unsafe { (c::read(address), (*error).code, c::read((*error).message)) };
    if let Some(tab) = tab(data)
        && !ENDED.contains(&code)
    {
        tell(tab.id, News::Failed { address, why });
    }
    // The app says it in its own words.
    1
}

unsafe extern "C" fn on_end(_: Ptr, _: c_int, data: Ptr) {
    if let Some(tab) = tab(data) {
        tell(tab.id, News::Crashed);
    }
}

unsafe extern "C" fn on_create(_: Ptr, _: Ptr, data: Ptr) -> Ptr {
    let (Some(tab), Some(id)) = (tab(data), Desk::with(Desk::next_by_page)) else {
        return ptr::null_mut();
    };
    // The library loads the page into what we give, and both know each other then.
    let Some(new) = open(id, Origin::Page(&tab)) else {
        return ptr::null_mut();
    };
    tell(tab.id, News::TabCame(id));
    // SAFETY: the one who asked gets a share of its own.
    unsafe { c::g_object_ref(new.web) }
}

unsafe extern "C" fn on_close(_: Ptr, data: Ptr) {
    if let Some(tab) = tab(data) {
        tell(tab.id, News::Done);
    }
}

unsafe extern "C" fn on_question(_: Ptr, dialog: Ptr, data: Ptr) -> Bool {
    // SAFETY: the library passes a living question.
    tab(data).map_or(0, |tab| unsafe { tab.ask(dialog) })
}

unsafe extern "C" fn on_menu(_: Ptr, menu: Ptr, place: *const c::Rectangle, data: Ptr) -> Bool {
    let Some(tab) = tab(data) else {
        return 0;
    };
    // SAFETY: both live, and the function takes what the signal gives.
    unsafe {
        hear!(menu, c"close", tab.id, on_menu_gone, Plain);
        tab.open_menu(menu, place)
    }
}

unsafe extern "C" fn on_menu_gone(menu: Ptr, data: Ptr) {
    if let Some(tab) = tab(data) {
        tab.menu_gone(menu);
    }
}

unsafe extern "C" fn on_files(_: Ptr, request: Ptr, data: Ptr) -> Bool {
    // SAFETY: the library passes a living request.
    tab(data).map_or(0, |tab| unsafe { tab.ask_for_files(request) })
}

unsafe extern "C" fn on_context_menu(_: Ptr, _: Ptr, hit: Ptr, data: Ptr) -> Bool {
    // SAFETY: the library passes what is below the pointer.
    let link = unsafe {
        (c::webkit_hit_test_result_context_is_link(hit) != 0)
            .then(|| c::read(c::webkit_hit_test_result_get_link_uri(hit)))
    };
    if let Some(tab) = tab(data) {
        let target = link.as_deref().map(pages::target_at);
        let file = target.and_then(|target| target.file());
        tell(tab.id, News::ContextMenu { link, file });
    }
    1
}

unsafe extern "C" fn on_found(_: Ptr, _: u32, data: Ptr) {
    if let Some(tab) = tab(data) {
        tell(tab.id, News::Found(true));
    }
}

unsafe extern "C" fn on_not_found(_: Ptr, data: Ptr) {
    if let Some(tab) = tab(data) {
        tell(tab.id, News::Found(false));
    }
}
