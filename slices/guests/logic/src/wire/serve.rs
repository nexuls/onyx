//! [`Serve`]: what the thread of a [`super::Wire`] does.

use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use mio::{Events, Poll, Waker};
use onyx_talk::{Code, FromGuest};

use super::connection::{Around, Connection};
use super::ended::Ended;
use super::meeting::{Meeting, Post};
use super::pictures::Pictures;
use super::udp::Udp;
use super::{Address, Direct, Heard, Task, UDP};
use crate::room::Line;
use crate::secret::Keys;

/// Everybody who is in, or waits at the door, and some who come and go.
const MOST: usize = 60;
/// Those who are gone, of whom something may still come.
const GONE: usize = 200;
/// Then the others have a turn, before more packets are read.
const PACKETS: usize = 500;
/// So long the last words may take when the talk ends.
const GOODBYE: Duration = Duration::from_secs(2);

pub(super) struct Serve {
    poll: Poll,
    meeting: Meeting,
    udp: Option<Udp>,
    guests: Vec<(Line, Connection)>,
    /// Numbers of those who are gone. What they had sent before may still arrive, and would
    /// look like somebody new.
    gone: VecDeque<u32>,
    /// Of the next guest. A line is never used again.
    line: u64,
    pictures: Pictures,
    tell: async_channel::Sender<Heard>,
    /// The talk is over, and the thread ends by then.
    ends: Option<Instant>,
}

impl Serve {
    pub(super) fn new(
        poll: Poll,
        waker: Arc<Waker>,
        address: Address,
        code: &Code,
        direct: Direct,
        tell: async_channel::Sender<Heard>,
    ) -> io::Result<Self> {
        let udp = match direct {
            Direct::Allowed => Some(Udp::open(poll.registry(), UDP, Arc::clone(&waker))?),
            Direct::Never => None,
        };
        Ok(Self {
            meeting: Meeting::new(address, Keys::of(code), waker),
            poll,
            udp,
            guests: Vec::new(),
            gone: VecDeque::new(),
            line: 0,
            pictures: Pictures::default(),
            tell,
            ends: None,
        })
    }

    pub(super) fn run(mut self, tasks: &mpsc::Receiver<Task>) {
        let mut events = Events::with_capacity(16);
        loop {
            let now = Instant::now();
            self.obey(tasks, now);
            let next = self.turn(now);
            let is_sent = self.meeting.flush();
            if let Some(end) = self.ends
                && (now >= end || (is_sent && self.guests.is_empty()))
            {
                return;
            }
            let next = self.ends.map_or(next, |end| next.min(end));
            let wait = next.saturating_duration_since(Instant::now());
            if let Err(error) = self.poll.poll(&mut events, Some(wait))
                && error.kind() != io::ErrorKind::Interrupted
            {
                log::error!("the network of a talk has failed: {error}");
                return;
            }
        }
    }

    fn obey(&mut self, tasks: &mpsc::Receiver<Task>, now: Instant) {
        loop {
            match tasks.try_recv() {
                Ok(Task::Tell(line, words)) => {
                    if let Some((_, guest)) = self.guests.iter_mut().find(|it| it.0 == line) {
                        guest.tell(&words, &mut self.meeting, now);
                    }
                }
                Ok(Task::Close(line)) => {
                    if let Some((_, guest)) = self.guests.iter_mut().find(|it| it.0 == line) {
                        self.gone.extend(guest.guest());
                        guest.close(&mut self.meeting, now);
                    }
                }
                Ok(Task::Begin { deck, count }) => self.pictures.begin(deck, count),
                Ok(Task::Describe(slide, size, note)) => self.pictures.describe(slide, size, note),
                Ok(Task::Picture(deck, slide, detail, picture)) => {
                    self.pictures.add(deck, slide, detail, &picture);
                }
                Ok(Task::Show(slide)) => self.pictures.show(slide),
                Err(mpsc::TryRecvError::Empty) => return,
                Ok(Task::End) | Err(mpsc::TryRecvError::Disconnected) => {
                    if self.ends.is_none() {
                        self.ends = Some(now + GOODBYE);
                        for (_, guest) in &mut self.guests {
                            guest.close(&mut self.meeting, now);
                        }
                        // Nobody has this number. It ends the room.
                        self.meeting.send(0, &[]);
                    }
                    return;
                }
            }
        }
    }

    /// Everybody has a turn. Gives when the next one is due.
    fn turn(&mut self, now: Instant) -> Instant {
        let mut posts = Vec::new();
        let mut next = self.meeting.drive(self.poll.registry(), now, &mut posts);
        for post in posts {
            self.receive(post, now);
        }
        if let Some(udp) = &mut self.udp {
            next = next.min(udp.tick(now));
            let mut buffer = [0; 2000];
            let mut packets = 0;
            while let Some(packet) = udp.next(&mut buffer) {
                // One that is for nobody is dropped. Anybody can send us packets.
                let _ = self
                    .guests
                    .iter_mut()
                    .any(|(_, it)| it.take(&packet, now, &|it| udp.post(it)));
                packets += 1;
                if packets == PACKETS {
                    next = now;
                    break;
                }
            }
        }
        let mut guests = std::mem::take(&mut self.guests);
        guests.retain_mut(|(line, guest)| {
            let was_direct = guest.is_direct();
            let mut said = Vec::new();
            let fate = guest.drive(&mut self.around(now), &mut said);
            for words in said {
                self.say(Heard::Said(*line, words));
            }
            if !was_direct && guest.is_direct() {
                self.say(Heard::Direct(*line));
            }
            if let Some(quality) = guest.measured(now) {
                self.say(Heard::Measured(*line, quality));
            }
            match fate {
                Ok(at) => next = next.min(at),
                Err(why) => self.lose(*line, guest, why, now),
            }
            fate.is_ok()
        });
        self.guests = guests;
        next
    }

    fn receive(&mut self, post: Post, now: Instant) {
        match post {
            Post::Met => self.say(Heard::Met),
            Post::Away(why) => {
                // Whoever is connected directly does not notice.
                self.keep(now, |_, guest, _| guest.leave_meeting());
                self.say(Heard::Away(why));
            }
            Post::Gone(number) => self.keep(now, |_, guest, _| {
                if guest.guest() == Some(number) {
                    guest.leave_meeting()
                } else {
                    Ok(())
                }
            }),
            Post::Said(number, data) => {
                let is_known = self.guests.iter().any(|it| it.1.guest() == Some(number));
                if !is_known {
                    if self.gone.contains(&number) {
                        return;
                    }
                    if self.guests.len() >= MOST || self.ends.is_some() {
                        self.meeting.send(number, &[]);
                        return;
                    }
                    self.line += 1;
                    let guest = Connection::new(number, now);
                    self.guests.push((Line(self.line), guest));
                }
                let mut data = Some(data);
                let mut heard = None;
                self.keep(now, |line, guest, around| {
                    let Some(data) = data.take_if(|_| guest.guest() == Some(number)) else {
                        return Ok(());
                    };
                    let words = guest.hear_sealed(data, around)?;
                    heard = words.map(|words: FromGuest| Heard::Said(line, words));
                    Ok(())
                });
                if let Some(heard) = heard {
                    self.say(heard);
                }
            }
        }
    }

    /// Asks each guest whether they stay, and lets the others go.
    fn keep(
        &mut self,
        now: Instant,
        mut stays: impl FnMut(Line, &mut Connection, &mut Around<'_>) -> Result<(), Ended>,
    ) {
        let mut guests = std::mem::take(&mut self.guests);
        guests.retain_mut(|(line, guest)| {
            let fate = stays(*line, guest, &mut self.around(now));
            if let Err(why) = fate {
                self.lose(*line, guest, why, now);
            }
            fate.is_ok()
        });
        self.guests = guests;
    }

    fn lose(&mut self, line: Line, guest: &mut Connection, why: Ended, now: Instant) {
        log::info!("the connection to a guest has ended: {why:?}");
        self.gone.extend(guest.guest());
        if self.gone.len() > GONE {
            self.gone.pop_front();
        }
        guest.close(&mut self.meeting, now);
        self.say(Heard::Lost(line));
    }

    fn around(&mut self, now: Instant) -> Around<'_> {
        Around {
            meeting: &mut self.meeting,
            udp: self.udp.as_ref(),
            pictures: &self.pictures,
            now,
        }
    }

    fn say(&self, heard: Heard) {
        // If nobody listens, the end comes as a task.
        let _ = self.tell.try_send(heard);
    }
}
