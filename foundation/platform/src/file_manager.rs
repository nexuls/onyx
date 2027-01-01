//! "Show in folder", as browsers and other programs ask for it on Linux.
//!
//! They call `org.freedesktop.FileManager1` on the bus. If the user has made Onyx the
//! default, the bus starts it for that with [`ARGUMENT`]. It takes the calls, gives the
//! name back, and then goes on like any other start: to the Onyx that runs, or with a
//! window of its own.

use onyx_core::Destination;

use crate::together::Arrival;

/// The argument with which the bus starts Onyx for this.
pub const ARGUMENT: &str = "--file-manager";

/// The name that stands for the file manager of the desktop.
pub(crate) const NAME: &str = "org.freedesktop.FileManager1";

/// Waits for the call that Onyx was started for. Blocks, and gives up after some seconds.
#[must_use]
pub fn called() -> Option<Arrival> {
    #[cfg(target_os = "linux")]
    return linux::called(zbus::connection::Builder::session);
    #[cfg(not(target_os = "linux"))]
    None
}

/// Puts calls together that came at the same time.
#[cfg_attr(not(target_os = "linux"), allow(dead_code, reason = "nobody calls"))]
fn join(mut first: Arrival, others: impl IntoIterator<Item = Arrival>) -> Arrival {
    for other in others {
        let new = |place: &Destination| !first.places.contains(place);
        let places: Vec<_> = other.places.into_iter().filter(new).collect();
        first.places.extend(places);
        // The latest is the one that still counts.
        first.token = other.token.or(first.token);
    }
    first
}

#[cfg(target_os = "linux")]
mod linux {
    use std::sync::mpsc::{Sender, channel};
    use std::time::Duration;

    use onyx_core::{AbsPath, Destination};
    use zbus::connection::Builder;
    use zbus::{fdo, interface};

    use super::{Arrival, NAME, join};
    use crate::served::Served;
    use crate::together::paths;

    const PATH: &str = "/org/freedesktop/FileManager1";
    /// The bus hands over the call as soon as the name is taken.
    const PATIENCE: Duration = Duration::from_secs(10);

    pub(super) fn called(bus: impl Fn() -> Builder<'static> + Send + 'static) -> Option<Arrival> {
        let (sender, calls) = channel();
        let begun = Served::start("file manager", async move || {
            let manager = Manager { sender };
            // Another file manager that has the name keeps it.
            let alone = bus()
                .name(NAME)
                .allow_name_replacements(false)
                .replace_existing_names(false);
            match alone.serve_at(PATH, manager).build().await {
                Ok(connection) => (Ok(()), Some(connection)),
                Err(error) => (Err(error), None),
            }
        });
        let served = match begun {
            Ok((Ok(()), served)) => served,
            Ok((Err(error), _)) => {
                log::warn!("this is not the file manager of the desktop: {error}");
                return None;
            }
            Err(error) => {
                log::warn!("nobody can be heard: {error}");
                return None;
            }
        };
        let first = calls.recv_timeout(PATIENCE).ok()?;
        // Whoever calls from now on starts another one.
        drop(served);
        Some(join(first, calls.try_iter()))
    }

    struct Manager {
        sender: Sender<Arrival>,
    }

    impl Manager {
        fn show(
            &self,
            uris: &[String],
            token: String,
            how: fn(AbsPath) -> Destination,
        ) -> fdo::Result<()> {
            let places: Vec<_> = paths(uris)?.into_iter().map(how).collect();
            if places.is_empty() {
                return Err(fdo::Error::InvalidArgs("there is nothing to show".into()));
            }
            let token = Some(token).filter(|token| !token.is_empty());
            let sent = self.sender.send(Arrival { places, token });
            sent.map_err(|_| fdo::Error::Failed("Onyx was asked before".into()))
        }
    }

    #[expect(clippy::needless_pass_by_value, reason = "the macro wants it so")]
    #[interface(name = "org.freedesktop.FileManager1")]
    impl Manager {
        fn show_folders(&self, uris: Vec<String>, startup_id: String) -> fdo::Result<()> {
            self.show(&uris, startup_id, Destination::Inside)
        }

        fn show_items(&self, uris: Vec<String>, startup_id: String) -> fdo::Result<()> {
            self.show(&uris, startup_id, Destination::Beside)
        }

        /// The sidebar has the properties of what is chosen.
        fn show_item_properties(&self, uris: Vec<String>, startup_id: String) -> fdo::Result<()> {
            self.show(&uris, startup_id, Destination::Beside)
        }
    }

    #[cfg(test)]
    mod tests {
        use std::thread;

        use super::*;
        use crate::private_bus::PrivateBus;

        #[test]
        #[ignore = "needs dbus-daemon"]
        fn a_call_is_heard_once_and_the_name_is_free_again() {
            let bus = PrivateBus::start();
            let door = bus.door();
            let hearing = thread::spawn(move || called(door));
            let caller = zbus::block_on(bus.door()().build()).unwrap();
            let call = |uri: &str| {
                let body = (vec![uri], "token");
                let call = caller.call_method(Some(NAME), PATH, Some(NAME), "ShowItems", &body);
                zbus::block_on(call)
            };
            // Until the other thread has the name.
            while call("file:///a%20b").is_err() {
                assert!(!hearing.is_finished(), "it gave up");
                thread::yield_now();
            }
            let heard = hearing.join().unwrap().unwrap();
            let path = AbsPath::parse("/a b").unwrap();
            assert_eq!(heard.places, [Destination::Beside(path)]);
            assert_eq!(heard.token.as_deref(), Some("token"));
            assert!(call("file:///a").is_err(), "nobody is there any more");
        }
    }
}

#[cfg(test)]
mod tests {
    use onyx_core::AbsPath;

    use super::*;

    #[test]
    fn calls_at_the_same_time_become_one() {
        let root = std::env::temp_dir();
        let place = |name: &str| Destination::Beside(AbsPath::parse(root.join(name)).unwrap());
        let call = |names: &[&str], token: Option<&str>| Arrival {
            places: names.iter().map(|name| place(name)).collect(),
            token: token.map(ToOwned::to_owned),
        };
        let others = [call(&["a", "b"], Some("2")), call(&["c"], None)];
        let joined = join(call(&["a"], Some("1")), others);
        assert_eq!(joined, call(&["a", "b", "c"], Some("2")));
    }
}
