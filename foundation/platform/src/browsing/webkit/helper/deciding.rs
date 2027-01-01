//! Where a page may go, what becomes a download, and what opens in a tab of its own.

use std::ffi::c_int;

use super::desk::Desk;
use super::ffi::{self as c, Bool, Ptr};
use super::signals::tab;
use super::tabs::{Origin, open};
use super::{pages, tell};
use crate::browsing::news::News;

// Kinds of decisions and of ways to a page.
const GOES: c_int = 0;
const ANSWERED: c_int = 2;
const BY_LINK: c_int = 0;
const BY_HISTORY: c_int = 2;

/// Whether a page may go somewhere. Gives 1 if it was decided here.
pub(super) unsafe extern "C" fn decide(web: Ptr, decision: Ptr, kind: c_int, data: Ptr) -> Bool {
    let Some(tab) = tab(data) else {
        return 0;
    };
    // SAFETY: the kind says which decision this is, and all of it lives during the call.
    unsafe {
        if kind == ANSWERED {
            let is_page = c::webkit_response_policy_decision_is_main_frame_main_resource(decision);
            if is_page != 0
                && c::webkit_response_policy_decision_is_mime_type_supported(decision) == 0
            {
                c::webkit_policy_decision_download(decision);
                return 1;
            }
            return 0;
        }
        if kind != GOES {
            return 0;
        }
        let action = c::webkit_navigation_policy_decision_get_navigation_action(decision);
        let request = c::webkit_navigation_action_get_request(action);
        let to = c::read(c::webkit_uri_request_get_uri(request));
        let way = c::webkit_navigation_action_get_navigation_type(action);
        let is_ours = tab.ours.replace(false) || way == BY_HISTORY;
        let scheme = to.split(':').next().unwrap_or_default();
        let from = c::read(c::webkit_web_view_get_uri(web));
        let allowed = match scheme {
            // A website must not lead to files of the user, even if it knew the address.
            pages::SCHEME => is_ours || from.starts_with(pages::SCHEME),
            "http" | "https" | "about" | "data" | "blob" | "javascript" => true,
            "file" => false,
            // For another program, such as the one for mail.
            _ => {
                if way == BY_LINK {
                    tell(tab.id, News::TabWanted(to));
                }
                c::webkit_policy_decision_ignore(decision);
                return 1;
            }
        };
        if !allowed {
            tell(tab.id, News::Kept(to));
            c::webkit_policy_decision_ignore(decision);
            return 1;
        }
        let with_control = c::webkit_navigation_action_get_modifiers(action) & 1 != 0;
        let with_wheel = c::webkit_navigation_action_get_mouse_button(action) == 2;
        if way == BY_LINK && (with_control || with_wheel) {
            // Files of the user have addresses that only this process understands.
            if let Some(id) = Desk::with(Desk::next_by_page)
                && let Some(new) = open(id, Origin::App(tab.session))
            {
                new.ours.set(true);
                c::webkit_web_view_load_uri(new.web, c::text(&to).as_ptr());
                tell(tab.id, News::TabCame(id));
            }
            c::webkit_policy_decision_ignore(decision);
            return 1;
        }
    }
    0
}
