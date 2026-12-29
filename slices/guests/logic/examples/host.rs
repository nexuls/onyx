//! A host without a window, to try out the meeting point and the page. Its slides are the
//! pictures of a folder, and it lets everybody in.
//!
//! ```sh
//! cargo run -p onyx-guests --example host -- http://localhost:8787 <folder with pictures>
//! ```
//!
//! Whoever asks for control gets it. Lines typed here do what the speaker would do: `next`,
//! `take` (control away), `close` (the door), `end`.

use std::collections::BTreeSet;
use std::error::Error;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use onyx_guests::talk::{Detail, FromHost, Note, Scene, View};
use onyx_guests::{Address, Door, Drawn, Heard, Host, HostName, Order, Wire, new_code, new_pass};

/// What wakes the host.
enum Event {
    Heard(Heard),
    Typed(String),
    Tick,
}

fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();
    let mut args = std::env::args().skip(1);
    let address = Address::parse(&args.next().ok_or("the address of the meeting point")?)?;
    let folder = args.next().ok_or("a folder with pictures")?;
    let direct = match args.next().as_deref() {
        Some("never-direct") => onyx_guests::Direct::Never,
        Some(_) | None => onyx_guests::Direct::Allowed,
    };
    let files = std::fs::read_dir(folder)?.map(|it| it.map(|it| it.path()));
    let files: BTreeSet<PathBuf> = files.collect::<Result<_, _>>()?;
    let count = u32::try_from(files.len())?;

    let code = new_code();
    println!("{code}\n{}", address.link(&code));
    let (wire, heard) = Wire::start(address, code, direct)?;
    wire.begin(1, files.len());
    for (slide, file) in (0..).zip(&files) {
        let note = Note::from(format!("What to say about slide {}.\n\nSlowly.", slide + 1));
        wire.describe(slide, (1600.0, 900.0), Some(note));
        wire.picture(1, slide, Detail::Full, std::fs::read(file)?);
    }

    let mut slide = 0;
    let view = |slide, scene| View::new(1, slide, count, scene);
    let first = view(0, Scene::Slide).ok_or("no pictures")?;
    let mut host = Host::new(first, HostName::default().into(), Instant::now());
    let events = events(heard);
    for event in events {
        let now = Instant::now();
        let mut orders = match event {
            Event::Heard(Heard::Said(line, words)) => {
                println!("{line:?}: {words:?}");
                host.hear(line, words, now)
            }
            Event::Heard(Heard::Lost(line)) => {
                println!("{line:?} is lost");
                host.lost(line, now)
            }
            Event::Heard(
                other @ (Heard::Met | Heard::Away(_) | Heard::Direct(_) | Heard::Measured(..)),
            ) => {
                println!("{other:?}");
                Vec::new()
            }
            Event::Typed(line) => match line.trim() {
                "next" => {
                    host.moving();
                    slide = (slide + 1).min(count - 1);
                    wire.show(usize::try_from(slide)?);
                    let next = view(slide, Scene::Slide).ok_or("no slide")?;
                    host.shown(next, Drawn::Yes, now)
                }
                "take" => host.hand_control(None, now),
                "close" => {
                    host.set_door(Door::Closed);
                    Vec::new()
                }
                "end" => {
                    run(&wire, host.end());
                    wire.finish();
                    return Ok(());
                }
                _ => Vec::new(),
            },
            Event::Tick => host.tick(now),
        };
        let people: Vec<_> = host
            .people()
            .iter()
            .map(|it| (it.id(), it.is_in(), it.asks()))
            .collect();
        for (id, is_in, asks) in people {
            if !is_in {
                orders.extend(host.admit(id, new_pass(), now));
            } else if asks {
                orders.extend(host.hand_control(Some(id), now));
            }
        }
        while let Some(view) = run(&wire, std::mem::take(&mut orders)) {
            slide = view.slide();
            wire.show(usize::try_from(slide)?);
            orders = host.shown(view, Drawn::Yes, Instant::now());
        }
    }
    Ok(())
}

/// Passes the orders on, and gives what is to be shown.
fn run(wire: &Wire, orders: Vec<Order>) -> Option<View> {
    let mut show = None;
    for order in orders {
        match order {
            Order::Tell(line, words) => {
                if let FromHost::Answer { outcome, .. } = &words {
                    println!("  {outcome:?}");
                }
                wire.tell(line, words);
            }
            Order::Close(line) => wire.close(line),
            Order::Show(view) => show = Some(view),
            // Nothing is drawn here.
            Order::Touch(_) | Order::Rest => {}
        }
    }
    show
}

fn events(heard: async_channel::Receiver<Heard>) -> std::sync::mpsc::Receiver<Event> {
    let (tell, events) = std::sync::mpsc::channel();
    let (typed, ticks) = (tell.clone(), tell.clone());
    std::thread::spawn(move || {
        while let Ok(it) = heard.recv_blocking() {
            let _ = tell.send(Event::Heard(it));
        }
    });
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let _ = typed.send(Event::Typed(line));
        }
    });
    std::thread::spawn(move || {
        while ticks.send(Event::Tick).is_ok() {
            std::thread::sleep(Duration::from_secs(1));
        }
    });
    events
}
