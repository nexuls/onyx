//! What a page wants from the user: an answer, a choice from a menu, or files. Each waits
//! in the tab until the app says something, and a newer one takes its place.

use std::cell::Cell;
use std::ffi::{CString, c_int};
use std::path::PathBuf;
use std::ptr;

use super::desk::{self, Tab};
use super::ffi::{self as c, Bool, Ptr};
use super::tell;
use crate::browsing::news::{Kind, MenuItem, News};
use crate::browsing::orders::Answer;

/// What the library calls a question for a text.
const PROMPT: c_int = 2;

fn take(place: &Cell<Ptr>) -> Option<Ptr> {
    let taken = place.replace(ptr::null_mut());
    (!taken.is_null()).then_some(taken)
}

impl Tab {
    /// A page asks with `alert`, `confirm` or `prompt`, and stands still until the answer.
    ///
    /// # Safety
    ///
    /// `dialog` lives.
    pub(super) unsafe fn ask(&self, dialog: Ptr) -> Bool {
        self.answer(&Answer::No);
        // SAFETY: as above. The question is held until the answer.
        unsafe {
            self.question.set(c::webkit_script_dialog_ref(dialog));
            let number = c::webkit_script_dialog_get_dialog_type(dialog);
            let kind = match number {
                0 => Kind::Alert,
                PROMPT => Kind::Prompt,
                3 => Kind::Leave,
                _ => Kind::Confirm,
            };
            let usual = if number == PROMPT {
                c::read(c::webkit_script_dialog_prompt_get_default_text(dialog))
            } else {
                String::new()
            };
            let text = c::read(c::webkit_script_dialog_get_message(dialog));
            tell(self.id, News::Question { kind, text, usual });
        }
        1
    }

    pub(super) fn answer(&self, answer: &Answer) {
        let Some(question) = take(&self.question) else {
            return;
        };
        // SAFETY: it was held, and is let go at the end. The text lives during the call.
        unsafe {
            match (c::webkit_script_dialog_get_dialog_type(question), answer) {
                (0, _) | (PROMPT, Answer::No) => {}
                (PROMPT, Answer::Yes(text)) => {
                    c::webkit_script_dialog_prompt_set_text(question, c::text(text).as_ptr());
                }
                (_, answer) => {
                    let yes = matches!(answer, Answer::Yes(_));
                    c::webkit_script_dialog_confirm_set_confirmed(question, yes.into());
                }
            }
            c::webkit_script_dialog_close(question);
            c::webkit_script_dialog_unref(question);
        }
    }

    /// A page opens one of its lists.
    ///
    /// # Safety
    ///
    /// Both live.
    pub(super) unsafe fn open_menu(&self, menu: Ptr, place: *const c::Rectangle) -> Bool {
        self.pick(None);
        // SAFETY: as above. The menu is held until something is picked or it closes.
        unsafe {
            self.menu.set(c::g_object_ref(menu));
            let items = (0..c::webkit_option_menu_get_n_items(menu)).map(|index| {
                let item = c::webkit_option_menu_get_item(menu, index);
                MenuItem {
                    label: c::read(c::webkit_option_menu_item_get_label(item)),
                    chosen: c::webkit_option_menu_item_is_selected(item) != 0,
                    available: c::webkit_option_menu_item_is_enabled(item) != 0
                        && c::webkit_option_menu_item_is_group_label(item) == 0,
                }
            });
            let items = items.collect();
            let place = &*place;
            tell(
                self.id,
                News::Menu {
                    at: (place.x.into(), (place.y + place.height).into()),
                    width: place.width.into(),
                    items,
                },
            );
        }
        1
    }

    pub(super) fn pick(&self, item: Option<u32>) {
        let Some(menu) = take(&self.menu) else {
            return;
        };
        // SAFETY: it was held, and is let go at the end.
        unsafe {
            if let Some(item) = item
                && item < c::webkit_option_menu_get_n_items(menu)
            {
                c::webkit_option_menu_activate_item(menu, item);
            }
            c::webkit_option_menu_close(menu);
            c::g_object_unref(menu);
        }
    }

    /// The page closed its list by itself.
    pub(super) fn menu_gone(&self, menu: Ptr) {
        if self.menu.get() == menu {
            self.menu.set(ptr::null_mut());
            // SAFETY: it was held.
            unsafe { c::g_object_unref(menu) };
            tell(self.id, News::MenuGone);
        }
    }

    /// A page wants to have files.
    ///
    /// # Safety
    ///
    /// `request` lives.
    pub(super) unsafe fn ask_for_files(&self, request: Ptr) -> Bool {
        self.give_files(&[]);
        // SAFETY: as above. The request is held until the answer.
        let several = unsafe {
            self.files.set(c::g_object_ref(request));
            c::webkit_file_chooser_request_get_select_multiple(request) != 0
        };
        tell(self.id, News::FilesWanted { several });
        1
    }

    pub(super) fn give_files(&self, files: &[PathBuf]) {
        let Some(request) = take(&self.files) else {
            return;
        };
        let names: Vec<CString> = files.iter().map(|file| desk::path(file)).collect();
        let ends = [ptr::null()];
        let list: Vec<_> = names.iter().map(|name| name.as_ptr()).chain(ends).collect();
        // SAFETY: the list ends with null, and it and its texts live during the call. The
        // request was held, and is let go at the end.
        unsafe {
            if files.is_empty() {
                c::webkit_file_chooser_request_cancel(request);
            } else {
                c::webkit_file_chooser_request_select_files(request, list.as_ptr());
            }
            c::g_object_unref(request);
        }
    }

    /// Nobody will answer any more.
    pub(super) fn forget_wants(&self) {
        self.answer(&Answer::No);
        self.pick(None);
        self.give_files(&[]);
    }
}
