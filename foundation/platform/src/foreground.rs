//! Brings a window to the front because another program was asked to.
//!
//! On Wayland a program cannot raise its own window, or any of them could take the keys
//! away from the user. The program where the user has clicked gets a token instead, and hands
//! it on. GPUI uses such a token only for the first window of a program, so for a window
//! that is open already it has to be shown to the desktop here.

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

/// Shows the token to the desktop. Returns whether it got there, which says nothing about
/// what the desktop does. Otherwise the window has to ask in the usual way.
///
/// Unlike the rest of this crate it belongs on the UI thread, which owns the window. It
/// waits only for a short answer of the desktop.
#[must_use]
pub fn bring_to_front(window: &(impl HasWindowHandle + HasDisplayHandle), token: &str) -> bool {
    #[cfg(target_os = "linux")]
    return match wayland::activate(window, token) {
        Ok(()) => true,
        Err(error) => {
            log::debug!("the token cannot be used: {error}");
            false
        }
    };
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (window, token);
        false
    }
}

#[cfg(target_os = "linux")]
#[allow(unsafe_code, reason = "GPUI gives only pointers to its connection")]
mod wayland {
    use std::error::Error;

    use raw_window_handle::{
        HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
    };
    use wayland_backend::client::{Backend, ObjectId};
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::wl_registry::{self, WlRegistry};
    use wayland_client::protocol::wl_surface::WlSurface;
    use wayland_client::{Connection, Dispatch, Proxy as _, QueueHandle};
    use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::{
        self, XdgActivationV1,
    };

    pub(super) fn activate(
        window: &(impl HasWindowHandle + HasDisplayHandle),
        token: &str,
    ) -> Result<(), Box<dyn Error>> {
        let unfit = |error: HandleError| error.to_string();
        let display = window.display_handle().map_err(unfit)?;
        let surface = window.window_handle().map_err(unfit)?;
        let (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(surface)) =
            (display.as_raw(), surface.as_raw())
        else {
            return Err("this is not Wayland".into());
        };
        // SAFETY: the handles borrow the window, so its connection lives until the end of
        // this function, and everything that is made from it here is gone by then.
        let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
        let connection = Connection::from_backend(backend);
        // SAFETY: as above, and the pointer is of a surface, as its type promises.
        let surface =
            unsafe { ObjectId::from_ptr(WlSurface::interface(), surface.surface.as_ptr().cast()) }?;
        let surface = WlSurface::from_id(&connection, surface)?;
        // With a queue of its own, nothing that is meant for GPUI gets lost.
        let (globals, queue) = registry_queue_init::<Nobody>(&connection)?;
        let activation: XdgActivationV1 = globals.bind(&queue.handle(), 1..=1, ())?;
        activation.activate(token.to_owned(), &surface);
        activation.destroy();
        connection.flush()?;
        Ok(())
    }

    /// Nothing that could arrive matters here.
    struct Nobody;

    impl Dispatch<WlRegistry, GlobalListContents> for Nobody {
        fn event(
            _: &mut Self,
            _: &WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<XdgActivationV1, ()> for Nobody {
        fn event(
            _: &mut Self,
            _: &XdgActivationV1,
            _: xdg_activation_v1::Event,
            (): &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }
}
