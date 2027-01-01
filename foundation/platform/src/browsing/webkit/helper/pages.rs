//! Gives pages of this computer their files, under addresses such as
//! `onyx-page://<name>/index.html`.
//!
//! Each folder has a name of its own there, so two projects are as far from each other as
//! two websites, and no website reaches either.

use std::ffi::c_int;
use std::ptr;

use super::desk::Desk;
use super::ffi::{self as c, Ptr};
use super::tell;
use crate::browsing::news::News;
use crate::browsing::orders::Target;
use crate::browsing::site::{Denied, Piece};

/// Before the two slashes.
pub(super) const SCHEME: &str = "onyx-page";

/// Headers of an answer, for the library that keeps them.
const OF_ANSWER: c_int = 1;

/// Lets a context show such addresses.
///
/// # Safety
///
/// `context` lives.
pub(super) unsafe fn offer(context: Ptr) {
    let scheme = c::text(SCHEME);
    // SAFETY: the texts live during the calls, and the functions for ever.
    unsafe {
        c::webkit_web_context_register_uri_scheme(
            context,
            scheme.as_ptr(),
            answer,
            ptr::null_mut(),
            None,
        );
        let manager = c::webkit_web_context_get_security_manager(context);
        // Many things on the web work only on pages that came safely, as these did.
        c::webkit_security_manager_register_uri_scheme_as_secure(manager, scheme.as_ptr());
        // Needed for scripts that are modules, and for `fetch`.
        c::webkit_security_manager_register_uri_scheme_as_cors_enabled(manager, scheme.as_ptr());
        // Only such pages may show such pages.
        c::webkit_security_manager_register_uri_scheme_as_display_isolated(
            manager,
            scheme.as_ptr(),
        );
    }
}

/// The address for what the app wants to see.
pub(super) fn address_of(target: &Target) -> String {
    match target {
        Target::Web(address) => address.clone(),
        Target::Page(site) => {
            let name = Desk::with(|desk| desk.name_of(site)).unwrap_or_default();
            format!("{SCHEME}://{name}{}", site.way())
        }
    }
}

/// What the app calls the place at an address.
pub(super) fn target_at(address: &str) -> Target {
    let page = split(address).and_then(|(name, way)| {
        let site = Desk::with(|desk| desk.site(name))??;
        Some(Target::Page(site.at(way)))
    });
    page.unwrap_or_else(|| Target::Web(address.to_owned()))
}

fn split(address: &str) -> Option<(&str, &str)> {
    let rest = address.strip_prefix(SCHEME)?.strip_prefix("://")?;
    Some(rest.split_at(rest.find('/').unwrap_or(rest.len())))
}

unsafe extern "C" fn answer(request: Ptr, _: Ptr) {
    // SAFETY: the library passes a living request, and wants one answer to it.
    unsafe {
        let address = c::read(c::webkit_uri_scheme_request_get_uri(request));
        let headers = c::webkit_uri_scheme_request_get_http_headers(request);
        let range = if headers.is_null() {
            String::new()
        } else {
            c::read(c::soup_message_headers_get_one(headers, c"Range".as_ptr()))
        };
        let (name, way) = split(&address).unwrap_or_default();
        let site = Desk::with(|desk| desk.site(name)).flatten();
        let read = site.ok_or(Denied::Missing);
        let read = read.and_then(|site| site.read(way, (!range.is_empty()).then_some(&range)));
        match read {
            Ok(piece) => give(request, &piece),
            Err(denied) => {
                if denied == Denied::Forbidden
                    && let Some(tab) =
                        Desk::tab_of(c::webkit_uri_scheme_request_get_web_view(request))
                {
                    tell(tab.id, News::Kept(way.to_owned()));
                }
                refuse(request, denied);
            }
        }
    }
}

unsafe fn refuse(request: Ptr, denied: Denied) {
    // Numbers of `GIOErrorEnum`.
    let (code, why) = match denied {
        Denied::Missing => (1, c"There is no such file"),
        Denied::Forbidden => (14, c"The page may not use this file"),
    };
    // SAFETY: the library copies the error, which is ours to free.
    unsafe {
        let mut error = c::g_error_new_literal(c::g_io_error_quark(), code, why.as_ptr());
        c::webkit_uri_scheme_request_finish_error(request, error);
        c::g_clear_error(&raw mut error);
    }
}

unsafe fn give(request: Ptr, piece: &Piece) {
    let length = i64::try_from(piece.bytes.len()).unwrap_or_default();
    let kind = c::text(piece.kind);
    // SAFETY: the library copies the bytes and texts, and holds on to what it needs. What we
    // made is let go at the end, except for the headers, which the answer takes over.
    unsafe {
        let bytes = c::g_bytes_new(piece.bytes.as_ptr(), piece.bytes.len());
        let stream = c::g_memory_input_stream_new_from_bytes(bytes);
        let response = c::webkit_uri_scheme_response_new(stream, length);
        c::webkit_uri_scheme_response_set_content_type(response, kind.as_ptr());
        let headers = c::soup_message_headers_new(OF_ANSWER);
        c::soup_message_headers_append(headers, c"Accept-Ranges".as_ptr(), c"bytes".as_ptr());
        // A page that was changed shall be new after loading it again.
        c::soup_message_headers_append(headers, c"Cache-Control".as_ptr(), c"no-store".as_ptr());
        if let Some((first, whole)) = piece.part {
            let last = first + piece.bytes.len().saturating_sub(1) as u64;
            let range = c::text(&format!("bytes {first}-{last}/{whole}"));
            c::soup_message_headers_append(headers, c"Content-Range".as_ptr(), range.as_ptr());
            c::webkit_uri_scheme_response_set_status(response, 206, ptr::null());
        }
        c::webkit_uri_scheme_response_set_http_headers(response, headers);
        c::webkit_uri_scheme_request_finish_with_response(request, response);
        c::g_object_unref(response);
        c::g_object_unref(stream);
        c::g_bytes_unref(bytes);
    }
}
