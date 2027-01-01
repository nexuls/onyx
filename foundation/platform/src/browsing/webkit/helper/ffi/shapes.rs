//! What the library and we pass to each other, with the layout of its headers.

use std::ffi::{c_int, c_uint};

use super::{Bool, Callback, Ptr, Text};

/// A value for a property of a new object.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(in super::super) struct Value([u64; 3]);

/// Where a menu opens.
#[repr(C)]
pub(in super::super) struct Rectangle {
    pub(in super::super) x: c_int,
    pub(in super::super) y: c_int,
    pub(in super::super) width: c_int,
    pub(in super::super) height: c_int,
}

/// A key that writes a letter.
#[repr(C)]
#[derive(Clone, Copy)]
pub(in super::super) struct KeymapEntry {
    pub(in super::super) keycode: c_uint,
    group: c_int,
    level: c_int,
}

/// What glib says went wrong.
#[repr(C)]
pub(in super::super) struct Error {
    domain: u32,
    pub(in super::super) code: c_int,
    pub(in super::super) message: Text,
}

/// What a source of events does.
#[repr(C)]
pub(in super::super) struct SourceFuncs {
    pub(in super::super) prepare: Option<Callback>,
    pub(in super::super) check: Option<Callback>,
    pub(in super::super) dispatch: unsafe extern "C" fn(Ptr, Option<Later>, Ptr) -> Bool,
    pub(in super::super) finalize: Option<Callback>,
    pub(in super::super) unused: [Option<Callback>; 2],
}

/// Something to run from the loop. It runs again if it gives 1.
pub(in super::super) type Later = unsafe extern "C" fn(Ptr) -> Bool;
/// Frees what was passed with a callback.
pub(in super::super) type Free = unsafe extern "C" fn(Ptr);

/// The size of a class and its objects.
#[repr(C)]
#[derive(Default)]
pub(in super::super) struct TypeQuery {
    kind: usize,
    name: usize,
    pub(in super::super) class_size: c_uint,
    pub(in super::super) instance_size: c_uint,
}
