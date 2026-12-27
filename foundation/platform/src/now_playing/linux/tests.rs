//! Tests that talk to the player as a desktop does, but without a bus between them.

use std::collections::HashMap;
use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use zbus::export::serde::de::DeserializeOwned;
use zbus::{DynamicType, Guid, OwnedVariant, Type, Variant};

use super::super::tests::now;
use super::super::{AtEnd, Motion, Now};
use super::*;

const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

struct Desktop {
    connection: Connection,
    teller: Sender<Told>,
    wishes: mpsc::Receiver<Wish>,
}

impl Desktop {
    fn new(first: Now) -> Self {
        let (here, there) = UnixStream::pair().unwrap();
        let (teller, told) = unbounded();
        let (sender, wishes) = mpsc::channel();
        thread::spawn(move || {
            let bus = Builder::unix_stream(there).server(Guid::generate()).p2p();
            let wish = move |wish| sender.send(wish).unwrap();
            zbus::block_on(run(bus, Arc::new(wish), &told)).unwrap();
        });
        tell(&teller, first);
        let bus = Builder::unix_stream(here).p2p();
        Self {
            connection: zbus::block_on(bus.build()).unwrap(),
            teller,
            wishes,
        }
    }

    fn call<B>(&self, interface: &str, method: &str, body: &B) -> zbus::Result<zbus::Message>
    where
        B: zbus::export::serde::Serialize + DynamicType,
    {
        let none = None::<&str>;
        let call = self
            .connection
            .call_method(none, PATH, Some(interface), method, body);
        zbus::block_on(call)
    }

    fn all(&self) -> HashMap<String, OwnedVariant> {
        body(&self.call(PROPERTIES, "GetAll", &(PLAYER,)).unwrap())
    }

    /// Asks until it is so, as what is told arrives a little later.
    #[track_caller]
    fn wait(&self, name: &str, wanted: &str) {
        for _ in 0..200 {
            if format!("{:?}", self.all()[name]).contains(wanted) {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("{name} never was {wanted}: {:?}", self.all()[name]);
    }

    #[track_caller]
    fn wants(&self, method: &str, wish: Wish) {
        self.call(PLAYER, method, &()).unwrap();
        assert_eq!(self.wishes.recv().unwrap(), wish);
    }

    fn set(&self, name: &str, value: Variant<'_>) {
        self.call(PROPERTIES, "Set", &(PLAYER, name, value))
            .unwrap();
    }
}

fn tell(teller: &Sender<Told>, now: Now) {
    let at = Instant::now();
    teller.try_send(Told { now, at }).unwrap();
}

fn body<T: DeserializeOwned + Type>(message: &zbus::Message) -> T {
    message.body().deserialize().unwrap()
}

#[test]
fn the_desktop_sees_what_plays() {
    let desktop = Desktop::new(now(10));
    desktop.wait("PlaybackStatus", "Playing");
    let metadata = format!("{:?}", desktop.all()["Metadata"]);
    for part in [
        "A song",
        "Somebody",
        "100000000",
        "a%20song.flac",
        "/playing/0",
    ] {
        assert!(metadata.contains(part), "{part} is not in {metadata}");
    }
    desktop.wait("CanGoNext", "true");
    desktop.wait("CanGoPrevious", "false");
    let changed = Now {
        motion: Motion::Paused,
        at_end: AtEnd::Repeat,
        ..now(50)
    };
    tell(&desktop.teller, changed);
    desktop.wait("PlaybackStatus", "Paused");
    desktop.wait("LoopStatus", "Track");
    desktop.wait("Position", "50000000");
}

#[test]
fn what_the_desktop_wants_arrives() {
    let desktop = Desktop::new(now(10));
    desktop.wants("PlayPause", Wish::Toggle);
    desktop.wants("Next", Wish::Next);
    desktop.wants("Stop", Wish::Stop);
    desktop.call(PLAYER, "Seek", &(-5_000_000_i64,)).unwrap();
    assert_eq!(desktop.wishes.recv().unwrap(), Wish::JumpBy(-5.0));
    desktop.set("Volume", Variant::from(7.0));
    assert_eq!(desktop.wishes.recv().unwrap(), Wish::Volume(1.0));
    desktop.set("LoopStatus", Variant::from("Track"));
    let repeat = Wish::AtEnd(AtEnd::Repeat);
    assert_eq!(desktop.wishes.recv().unwrap(), repeat);

    // Neither a place in another film nor one behind the end.
    let go = |track: &str, place: i64| {
        let track = zbus::ObjectPath::try_from(track).unwrap();
        desktop
            .call(PLAYER, "SetPosition", &(track, place))
            .unwrap();
    };
    go("/org/onyx/playing/7", 3_000_000);
    go("/org/onyx/playing/0", 300_000_000);
    go("/org/onyx/playing/0", 3_000_000);
    let place = Wish::GoTo(Duration::from_secs(3));
    assert_eq!(desktop.wishes.recv().unwrap(), place);
    assert!(desktop.wishes.try_recv().is_err());
}
