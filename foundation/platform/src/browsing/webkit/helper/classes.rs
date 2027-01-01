//! Puts a screen and a clipboard of ours where the platform has none.
//!
//! Its display without a screen is fixed at 60 pictures a second and passes nothing of the
//! clipboard on. The library has no function to change that, but each class is a table of
//! functions, and programs are meant to bring classes of their own. So a few entries of
//! those tables are replaced. Their places follow from the public headers, and cannot move
//! without a new number in the name of the library.

use std::cell::Cell;
use std::ffi::{c_char, c_int, c_uint};
use std::ptr;

use super::desk::Desk;
use super::ffi::{self as c, Bool, Ptr, Text};
use super::{pace, tell};
use crate::browsing::news::{News, Pointing};

// Entries of the tables, counted from the start of the class.
const DISPLAY_COUNT: usize = 23;
const DISPLAY_SCREEN: usize = 24;
const TOP_SCREEN: usize = 18;
const SCREEN_BEAT: usize = 18;
const BEAT_START: usize = 17;
const BEAT_STOP: usize = 18;
const BEAT: usize = 19;
const CLIPBOARD_CHANGED: usize = 18;
const VIEW_DRAW: usize = 18;
const VIEW_POINTING: usize = 21;

/// Called each time a page shall move on.
const HIGH: c_int = -100;

type Changed = unsafe extern "C" fn(Ptr, Ptr, Bool, Ptr);

thread_local! {
    static SCREEN: Cell<Ptr> = const { Cell::new(ptr::null_mut()) };
    static OBSERVER: Cell<Ptr> = const { Cell::new(ptr::null_mut()) };
    static BEATING: Cell<(Ptr, i64)> = const { Cell::new((ptr::null_mut(), 0)) };
    static CHANGED_BEFORE: Cell<Ptr> = const { Cell::new(ptr::null_mut()) };
    /// Whether what comes into the clipboard is from the app, and need not go back.
    static FROM_APP: Cell<bool> = const { Cell::new(false) };
}

/// Replaces one entry.
///
/// # Safety
///
/// `class` is a class in which the entry at `place` is a function with the same arguments.
unsafe fn replace(class: *mut Ptr, place: usize, function: *const ()) {
    // SAFETY: as above. Classes can be written to, and only this thread uses them.
    unsafe { *class.add(place) = function.cast_mut().cast() };
}

/// Makes an object of a class that only differs by its name, so that its table is ours.
unsafe fn object_like(parent: usize, name: &str, number: Option<c_uint>) -> Ptr {
    let mut sizes = c::TypeQuery::default();
    let name = c::text(name);
    // SAFETY: the sizes are those of the parent, and nothing is added. The type of `id` is
    // that of the property, which is a `guint`, the eighth basic type of glib.
    unsafe {
        c::g_type_query(parent, &raw mut sizes);
        let kind = c::g_type_register_static_simple(
            parent,
            name.as_ptr(),
            sizes.class_size,
            None,
            sizes.instance_size,
            None,
            0,
        );
        let Some(number) = number else {
            return c::g_object_new_with_properties(kind, 0, ptr::null(), ptr::null());
        };
        let (names, mut value) = ([c"id".as_ptr()], c::Value::default());
        c::g_value_init(&raw mut value, 7 << 2);
        c::g_value_set_uint(&raw mut value, number);
        c::g_object_new_with_properties(kind, 1, names.as_ptr(), &raw const value)
    }
}

/// Gives a display our screen and clipboard. Returns the screen.
///
/// # Safety
///
/// `display` lives for as long as the process.
pub(super) unsafe fn take_over(display: Ptr) -> Ptr {
    // SAFETY: the places in the tables are those of the headers, and each function takes
    // what the one it replaces does. The objects are never freed.
    unsafe {
        let observer = object_like(c::wpe_screen_sync_observer_get_type(), "OnyxBeat", None);
        let class = c::class_of(observer);
        replace(class, BEAT_START, start_beat as *const ());
        replace(class, BEAT_STOP, stop_beat as *const ());
        OBSERVER.set(observer);
        BEATING.set((pace::timer(on_beat, ptr::null_mut(), HIGH), 0));

        let screen = object_like(c::wpe_screen_get_type(), "OnyxScreen", Some(1));
        c::wpe_screen_set_size(screen, 1920, 1080);
        c::wpe_screen_set_refresh_rate(screen, 60_000);
        replace(c::class_of(screen), SCREEN_BEAT, beat_of as *const ());
        SCREEN.set(screen);
        let class = c::class_of(display);
        replace(class, DISPLAY_COUNT, one_screen as *const ());
        replace(class, DISPLAY_SCREEN, screen_at as *const ());

        let clipboard = c::wpe_display_get_clipboard(display);
        if !clipboard.is_null() {
            let class = c::class_of(clipboard);
            CHANGED_BEFORE.set(*class.add(CLIPBOARD_CHANGED));
            replace(class, CLIPBOARD_CHANGED, clipboard_changed as *const ());
        }
        screen
    }
}

/// Lets a new view draw for us. All views share a class, so later calls change nothing.
///
/// # Safety
///
/// Both live.
pub(super) unsafe fn take_over_view(view: Ptr, top: Ptr) {
    // SAFETY: as in `take_over`.
    unsafe {
        replace(c::class_of(view), VIEW_DRAW, pace::draw as *const ());
        replace(c::class_of(view), VIEW_POINTING, point as *const ());
        replace(c::class_of(top), TOP_SCREEN, screen_of as *const ());
        c::wpe_toplevel_screen_changed(top);
    }
}

/// Puts a text of the app into the clipboard of the pages.
pub(super) fn set_clipboard(display: Ptr, text: &str) {
    let text = c::text(text);
    FROM_APP.set(true);
    // SAFETY: the display lives, and the clipboard keeps the content if it wants it.
    unsafe {
        let content = c::wpe_clipboard_content_new();
        c::wpe_clipboard_content_set_text(content, text.as_ptr());
        c::wpe_clipboard_set_content(c::wpe_display_get_clipboard(display), content);
        c::wpe_clipboard_content_unref(content);
    }
    FROM_APP.set(false);
}

unsafe extern "C" fn one_screen(_: Ptr) -> c_uint {
    1
}

unsafe extern "C" fn screen_at(_: Ptr, index: c_uint) -> Ptr {
    if index == 0 {
        SCREEN.get()
    } else {
        ptr::null_mut()
    }
}

unsafe extern "C" fn screen_of(_: Ptr) -> Ptr {
    SCREEN.get()
}

unsafe extern "C" fn beat_of(_: Ptr) -> Ptr {
    OBSERVER.get()
}

fn period() -> i64 {
    Desk::with(|desk| desk.period.get()).unwrap_or(1_000_000 / 60)
}

/// What moves in a page keeps in step with this.
unsafe extern "C" fn start_beat(_: Ptr) {
    let (source, _) = BEATING.get();
    // SAFETY: the source is never freed.
    unsafe {
        let next = c::g_get_monotonic_time() + period();
        BEATING.set((source, next));
        c::g_source_set_ready_time(source, next);
    }
}

unsafe extern "C" fn stop_beat(_: Ptr) {
    // SAFETY: the source is never freed.
    unsafe { c::g_source_set_ready_time(BEATING.get().0, -1) };
}

unsafe extern "C" fn on_beat(_: Ptr) -> Bool {
    let (source, due) = BEATING.get();
    // SAFETY: both objects are never freed, and the entry is the one that the headers name.
    unsafe {
        let now = c::g_get_monotonic_time();
        // Keeps the beat, unless we were away for longer.
        let next = if due + period() < now {
            now + period()
        } else {
            due + period()
        };
        BEATING.set((source, next));
        c::g_source_set_ready_time(source, next);
        let observer = OBSERVER.get();
        let beat = *c::class_of(observer).add(BEAT);
        if !beat.is_null() {
            let beat = std::mem::transmute::<Ptr, unsafe extern "C" fn(Ptr)>(beat);
            beat(observer);
        }
    }
    1
}

unsafe extern "C" fn clipboard_changed(clipboard: Ptr, formats: Ptr, local: Bool, content: Ptr) {
    // SAFETY: the arguments are those that the library passes, and the function is the one
    // that was there before.
    unsafe {
        let before = CHANGED_BEFORE.get();
        if !before.is_null() {
            let before = std::mem::transmute::<Ptr, Changed>(before);
            before(clipboard, formats, local, content);
        }
        if content.is_null() || FROM_APP.get() {
            return;
        }
        let text: *const c_char = c::wpe_clipboard_content_get_text(content);
        if !text.is_null() {
            // Every tab has the same clipboard.
            let first = Desk::with(|desk| desk.tabs.borrow().keys().next().copied()).flatten();
            if let Some(tab) = first {
                tell(tab, News::Copied(c::read(text)));
            }
        }
    }
}

unsafe extern "C" fn point(view: Ptr, name: Text) {
    if let Some(tab) = Desk::tab_of(view) {
        // SAFETY: the library passes a text.
        tell(
            tab.id,
            News::Pointing(Pointing::named(&unsafe { c::read(name) })),
        );
    }
}
