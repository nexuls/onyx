//! [`Sharing`]: one talk that can be shared.

mod measured;
mod meeting;
mod told;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use gpui_kit::{AppContext as _, Context, EventEmitter, Task};
use onyx_guests::talk::{Code, GuestId, View};
use onyx_guests::{
    Address, Door, Heard, Host, Line, Order, QrCode, Quality, Settings, Wire, new_code, new_pass,
};
use onyx_ui::ActiveSettings as _;

pub use self::meeting::Meeting;
pub(crate) use self::meeting::Trouble;

/// How often the rules look at the clock.
const TICK: Duration = Duration::from_secs(1);

/// Whether the talk is shared, with everything that belongs to that.
pub struct Sharing {
    /// What the audience sees, or saw last.
    view: View,
    is_seen: bool,
    /// What the watch said, whether it goes on, and when that was.
    time: (Duration, bool, Instant),
    shared: Option<Shared>,
    /// Why it could not be begun.
    trouble: Option<Trouble>,
    /// Where to meet if the user has chosen no other place.
    usual: Option<Address>,
    /// Whether the speaker looks at the guests, and not at the notes.
    is_open: bool,
    /// Whether they look at all numbers of the connections there.
    shows_connections: bool,
}

struct Shared {
    host: Host,
    wire: Wire,
    code: Code,
    link: String,
    picture: Option<QrCode>,
    meeting: Meeting,
    /// Of those who are connected.
    measured: BTreeMap<Line, Quality>,
    _heard: Task<()>,
    _tick: Task<()>,
}

/// What has to be done outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharingEvent {
    /// It is shared now, and the slides are needed.
    Began,
    /// A guest wants the audience to see this. It has to be begun at once.
    Wanted(View),
    /// It is not shared any more.
    Ended,
}

impl EventEmitter<SharingEvent> for Sharing {}

impl Sharing {
    /// Begins without sharing anything. No network is touched before [`Self::start`].
    #[must_use]
    pub const fn new(
        view: View,
        is_seen: bool,
        (passed, is_running): (Duration, bool),
        now: Instant,
        usual: Option<Address>,
    ) -> Self {
        Self {
            view,
            is_seen,
            time: (passed, is_running, now),
            shared: None,
            trouble: None,
            usual,
            is_open: false,
            shows_connections: false,
        }
    }

    /// Shares the talk under a new code.
    pub fn start(&mut self, cx: &mut Context<Self>) {
        if self.shared.is_some() {
            return;
        }
        let settings = cx.settings::<Settings>();
        let chosen = settings.meeting.clone();
        let Some(address) = chosen.or_else(|| self.usual.clone()) else {
            self.trouble = Some(Trouble::NoMeetingPoint);
            return cx.notify();
        };
        match self.share(address, &settings, cx) {
            Ok(shared) => {
                (self.shared, self.trouble) = (Some(shared), None);
                cx.emit(SharingEvent::Began);
            }
            Err(error) => {
                log::error!("a talk cannot be shared: {error}");
                self.trouble = Some(Trouble::NoNetwork);
            }
        }
        cx.notify();
    }

    fn share(
        &self,
        address: Address,
        settings: &Settings,
        cx: &Context<Self>,
    ) -> std::io::Result<Shared> {
        let code = new_code();
        let link = address.link(&code);
        let (wire, heard) = Wire::start(address, code.clone(), settings.direct())?;
        let now = cx.background_executor().now();
        let mut host = Host::new(self.view, settings.name.clone().into(), now);
        // Nobody is there who could be told, so all of this gives no orders.
        let (passed, is_running, then) = self.time;
        let since = if is_running {
            now.saturating_duration_since(then)
        } else {
            Duration::ZERO
        };
        host.time(passed + since, is_running, now);
        host.set_signals(settings.signals.clone().into(), now);
        if !self.is_seen {
            host.moving();
        }
        let listening = cx.spawn(async move |this, cx| {
            while let Ok(it) = heard.recv().await {
                if this.update(cx, |this, cx| this.hear(it, cx)).is_err() {
                    return;
                }
            }
        });
        let ticking = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, Self::tick).is_err() {
                    return;
                }
            }
        });
        Ok(Shared {
            host,
            wire,
            picture: QrCode::of(&link),
            code,
            link,
            meeting: Meeting::Calling,
            measured: BTreeMap::new(),
            _heard: listening,
            _tick: ticking,
        })
    }

    /// Ends it for all guests. The talk goes on.
    pub(crate) fn stop(&mut self, cx: &mut Context<Self>) {
        self.end(cx).detach();
    }

    /// The same, and gives what is done as soon as the guests know, for a program that ends.
    pub fn end(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let Some(Shared { host, wire, .. }) = self.shared.take() else {
            return Task::ready(());
        };
        send(&wire, host.end());
        cx.emit(SharingEvent::Ended);
        cx.notify();
        cx.background_spawn(async move { wire.finish() })
    }

    /// Whether guests can come, or are there.
    #[must_use]
    pub const fn is_shared(&self) -> bool {
        self.shared.is_some()
    }

    pub(crate) fn hear(&mut self, heard: Heard, cx: &mut Context<Self>) {
        let Some(shared) = &mut self.shared else {
            return;
        };
        match heard {
            Heard::Met => shared.meeting = Meeting::Open,
            Heard::Away(why) => shared.meeting = Meeting::Away(why),
            Heard::Said(line, words) => self.act(cx, |host, now| host.hear(line, words, now)),
            Heard::Lost(line) => {
                shared.measured.remove(&line);
                self.act(cx, |host, now| host.lost(line, now));
            }
            Heard::Measured(line, quality) => {
                shared.measured.insert(line, quality);
            }
            Heard::Direct(_) => {}
        }
        cx.notify();
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let sent = |it: &Self| it.host().map(|host| host.sent().len());
        let before = sent(self);
        self.act(cx, Host::tick);
        // A signal is over also if no guest is left who could be told.
        if sent(self) != before {
            cx.notify();
        }
    }

    /// Has the rules do something, and passes on what follows from it.
    fn act(&mut self, cx: &mut Context<Self>, act: impl FnOnce(&mut Host, Instant) -> Vec<Order>) {
        let Some(shared) = &mut self.shared else {
            return;
        };
        let orders = act(&mut shared.host, cx.background_executor().now());
        if orders.is_empty() {
            return;
        }
        if let Some(view) = send(&shared.wire, orders) {
            cx.emit(SharingEvent::Wanted(view));
        }
        cx.notify();
    }

    // What the speaker does

    pub(crate) fn admit(&mut self, id: GuestId, cx: &mut Context<Self>) {
        self.act(cx, |host, now| host.admit(id, new_pass(), now));
    }

    pub(crate) fn remove(&mut self, id: GuestId, cx: &mut Context<Self>) {
        self.act(cx, |host, now| host.remove(id, now));
        cx.notify();
    }

    pub(crate) fn hand_control(&mut self, to: Option<GuestId>, cx: &mut Context<Self>) {
        self.act(cx, |host, now| host.hand_control(to, now));
    }

    pub(crate) fn set_door(&mut self, door: Door, cx: &mut Context<Self>) {
        if let Some(shared) = &mut self.shared {
            shared.host.set_door(door);
            cx.notify();
        }
    }

    pub(crate) fn toggle_panel(&mut self, cx: &mut Context<Self>) {
        self.is_open = !self.is_open;
        cx.notify();
    }

    // What there is to see

    /// Whether the speaker looks at the guests.
    pub(crate) const fn is_open(&self) -> bool {
        self.is_open
    }

    pub(crate) const fn trouble(&self) -> Option<Trouble> {
        self.trouble
    }

    pub(crate) fn host(&self) -> Option<&Host> {
        self.shared.as_ref().map(|it| &it.host)
    }

    pub(crate) fn meeting(&self) -> Option<Meeting> {
        self.shared.as_ref().map(|it| it.meeting)
    }

    pub(crate) fn invitation(&self) -> Option<(&Code, &str, Option<&QrCode>)> {
        let shared = self.shared.as_ref()?;
        Some((&shared.code, &shared.link, shared.picture.as_ref()))
    }
}

/// Passes on what is to be said, and gives what is to be shown.
fn send(wire: &Wire, orders: Vec<Order>) -> Option<View> {
    let mut show = None;
    for order in orders {
        match order {
            Order::Tell(line, words) => wire.tell(line, words),
            Order::Close(line) => wire.close(line),
            Order::Show(view) => show = Some(view),
        }
    }
    show
}
