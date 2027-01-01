//! Hands pictures out at the pace of the screen.
//!
//! WebKit draws the next picture once the last one was shown. So each tab has a [`Tick`]
//! that takes a picture, copies it into a free slot of the shared memory, and only then says
//! that it was shown. If the app is slower than we are, no slot is free, and the page waits.

use std::cell::Cell;
use std::ffi::{c_int, c_uint};
use std::io;
use std::os::unix::fs::FileExt as _;
use std::ptr;

use super::desk::{Desk, Tab};
use super::ffi::{self as c, Bool, Later, Ptr};
use super::say;
use crate::browsing::orders::TabId;
use crate::browsing::webkit::{SLOT, Said};

/// Before whatever else there is to do.
const HIGH: c_int = -100;

/// More than any version of glib uses for one.
const SOURCE_SIZE: c_uint = 96;

static RUN: c::SourceFuncs = c::SourceFuncs {
    prepare: None,
    check: None,
    dispatch,
    finalize: None,
    unused: [None; 2],
};

unsafe extern "C" fn dispatch(_: Ptr, run: Option<Later>, data: Ptr) -> Bool {
    // SAFETY: `timer` sets both together.
    run.map_or(1, |run| unsafe { run(data) })
}

/// Something that runs when its time has come, which `g_source_set_ready_time` tells.
pub(super) unsafe fn timer(run: Later, data: Ptr, priority: c_int) -> Ptr {
    // SAFETY: the functions live for ever, and the size is at least that of a source.
    unsafe {
        let source = c::g_source_new(&raw const RUN, SOURCE_SIZE);
        c::g_source_set_callback(source, run, data, None);
        c::g_source_set_priority(source, priority);
        c::g_source_attach(source, ptr::null_mut());
        source
    }
}

/// The pictures of one tab.
pub(super) struct Tick {
    source: Ptr,
    /// The next picture, or null.
    pending: Cell<Ptr>,
    /// The one that the page believes to be on the screen.
    shown: Cell<Ptr>,
    last: Cell<i64>,
}

impl Tick {
    pub(super) fn new(tab: TabId) -> Self {
        // The number of the tab stands in for a pointer. Nobody follows it.
        let data = ptr::without_provenance_mut(usize::try_from(tab.0).unwrap_or_default());
        Self {
            // SAFETY: `on_tick` takes the number of a tab.
            source: unsafe { timer(on_tick, data, HIGH) },
            pending: Cell::new(ptr::null_mut()),
            shown: Cell::new(ptr::null_mut()),
            last: Cell::new(0),
        }
    }

    /// Ends it, and lets go of its pictures.
    pub(super) fn end(&self) {
        // SAFETY: the source and the pictures are ours, and are gone from here afterwards.
        unsafe {
            c::g_source_destroy(self.source);
            c::g_source_unref(self.source);
            for picture in [&self.pending, &self.shown] {
                let picture = picture.replace(ptr::null_mut());
                if !picture.is_null() {
                    c::g_object_unref(picture);
                }
            }
        }
    }
}

/// Takes the place of the function that shows a picture on a screen.
pub(super) unsafe extern "C" fn draw(
    view: Ptr,
    buffer: Ptr,
    _: Ptr,
    _: c_uint,
    _: *mut *mut c::Error,
) -> Bool {
    let Some(tab) = Desk::tab_of(view) else {
        // The tab was closed, and its page does not know yet. Saying no would need an error
        // as well, which the library reads without looking whether there is one.
        return 1;
    };
    let period = Desk::with(|desk| desk.period.get()).unwrap_or_default();
    // SAFETY: the library passes a living picture, and we hold it until the next one.
    unsafe {
        let before = tab.tick.pending.replace(c::g_object_ref(buffer));
        if !before.is_null() {
            c::g_object_unref(before);
        }
        let next = (tab.tick.last.get() + period).max(0);
        c::g_source_set_ready_time(tab.tick.source, next);
    }
    1
}

unsafe extern "C" fn on_tick(data: Ptr) -> Bool {
    if let Some(tab) = Desk::tab(TabId(data.addr() as u64)) {
        tab.show_next();
    }
    1
}

impl Tab {
    fn show_next(&self) {
        let tick = &self.tick;
        let (next, period) = (
            tick.pending.get(),
            Desk::with(|desk| desk.period.get()).unwrap_or_default(),
        );
        // SAFETY: the picture is held by `pending`, then by `shown`. The view lives as long
        // as the tab.
        unsafe {
            c::g_source_set_ready_time(tick.source, -1);
            if next.is_null() {
                return;
            }
            // Without a free slot it stays where it is, until `free` comes.
            match hand_out(self.id, next) {
                Ok(true) => {}
                Ok(false) => return,
                Err(error) => eprintln!("a picture was lost: {error}"),
            }
            let now = c::g_get_monotonic_time();
            let last = tick.last.get();
            // Keeps the beat, unless the page was still for a while.
            let is_late = now - last > 2 * period;
            tick.last.set(if is_late { now } else { last + period });
            tick.pending.set(ptr::null_mut());
            let before = tick.shown.replace(next);
            c::wpe_view_buffer_rendered(self.view, next);
            if !before.is_null() {
                if before != next {
                    c::wpe_view_buffer_released(self.view, before);
                }
                c::g_object_unref(before);
            }
        }
    }
}

/// Copies a picture for the app. Gives `false` if there is no place for it now.
unsafe fn hand_out(tab: TabId, picture: Ptr) -> io::Result<bool> {
    let free = Desk::with(|desk| desk.taken.borrow().iter().position(|taken| !taken));
    let Some(slot) = free.flatten() else {
        return Ok(false);
    };
    // SAFETY: the picture lives, and the bytes belong to it.
    let (bytes, width, height) = unsafe {
        let mut error = ptr::null_mut();
        let bytes = c::wpe_buffer_import_to_pixels(picture, &raw mut error);
        if bytes.is_null() {
            let why = if error.is_null() {
                String::new()
            } else {
                c::read((*error).message)
            };
            c::g_clear_error(&raw mut error);
            return Err(io::Error::other(why));
        }
        let mut length = 0;
        let start = c::g_bytes_get_data(bytes, &raw mut length);
        if start.is_null() || length > SLOT {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        (
            std::slice::from_raw_parts(start, length),
            usize::try_from(c::wpe_buffer_get_width(picture)).unwrap_or_default(),
            usize::try_from(c::wpe_buffer_get_height(picture)).unwrap_or_default(),
        )
    };
    let (row, full) = (
        width * 4,
        bytes.len().checked_div(height).unwrap_or_default(),
    );
    if row == 0 || full < row {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let written = Desk::with(|desk| {
        let place = (slot * SLOT) as u64;
        if row == full {
            return desk.shared.write_all_at(bytes, place);
        }
        // Some cards leave gaps at the end of each row.
        for (index, line) in bytes.chunks_exact(full).enumerate() {
            let place = place + (index * row) as u64;
            desk.shared.write_all_at(&line[..row], place)?;
        }
        Ok(())
    });
    written.unwrap_or(Ok(()))?;
    Desk::with(|desk| desk.taken.borrow_mut()[slot] = true);
    say(&Said::Drawn {
        tab,
        slot,
        width: u32::try_from(width).unwrap_or_default(),
        height: u32::try_from(height).unwrap_or_default(),
    });
    Ok(true)
}

/// The app has a picture, so whoever waits for a slot can go on.
pub(super) fn free(slot: usize) {
    Desk::with(|desk| {
        if let Some(taken) = desk.taken.borrow_mut().get_mut(slot) {
            *taken = false;
        }
        for tab in desk.tabs.borrow().values() {
            if !tab.tick.pending.get().is_null() {
                let next = (tab.tick.last.get() + desk.period.get()).max(0);
                // SAFETY: the source lives as long as the tab.
                unsafe { c::g_source_set_ready_time(tab.tick.source, next) };
            }
        }
    });
}
