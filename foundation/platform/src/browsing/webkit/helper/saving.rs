//! Files that the user loads from a page. They never take the place of another one.

use std::fs::File;
use std::io::Write as _;
use std::path::Path;
use std::ptr;

use super::desk::{self, Desk};
use super::ffi::{self as c, Bool, Callback, Ptr, Text};
use super::{pages, tell};
use crate::browsing::free_name;
use crate::browsing::news::{News, Saved};
use crate::browsing::orders::{TabId, Target};
use crate::browsing::site::Site;

/// Hears of what is loaded in a session.
///
/// # Safety
///
/// `session` lives.
pub(super) unsafe fn listen(session: Ptr) {
    // SAFETY: the function takes what the signal gives.
    unsafe { connect(session, c"download-started", on_start as *const ()) };
}

unsafe fn connect(object: Ptr, signal: &std::ffi::CStr, run: *const ()) {
    // SAFETY: a function can be seen as another one, as long as it is called with the
    // arguments that it has. The signal does that.
    unsafe {
        let run = std::mem::transmute::<*const (), Callback>(run);
        c::g_signal_connect_data(object, signal.as_ptr(), run, ptr::null_mut(), None, 0);
    }
}

unsafe extern "C" fn on_start(_: Ptr, download: Ptr, _: Ptr) {
    // SAFETY: the library passes a living download, and holds it until it ends.
    unsafe {
        let request = c::webkit_download_get_request(download);
        let address = c::read(c::webkit_uri_request_get_uri(request));
        if let Target::Page(site) = pages::target_at(&address) {
            // The library loads only from the web.
            if let Some(tab) = tab_of(download) {
                tell(tab, News::Saved(copy(&site)));
            }
            c::webkit_download_cancel(download);
            return;
        }
        c::webkit_download_set_allow_overwrite(download, 0);
        connect(download, c"decide-destination", on_name as *const ());
        connect(download, c"finished", on_done as *const ());
        connect(download, c"failed", on_failure as *const ());
    }
}

/// A page of the user offers one of its own files.
fn copy(site: &Site) -> Saved {
    let (wish, piece) = (site.file(), site.read(&site.way(), None));
    let (Some(wish), Ok(piece)) = (wish, piece) else {
        return Saved::Failed("there is no such file".into());
    };
    let wish = wish.file_name().unwrap_or_default().to_string_lossy();
    let Some(file) = Desk::with(|desk| free_name(desk.downloads(), &wish)) else {
        return Saved::Failed("the engine ends".into());
    };
    // Fails if something has taken the name until now.
    let written = File::create_new(&file).and_then(|mut new| new.write_all(&piece.bytes));
    match written {
        Ok(()) => Saved::Done(file),
        Err(error) => Saved::Failed(error.to_string()),
    }
}

/// The tab that wanted it, or any other if that is gone.
unsafe fn tab_of(download: Ptr) -> Option<TabId> {
    // SAFETY: the download lives.
    let web = unsafe { c::webkit_download_get_web_view(download) };
    let tab = (!web.is_null()).then(|| Desk::tab_of(web)).flatten();
    tab.map(|tab| tab.id)
        .or_else(|| Desk::with(|desk| desk.tabs.borrow().keys().next().copied())?)
}

unsafe extern "C" fn on_name(download: Ptr, wish: Text, _: Ptr) -> Bool {
    // SAFETY: both live during the call.
    unsafe {
        let wish = c::read(wish);
        let Some(file) = Desk::with(|desk| free_name(desk.downloads(), &wish)) else {
            return 0;
        };
        c::webkit_download_set_destination(download, desk::path(&file).as_ptr());
        if let Some(tab) = tab_of(download) {
            let name = file.file_name().unwrap_or_default();
            tell(
                tab,
                News::Saved(Saved::Began(name.to_string_lossy().into())),
            );
        }
    }
    1
}

unsafe extern "C" fn on_done(download: Ptr, _: Ptr) {
    // SAFETY: the download lives during the call.
    unsafe {
        let file = c::read(c::webkit_download_get_destination(download));
        // Also comes after a failure, which was told already.
        if let Some(tab) = tab_of(download)
            && Path::new(&file).exists()
        {
            tell(tab, News::Saved(Saved::Done(file.into())));
        }
    }
}

unsafe extern "C" fn on_failure(download: Ptr, error: *const c::Error, _: Ptr) {
    // SAFETY: both live during the call.
    unsafe {
        if let Some(tab) = tab_of(download) {
            tell(tab, News::Saved(Saved::Failed(c::read((*error).message))));
        }
    }
}
