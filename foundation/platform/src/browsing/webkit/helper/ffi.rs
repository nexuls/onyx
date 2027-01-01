//! The functions of WebKit and its libraries that the helper calls.
//!
//! They are looked up when the helper starts, so that Onyx needs none of them to start
//! itself. The list follows the headers of WPE WebKit 2.54 and glib. If an older version
//! lacks one of them, loading says which.

use std::ffi::{CStr, CString, c_char, c_double, c_int, c_uint, c_void};
use std::io;
use std::sync::OnceLock;

/// Every object of the library. Their kinds are kept apart by the names of arguments only,
/// as the library checks them itself.
pub(super) type Ptr = *mut c_void;
/// A text that ends with 0.
pub(super) type Text = *const c_char;
/// 0 or 1.
pub(super) type Bool = c_int;
/// What is run later or for a signal. Signals differ in their arguments.
pub(super) type Callback = unsafe extern "C" fn();

mod shapes;
pub(super) use shapes::*;

macro_rules! functions {
    ($(fn $name:ident($($argument:ident: $kind:ty),* $(,)?) $(-> $gives:ty)?;)+) => {
        #[allow(non_snake_case, reason = "the names are those of the library")]
        struct Functions {
            $($name: unsafe extern "C" fn($($kind),*) $(-> $gives)?,)+
        }

        impl Functions {
            fn find(library: Ptr) -> io::Result<Self> {
                Ok(Self {
                    $($name: {
                        let found = symbol(library, stringify!($name))?;
                        // SAFETY: the library has this function, and the header says that it
                        // takes and gives this.
                        unsafe { std::mem::transmute::<Ptr, unsafe extern "C" fn($($kind),*) $(-> $gives)?>(found) }
                    },)+
                })
            }
        }

        $(
            /// The function of the library with this name.
            #[allow(clippy::too_many_arguments, reason = "the library wants them")]
            pub(super) unsafe fn $name($($argument: $kind),*) $(-> $gives)? {
                // SAFETY: whoever calls this keeps to the header.
                unsafe { (functions().$name)($($argument),*) }
            }
        )+
    };
}

static FUNCTIONS: OnceLock<Functions> = OnceLock::new();

fn functions() -> &'static Functions {
    FUNCTIONS
        .get()
        .expect("the helper loads the library before all else")
}

/// Loads the library. Nothing else here may be called before.
pub(super) fn load(name: &str) -> io::Result<()> {
    let name = text(name);
    // SAFETY: the name ends with 0. What runs while the library loads is the library itself.
    let library = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL) };
    if library.is_null() {
        return Err(io::Error::other("the library could not be loaded"));
    }
    let found = Functions::find(library)?;
    let _ = FUNCTIONS.set(found);
    Ok(())
}

/// Also finds what is in the libraries that the library itself needs.
fn symbol(library: Ptr, name: &str) -> io::Result<Ptr> {
    let text = text(name);
    // SAFETY: the library was loaded, and the name ends with 0.
    let found = unsafe { libc::dlsym(library, text.as_ptr()) };
    if found.is_null() {
        return Err(io::Error::other(format!(
            "the library is too old, it has no {name}"
        )));
    }
    Ok(found)
}

/// A text for the library. What is behind a 0 would not arrive, so that goes.
pub(super) fn text(text: &str) -> CString {
    CString::new(text.split('\0').next().unwrap_or_default()).unwrap_or_default()
}

/// A text of the library, or nothing if it has none.
///
/// # Safety
///
/// `text` is null, or ends with 0 and stays as it is during the call.
pub(super) unsafe fn read(text: Text) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: as above.
    unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned()
}

/// The functions of a class, as the library calls them.
///
/// # Safety
///
/// `object` lives.
pub(super) unsafe fn class_of(object: Ptr) -> *mut Ptr {
    // SAFETY: each object begins with the address of its class.
    unsafe { *object.cast::<*mut Ptr>() }
}

functions! {
    // glib: the loop, objects, memory.
    fn g_main_loop_new(context: Ptr, runs: Bool) -> Ptr;
    fn g_main_loop_run(main: Ptr);
    fn g_main_loop_quit(main: Ptr);
    fn g_idle_add_full(priority: c_int, run: Later, data: Ptr, free: Option<Free>) -> c_uint;
    fn g_get_monotonic_time() -> i64;
    fn g_source_new(funcs: *const SourceFuncs, size: c_uint) -> Ptr;
    fn g_source_set_callback(source: Ptr, run: Later, data: Ptr, free: Option<Free>);
    fn g_source_set_priority(source: Ptr, priority: c_int);
    fn g_source_set_ready_time(source: Ptr, time: i64);
    fn g_source_attach(source: Ptr, context: Ptr) -> c_uint;
    fn g_source_destroy(source: Ptr);
    fn g_source_unref(source: Ptr);
    fn g_object_ref(object: Ptr) -> Ptr;
    fn g_object_unref(object: Ptr);
    fn g_object_new_with_properties(kind: usize, count: c_uint, names: *const Text, values: *const Value) -> Ptr;
    fn g_value_init(value: *mut Value, kind: usize) -> *mut Value;
    fn g_value_set_object(value: *mut Value, object: Ptr);
    fn g_value_set_uint(value: *mut Value, number: c_uint);
    fn g_value_unset(value: *mut Value);
    fn g_object_get_type() -> usize;
    fn g_type_query(kind: usize, query: *mut TypeQuery);
    fn g_type_register_static_simple(parent: usize, name: Text, class_size: c_uint, class_init: Option<Callback>, instance_size: c_uint, init: Option<Callback>, flags: c_uint) -> usize;
    fn g_signal_connect_data(object: Ptr, signal: Text, run: Callback, data: Ptr, free: Option<Free>, flags: c_uint) -> u64;
    fn g_free(memory: Ptr);
    fn g_clear_error(error: *mut *mut Error);
    fn g_error_new_literal(domain: u32, code: c_int, message: Text) -> *mut Error;
    fn g_io_error_quark() -> u32;
    fn g_bytes_new(data: *const u8, length: usize) -> Ptr;
    fn g_bytes_get_data(bytes: Ptr, length: *mut usize) -> *const u8;
    fn g_bytes_unref(bytes: Ptr);
    fn g_memory_input_stream_new_from_bytes(bytes: Ptr) -> Ptr;
    fn soup_message_headers_new(kind: c_int) -> Ptr;
    fn soup_message_headers_append(headers: Ptr, name: Text, value: Text);
    fn soup_message_headers_get_one(headers: Ptr, name: Text) -> Text;

    // The platform below WebKit: a display without a screen, and what a user does.
    fn wpe_display_headless_new() -> Ptr;
    fn wpe_display_connect(display: Ptr, error: *mut *mut Error) -> Bool;
    fn wpe_display_set_available_input_devices(display: Ptr, devices: c_uint);
    fn wpe_display_get_clipboard(display: Ptr) -> Ptr;
    fn wpe_display_get_keymap(display: Ptr) -> Ptr;
    fn wpe_display_get_settings(display: Ptr) -> Ptr;
    fn wpe_settings_set_boolean(settings: Ptr, key: Text, value: Bool, source: c_int, error: *mut *mut Error) -> Bool;
    fn wpe_keymap_get_entries_for_keyval(map: Ptr, value: c_uint, entries: *mut *mut KeymapEntry, count: *mut c_uint) -> Bool;
    fn wpe_screen_get_type() -> usize;
    fn wpe_screen_set_size(screen: Ptr, width: c_int, height: c_int);
    fn wpe_screen_set_refresh_rate(screen: Ptr, thousandths: c_int);
    fn wpe_screen_sync_observer_get_type() -> usize;
    fn wpe_toplevel_resize(top: Ptr, width: c_int, height: c_int) -> Bool;
    fn wpe_toplevel_scale_changed(top: Ptr, scale: c_double);
    fn wpe_toplevel_screen_changed(top: Ptr);
    fn wpe_view_get_toplevel(view: Ptr) -> Ptr;
    fn wpe_view_set_visible(view: Ptr, visible: Bool);
    fn wpe_view_map(view: Ptr);
    fn wpe_view_focus_in(view: Ptr);
    fn wpe_view_focus_out(view: Ptr);
    fn wpe_view_event(view: Ptr, event: Ptr);
    fn wpe_view_compute_press_count(view: Ptr, x: c_double, y: c_double, button: c_uint, time: u32) -> c_uint;
    fn wpe_view_buffer_rendered(view: Ptr, buffer: Ptr);
    fn wpe_view_buffer_released(view: Ptr, buffer: Ptr);
    fn wpe_buffer_import_to_pixels(buffer: Ptr, error: *mut *mut Error) -> Ptr;
    fn wpe_buffer_get_width(buffer: Ptr) -> c_int;
    fn wpe_buffer_get_height(buffer: Ptr) -> c_int;
    fn wpe_event_unref(event: Ptr);
    fn wpe_event_pointer_move_new(kind: c_int, view: Ptr, source: c_int, time: u32, held: c_uint, x: c_double, y: c_double, by_x: c_double, by_y: c_double) -> Ptr;
    fn wpe_event_pointer_button_new(kind: c_int, view: Ptr, source: c_int, time: u32, held: c_uint, button: c_uint, x: c_double, y: c_double, count: c_uint) -> Ptr;
    fn wpe_event_scroll_new(view: Ptr, source: c_int, time: u32, held: c_uint, by_x: c_double, by_y: c_double, precise: Bool, ends: Bool, x: c_double, y: c_double) -> Ptr;
    fn wpe_event_keyboard_new(kind: c_int, view: Ptr, source: c_int, time: u32, held: c_uint, code: c_uint, value: c_uint) -> Ptr;
    fn wpe_clipboard_content_new() -> Ptr;
    fn wpe_clipboard_content_unref(content: Ptr);
    fn wpe_clipboard_content_set_text(content: Ptr, text: Text);
    fn wpe_clipboard_content_get_text(content: Ptr) -> Text;
    fn wpe_clipboard_set_content(clipboard: Ptr, content: Ptr);

    // WebKit: pages.
    fn webkit_web_view_get_type() -> usize;
    fn webkit_web_context_new() -> Ptr;
    fn webkit_web_context_register_uri_scheme(context: Ptr, scheme: Text, run: unsafe extern "C" fn(Ptr, Ptr), data: Ptr, free: Option<Free>);
    fn webkit_web_context_get_security_manager(context: Ptr) -> Ptr;
    fn webkit_security_manager_register_uri_scheme_as_secure(manager: Ptr, scheme: Text);
    fn webkit_security_manager_register_uri_scheme_as_cors_enabled(manager: Ptr, scheme: Text);
    fn webkit_security_manager_register_uri_scheme_as_display_isolated(manager: Ptr, scheme: Text);
    fn webkit_network_session_new(data: Text, cache: Text) -> Ptr;
    fn webkit_network_session_new_ephemeral() -> Ptr;
    fn webkit_network_session_set_itp_enabled(session: Ptr, enabled: Bool);
    fn webkit_network_session_get_cookie_manager(session: Ptr) -> Ptr;
    fn webkit_cookie_manager_set_persistent_storage(manager: Ptr, file: Text, kind: c_int);
    fn webkit_settings_get_all_features() -> Ptr;
    fn webkit_feature_list_get_length(list: Ptr) -> usize;
    fn webkit_feature_list_get(list: Ptr, index: usize) -> Ptr;
    fn webkit_feature_list_unref(list: Ptr);
    fn webkit_feature_get_identifier(feature: Ptr) -> Text;
    fn webkit_settings_set_feature_enabled(settings: Ptr, feature: Ptr, enabled: Bool);
    fn webkit_web_view_get_settings(web: Ptr) -> Ptr;
    fn webkit_web_view_get_wpe_view(web: Ptr) -> Ptr;
    fn webkit_web_view_load_uri(web: Ptr, address: Text);
    fn webkit_web_view_get_uri(web: Ptr) -> Text;
    fn webkit_web_view_get_title(web: Ptr) -> Text;
    fn webkit_web_view_go_back(web: Ptr);
    fn webkit_web_view_go_forward(web: Ptr);
    fn webkit_web_view_can_go_back(web: Ptr) -> Bool;
    fn webkit_web_view_can_go_forward(web: Ptr) -> Bool;
    fn webkit_web_view_reload(web: Ptr);
    fn webkit_web_view_stop_loading(web: Ptr);
    fn webkit_web_view_is_loading(web: Ptr) -> Bool;
    fn webkit_web_view_get_find_controller(web: Ptr) -> Ptr;
    fn webkit_find_controller_search(finder: Ptr, text: Text, options: u32, most: c_uint);
    fn webkit_find_controller_search_finish(finder: Ptr);

    // WebKit: where pages go.
    fn webkit_navigation_policy_decision_get_navigation_action(decision: Ptr) -> Ptr;
    fn webkit_response_policy_decision_is_mime_type_supported(decision: Ptr) -> Bool;
    fn webkit_response_policy_decision_is_main_frame_main_resource(decision: Ptr) -> Bool;
    fn webkit_policy_decision_ignore(decision: Ptr);
    fn webkit_policy_decision_download(decision: Ptr);
    fn webkit_navigation_action_get_request(action: Ptr) -> Ptr;
    fn webkit_navigation_action_get_navigation_type(action: Ptr) -> c_int;
    fn webkit_navigation_action_get_mouse_button(action: Ptr) -> c_uint;
    fn webkit_navigation_action_get_modifiers(action: Ptr) -> c_uint;
    fn webkit_uri_request_get_uri(request: Ptr) -> Text;
    fn webkit_uri_scheme_request_get_uri(request: Ptr) -> Text;
    fn webkit_uri_scheme_request_get_http_headers(request: Ptr) -> Ptr;
    fn webkit_uri_scheme_request_get_web_view(request: Ptr) -> Ptr;
    fn webkit_uri_scheme_request_finish_error(request: Ptr, error: *mut Error);
    fn webkit_uri_scheme_request_finish_with_response(request: Ptr, response: Ptr);
    fn webkit_uri_scheme_response_new(stream: Ptr, length: i64) -> Ptr;
    fn webkit_uri_scheme_response_set_content_type(response: Ptr, kind: Text);
    fn webkit_uri_scheme_response_set_status(response: Ptr, status: c_uint, reason: Text);
    fn webkit_uri_scheme_response_set_http_headers(response: Ptr, headers: Ptr);

    // WebKit: what pages want of the user.
    fn webkit_script_dialog_ref(dialog: Ptr) -> Ptr;
    fn webkit_script_dialog_unref(dialog: Ptr);
    fn webkit_script_dialog_close(dialog: Ptr);
    fn webkit_script_dialog_get_dialog_type(dialog: Ptr) -> c_int;
    fn webkit_script_dialog_get_message(dialog: Ptr) -> Text;
    fn webkit_script_dialog_prompt_get_default_text(dialog: Ptr) -> Text;
    fn webkit_script_dialog_prompt_set_text(dialog: Ptr, text: Text);
    fn webkit_script_dialog_confirm_set_confirmed(dialog: Ptr, yes: Bool);
    fn webkit_option_menu_get_n_items(menu: Ptr) -> c_uint;
    fn webkit_option_menu_get_item(menu: Ptr, index: c_uint) -> Ptr;
    fn webkit_option_menu_item_get_label(item: Ptr) -> Text;
    fn webkit_option_menu_item_is_group_label(item: Ptr) -> Bool;
    fn webkit_option_menu_item_is_enabled(item: Ptr) -> Bool;
    fn webkit_option_menu_item_is_selected(item: Ptr) -> Bool;
    fn webkit_option_menu_activate_item(menu: Ptr, index: c_uint);
    fn webkit_option_menu_close(menu: Ptr);
    fn webkit_file_chooser_request_get_select_multiple(request: Ptr) -> Bool;
    fn webkit_file_chooser_request_select_files(request: Ptr, files: *const Text);
    fn webkit_file_chooser_request_cancel(request: Ptr);
    fn webkit_hit_test_result_context_is_link(result: Ptr) -> Bool;
    fn webkit_hit_test_result_get_link_uri(result: Ptr) -> Text;
    fn webkit_download_get_web_view(download: Ptr) -> Ptr;
    fn webkit_download_get_request(download: Ptr) -> Ptr;
    fn webkit_download_cancel(download: Ptr);
    fn webkit_download_get_destination(download: Ptr) -> Text;
    fn webkit_download_set_destination(download: Ptr, file: Text);
    fn webkit_download_set_allow_overwrite(download: Ptr, allowed: Bool);
}
