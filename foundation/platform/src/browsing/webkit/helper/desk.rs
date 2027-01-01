//! [`Desk`]: everything that the helper knows, on its one thread.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_int;
use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;
use std::ptr;
use std::rc::Rc;

use super::ffi::{self as c, Ptr};
use super::pace::Tick;
use super::{Given, classes, pages, saving};
use crate::browsing::orders::{Session, TabId};
use crate::browsing::site::Site;

/// Mouse and keyboard. Without them pages believe in a touch screen: nothing reacts to the
/// pointer, and they look as on a phone.
const MOUSE_AND_KEYBOARD: u32 = 1 | 2;

/// One page and what is open in it. Pointers to objects of the library are ours until
/// [`Tab::close`].
pub(super) struct Tab {
    pub(super) id: TabId,
    pub(super) session: Session,
    pub(super) web: Ptr,
    pub(super) view: Ptr,
    pub(super) top: Ptr,
    pub(super) tick: Tick,
    pub(super) pointer: Cell<(f64, f64)>,
    /// The buttons that are down, as the platform writes them.
    pub(super) buttons: Cell<u32>,
    /// The next page was asked for by the user, not by a page.
    pub(super) ours: Cell<bool>,
    /// Something that waits for an answer, or null.
    pub(super) question: Cell<Ptr>,
    pub(super) menu: Cell<Ptr>,
    pub(super) files: Cell<Ptr>,
}

pub(super) struct Desk {
    pub(super) out: RefCell<File>,
    /// The pictures.
    pub(super) shared: File,
    /// Which slots are on their way.
    pub(super) taken: RefCell<[bool; super::super::SLOTS]>,
    pub(super) tabs: RefCell<BTreeMap<TabId, Rc<Tab>>>,
    /// Folders with pages of the user, and the name of each in addresses.
    pub(super) sites: RefCell<Vec<(String, Site)>>,
    pub(super) display: Ptr,
    pub(super) screen: Ptr,
    context: Ptr,
    /// Made when a tab wants it.
    sessions: [Cell<Ptr>; 2],
    given: Given,
    last_by_page: Cell<u64>,
    /// How long a picture stays, in microseconds.
    pub(super) period: Cell<i64>,
}

thread_local! {
    static DESK: RefCell<Option<Rc<Desk>>> = const { RefCell::new(None) };
}

impl Desk {
    pub(super) fn open(given: Given, out: File) -> io::Result<()> {
        let shared = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&given.shared)?;
        // SAFETY: the library is loaded, and this is its thread. The display, the screen and
        // the context are never freed.
        let (display, screen, context) = unsafe {
            let display = c::wpe_display_headless_new();
            let mut error = ptr::null_mut();
            if display.is_null() || c::wpe_display_connect(display, &raw mut error) == 0 {
                return Err(io::Error::other("there is no display for it"));
            }
            c::wpe_display_set_available_input_devices(display, MOUSE_AND_KEYBOARD);
            let screen = classes::take_over(display);
            let context = c::webkit_web_context_new();
            pages::offer(context);
            (display, screen, context)
        };
        let desk = Self {
            out: RefCell::new(out),
            shared,
            taken: RefCell::default(),
            tabs: RefCell::default(),
            sites: RefCell::default(),
            display,
            screen,
            context,
            sessions: [Cell::new(ptr::null_mut()), Cell::new(ptr::null_mut())],
            given,
            last_by_page: Cell::new(TabId::BY_PAGES),
            period: Cell::new(1_000_000 / 60),
        };
        DESK.set(Some(Rc::new(desk)));
        Ok(())
    }

    /// Closes every page, so that what they keep is written.
    pub(super) fn close() {
        let tabs = Self::with(|desk| std::mem::take(&mut *desk.tabs.borrow_mut()));
        for tab in tabs.unwrap_or_default().into_values() {
            tab.close();
        }
    }

    /// Gives `None` only before it is opened.
    pub(super) fn with<T>(run: impl FnOnce(&Self) -> T) -> Option<T> {
        let desk = DESK.with_borrow(Clone::clone)?;
        Some(run(&desk))
    }

    pub(super) fn tab(id: TabId) -> Option<Rc<Tab>> {
        Self::with(|desk| desk.tabs.borrow().get(&id).cloned())?
    }

    /// The tab to which a view of the platform belongs, or a page of WebKit.
    pub(super) fn tab_of(object: Ptr) -> Option<Rc<Tab>> {
        Self::with(|desk| {
            let tabs = desk.tabs.borrow();
            let mut tabs = tabs.values();
            tabs.find(|tab| tab.view == object || tab.web == object)
                .cloned()
        })?
    }

    /// The number for a tab that a page opens.
    pub(super) fn next_by_page(&self) -> TabId {
        let next = self.last_by_page.get() + 1;
        self.last_by_page.set(next);
        TabId(next)
    }

    pub(super) const fn context(&self) -> Ptr {
        self.context
    }

    pub(super) fn downloads(&self) -> &Path {
        &self.given.downloads
    }

    pub(super) fn session(&self, which: Session) -> Ptr {
        let place = match which {
            Session::Kept => &self.sessions[0],
            Session::Passing => &self.sessions[1],
        };
        if place.get().is_null() {
            place.set(self.new_session(which));
        }
        place.get()
    }

    fn new_session(&self, which: Session) -> Ptr {
        // SAFETY: all texts live during the calls. The session is never freed.
        unsafe {
            let session = match which {
                Session::Passing => c::webkit_network_session_new_ephemeral(),
                Session::Kept => {
                    let (data, cache) = (path(&self.given.data), path(&self.given.cache));
                    let session = c::webkit_network_session_new(data.as_ptr(), cache.as_ptr());
                    let cookies = c::webkit_network_session_get_cookie_manager(session);
                    let file = path(&self.given.data.join("cookies.sqlite"));
                    let sqlite: c_int = 1;
                    c::webkit_cookie_manager_set_persistent_storage(cookies, file.as_ptr(), sqlite);
                    session
                }
            };
            // Keeps those out that only follow people around.
            c::webkit_network_session_set_itp_enabled(session, 1);
            saving::listen(session);
            session
        }
    }

    /// The name of a folder in addresses. Nobody can guess it, so that no page of the web
    /// can even ask for it.
    pub(super) fn name_of(&self, site: &Site) -> String {
        let mut sites = self.sites.borrow_mut();
        if let Some((name, _)) = sites.iter().find(|(_, other)| other.is_beside(site)) {
            return name.clone();
        }
        let name = random_name();
        sites.push((name.clone(), site.clone()));
        name
    }

    pub(super) fn site(&self, name: &str) -> Option<Site> {
        let sites = self.sites.borrow();
        let mut sites = sites.iter();
        sites
            .find(|(other, _)| other == name)
            .map(|(_, site)| site.clone())
    }
}

/// A path for the library, whatever bytes are in it.
pub(super) fn path(path: &Path) -> std::ffi::CString {
    use std::os::unix::ffi::OsStrExt as _;
    std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap_or_default()
}

fn random_name() -> String {
    use std::hash::{BuildHasher as _, RandomState};
    // Each has new keys from the system.
    let part = || RandomState::new().hash_one(std::process::id());
    format!("{:016x}{:016x}", part(), part())
}
