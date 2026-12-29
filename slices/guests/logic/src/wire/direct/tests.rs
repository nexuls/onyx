//! Tests of a direct connection, with packets that never leave this program.

use std::cell::RefCell;

use onyx_talk::Frame;
use str0m::change::SdpAnswer;

use super::*;

/// What a browser does.
struct Browser {
    rtc: Rtc,
    pictures: ChannelId,
    got: usize,
}

const OURS: &str = "127.0.0.1:4001";
const THEIRS: &str = "127.0.0.1:4002";

fn candidate(address: &str) -> Candidate {
    Candidate::host(address.parse().unwrap(), "udp").unwrap()
}

fn connect(now: Instant) -> (Peer, Browser) {
    let mut rtc = Rtc::builder().build(now);
    rtc.add_local_candidate(candidate(THEIRS));
    let mut change = rtc.sdp_api();
    change.add_channel(WORDS.into());
    let pictures = change.add_channel(PICTURES.into());
    let (offer, pending) = change.apply().unwrap();
    let (peer, answer) = Peer::answer(&offer.to_sdp_string(), vec![candidate(OURS)], now).unwrap();
    let answer = SdpAnswer::from_sdp_string(&answer).unwrap();
    rtc.sdp_api().accept_answer(pending, answer).unwrap();
    let browser = Browser {
        rtc,
        pictures,
        got: 0,
    };
    (peer, browser)
}

impl Browser {
    /// Works until there is nothing more to do, and gives the packets for us.
    fn work(&mut self, now: Instant) -> Vec<Vec<u8>> {
        let mut packets = Vec::new();
        self.rtc.handle_input(Input::Timeout(now)).unwrap();
        loop {
            match self.rtc.poll_output().unwrap() {
                Output::Timeout(_) => return packets,
                Output::Transmit(it) => packets.push(it.contents.to_vec()),
                Output::Event(Event::ChannelData(it)) => {
                    assert_eq!(it.id, self.pictures);
                    self.got += 1;
                }
                Output::Event(_) => {}
            }
        }
    }

    fn hear(&mut self, packet: &[u8], now: Instant) -> Vec<Vec<u8>> {
        let packet = Receive {
            proto: Protocol::Udp,
            source: OURS.parse().unwrap(),
            destination: THEIRS.parse().unwrap(),
            contents: packet.try_into().unwrap(),
        };
        self.rtc.handle_input(Input::Receive(now, packet)).unwrap();
        self.work(now)
    }
}

#[test]
fn a_busy_computer_keeps_its_guests() {
    let mut now = Instant::now();
    let (mut peer, mut browser) = connect(now);
    let sent = RefCell::new(Vec::new());
    let post = |it: &Transmit| sent.borrow_mut().push(it.contents.to_vec());
    let mut most = 0;
    let count = 200;
    let mut has_begun = false;
    for _ in 0..2000 {
        now += Duration::from_millis(5);
        if peer.is_open() && !has_begun {
            has_begun = true;
            for _ in 0..count {
                peer.send(&Frame::Piece(&[7; 10_000]));
            }
        }
        // All of our packets are answered before we look again.
        let mut packets = browser.work(now);
        for packet in sent.take() {
            packets.extend(browser.hear(&packet, now));
        }
        most = most.max(packets.len());
        for data in &packets {
            let (from, to) = (THEIRS.parse().unwrap(), OURS.parse().unwrap());
            // The first ones may come before the ways are known.
            let is_ours = peer.hear(&Packet { from, to, data }, now, &post);
            assert!(is_ours || !has_begun);
        }
        peer.drive(now, &post, &mut Vec::new());
        assert!(peer.is_alive(now), "after {} pieces", browser.got);
        if browser.got == count {
            break;
        }
    }
    assert_eq!(browser.got, count);
    assert!(
        most > 30,
        "only {most} packets at once, so this shows nothing"
    );
}

/// A guest in Onyx makes the offer that a browser would make.
#[test]
fn onyx_connects_to_onyx() {
    let mut now = Instant::now();
    let (mut guest, offer) = Peer::offer(vec![candidate(THEIRS)], now).unwrap();
    let (mut host, answer) = Peer::answer(&offer, vec![candidate(OURS)], now).unwrap();
    assert!(guest.accept(&answer));
    assert!(!guest.accept(&answer), "there is only one answer");
    let (to_guest, to_host) = (RefCell::new(Vec::new()), RefCell::new(Vec::new()));
    let post_host = |it: &Transmit| to_guest.borrow_mut().push(it.contents.to_vec());
    let post_guest = |it: &Transmit| to_host.borrow_mut().push(it.contents.to_vec());
    let (ours, theirs) = (OURS.parse().unwrap(), THEIRS.parse().unwrap());
    let (mut said, mut answered) = (Vec::new(), Vec::new());
    let mut has_begun = false;
    for _ in 0..2000 {
        now += Duration::from_millis(5);
        if guest.is_open() && guest.pulse.id.is_some() && host.is_open() && !has_begun {
            has_begun = true;
            guest.send(&Frame::Words("next"));
            host.send(&Frame::Ping(7));
        }
        for data in &to_host.take() {
            let (from, to) = (theirs, ours);
            host.hear(&Packet { from, to, data }, now, &post_host);
        }
        for data in &to_guest.take() {
            let (from, to) = (ours, theirs);
            guest.hear(&Packet { from, to, data }, now, &post_guest);
        }
        host.drive(now, &post_host, &mut said);
        guest.drive(now, &post_guest, &mut answered);
        if !said.is_empty() && !answered.is_empty() {
            break;
        }
    }
    assert_eq!(said, [Frame::Words("next").write()]);
    assert_eq!(answered, [Frame::Ping(7).write()]);
    assert!(
        host.pulse.id.is_some(),
        "it measures on a channel of its own"
    );
}

/// Whoever may be in can offer anything, and whoever finds the port can send anything.
#[test]
fn a_broken_offer_or_packet_does_no_harm() {
    let mut now = Instant::now();
    let mut rtc = Rtc::builder().build(now);
    let mut change = rtc.sdp_api();
    change.add_channel(WORDS.into());
    let offer = change.apply().unwrap().0.to_sdp_string();
    let lines: Vec<_> = offer.lines().collect();
    for skipped in 0..lines.len() {
        let mut fewer = lines.clone();
        let line = fewer.remove(skipped);
        let twice = [&lines[..], &[line]].concat();
        let half = line.split_at(line.len() / 2).0;
        let mut cut = lines.clone();
        cut[skipped] = half;
        let huge = line.replace(|it: char| it.is_ascii_digit(), "99999");
        let mut large = lines.clone();
        large[skipped] = &huge;
        for offer in [fewer, twice, cut, large] {
            let _any = Peer::answer(&offer.join("\r\n"), vec![candidate(OURS)], now);
        }
    }
    let (mut peer, mut browser) = connect(now);
    let post = |_: &Transmit| {};
    let (from, to) = (THEIRS.parse().unwrap(), OURS.parse().unwrap());
    for packet in browser.work(now) {
        for at in 0..packet.len() {
            now += Duration::from_micros(10);
            let mut broken = packet.clone();
            broken[at] ^= 0xff;
            for data in [&broken[..], &packet[..at]] {
                peer.hear(&Packet { from, to, data }, now, &post);
            }
        }
    }
    for kind in 0..=255 {
        let data = &[kind; 1400];
        peer.hear(&Packet { from, to, data }, now, &post);
    }
    peer.drive(now, &post, &mut Vec::new());
}

/// They would fill the memory of the speaker.
#[test]
fn a_guest_who_takes_nothing_is_let_go() {
    let mut now = Instant::now();
    let (mut peer, mut browser) = connect(now);
    let sent = RefCell::new(Vec::new());
    let post = |it: &Transmit| sent.borrow_mut().push(it.contents.to_vec());
    while !peer.is_open() {
        now += Duration::from_millis(5);
        let mut packets = browser.work(now);
        for packet in sent.take() {
            packets.extend(browser.hear(&packet, now));
        }
        for data in &packets {
            let (from, to) = (THEIRS.parse().unwrap(), OURS.parse().unwrap());
            peer.hear(&Packet { from, to, data }, now, &post);
        }
        peer.drive(now, &post, &mut Vec::new());
    }
    let mut pieces = 0;
    while peer.is_alive(now) && pieces < 10_000 {
        peer.send(&Frame::Piece(&[7; 10_000]));
        pieces += 1;
    }
    assert!((1000..3000).contains(&pieces), "{pieces} pieces of 10 KB");
}
