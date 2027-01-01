//! Lets each engine that is installed show a page, and uses that page as a person would.
//!
//! An engine that is missing is left out, and the output says so. It needs no window and
//! no network, and writes only into a temporary folder.

#![allow(
    clippy::disallowed_methods,
    clippy::panic,
    clippy::print_stdout,
    clippy::unwrap_used,
    clippy::wildcard_enum_match_arm,
    reason = "a program for tests, which writes only into a temporary folder"
)]

mod page;
mod visit;

use std::path::Path;
use std::time::{Duration, Instant};

use onyx_core::AbsPath;
use onyx_platform::browsing::{
    Answer, Button, Engine, Hearing, Held, Key, Kind, News, Order, Pointing, Saved, Session, Site,
    Start, TabId, Target, chromium, installed, webkit,
};

use page::{LOOK, PAGE, SCRIPT, THIEF, serve};
use visit::{Visit, listen_to_complaints, view};

const TAB: TabId = TabId(1);
const SIZE: (u32, u32) = (600, 400);
const CONTROL: Held = Held {
    control: true,
    shift: false,
    alt: false,
    meta: false,
};

fn main() {
    if webkit::is_helper() {
        return webkit::serve();
    }
    listen_to_complaints();
    let name = std::env::args().nth(1).filter(|it| !it.starts_with('-'));
    let wanted = |engine: &str| name.as_deref().is_none_or(|name| engine.contains(name));
    if wanted("webkit") {
        if webkit::is_installed() {
            check("webkit", webkit::start);
        } else {
            println!("webkit: left out, it is not installed");
        }
    }
    if wanted("chromium") {
        // Another one can be named, as the one that Onyx offers to download.
        let named = std::env::args_os().nth(2).map(std::path::PathBuf::from);
        let program = named.or_else(|| installed().first().and_then(|browser| browser.find()));
        match program {
            Some(program) => check("chromium", |it| chromium::start(&program, it)),
            None => println!("chromium: left out, none is installed"),
        }
    }
}

fn check<E: std::fmt::Debug>(
    name: &str,
    start: impl FnOnce(&Start) -> Result<(Engine, Hearing), E>,
) {
    let begun = Instant::now();
    let place = tempfile::tempdir().unwrap();
    let folder = |name: &str| {
        let folder = place.path().join(name);
        std::fs::create_dir(&folder).unwrap();
        AbsPath::parse(folder).unwrap()
    };
    let site = folder("site");
    std::fs::create_dir(site.as_path().join("css")).unwrap();
    for (name, text) in [
        ("index.html", PAGE),
        ("css/look.css", LOOK),
        ("main.js", SCRIPT),
        ("data.json", r#"{"a": 7}"#),
        ("more.html", "<title>more</title>"),
        (".env", "secret"),
    ] {
        std::fs::write(site.as_path().join(name), text).unwrap();
    }
    let downloads = folder("downloads");
    std::fs::write(downloads.as_path().join("data.json"), "mine").unwrap();
    let (engine, hearing) = start(&Start {
        data: folder("data"),
        cache: folder("cache"),
        downloads: downloads.clone(),
    })
    .unwrap();
    let mut visit = Visit {
        engine,
        hearing,
        picture: None,
    };
    visit.run(site.as_path(), downloads.as_path());
    drop(visit);
    println!("{name}: good, in {:.1} s", begun.elapsed().as_secs_f32());
}

impl Visit {
    fn run(&mut self, site: &Path, downloads: &Path) {
        let page = Site::in_folder(&site.join("index.html"), site).unwrap();
        self.draws(&page);
        self.takes_keys();
        let address = self.asks_the_user();
        self.saves(downloads);
        self.scrolls();
        self.opens_tabs();
        self.goes_and_returns();
        self.survives_haste(&page);
        self.keeps_files_from(&address);
        self.says_what_fails(&page);
    }

    fn draws(&mut self, page: &Site) {
        self.send(Order::Open {
            session: Session::Passing,
            view: view(SIZE, 1.0),
            dark: true,
        });
        self.send(Order::Visit(Target::Page(page.clone())));
        // Styles, a module from the root, and data arrive, and the secret does not.
        self.title("ready 7 false true true");
        self.green(SIZE);

        // A larger screen with smaller pixels.
        self.send(Order::Look(view((500, 300), 2.0)));
        self.green((1000, 600));
        // Places are still those of the page.
        let (at, held) = ((205.0, 145.0), Held::default());
        self.send(Order::Move { at, held });
        self.wait("the hand over a link", |news| {
            matches!(news, News::Pointing(Pointing::Pointer))
        });
        self.send(Order::Look(view(SIZE, 1.0)));
        self.green(SIZE);
    }

    fn takes_keys(&mut self) {
        self.press(Button::Left, (50.0, 25.0), Held::default());
        // Nobody writes faster than the field gets the keys.
        std::thread::sleep(Duration::from_millis(200));
        for letter in "aé".chars() {
            self.key(&Key::Writes(letter), Held::default());
        }
        self.title("typed aé");
        self.key(&Key::Writes('a'), CONTROL);
        self.key(&Key::Writes('c'), CONTROL);
        self.wait(
            "copied",
            |news| matches!(news, News::Copied(text) if text == "aé"),
        );
        self.send(Order::Clipboard("new".into()));
        self.key(&Key::Writes('v'), CONTROL);
        self.title("typed new");
    }

    /// Returns where its link leads.
    fn asks_the_user(&mut self) -> String {
        self.press(Button::Left, (50.0, 65.0), Held::default());
        self.wait("a list", |news| {
            matches!(news, News::Menu { items, at, .. } if items.len() == 3 && items[0].chosen && at.1 > 60.0)
        });
        self.send(Order::Pick(Some(2)));
        self.title("picked three");

        self.press(Button::Left, (50.0, 105.0), Held::default());
        self.wait("a question", |news| {
            matches!(news, News::Question { kind: Kind::Prompt, text, usual } if text == "who?" && usual == "me")
        });
        self.send(Order::Answer(Answer::Yes("you".into())));
        self.title("answer you");

        self.press(Button::Right, (50.0, 145.0), Held::default());
        let menu = self.wait("a menu for a link", |news| {
            matches!(news, News::ContextMenu { link: Some(_), file: Some(file) } if file.ends_with("more.html"))
        });
        let News::ContextMenu {
            link: Some(address),
            ..
        } = menu
        else {
            unreachable!("it was looked for")
        };
        address
    }

    fn saves(&mut self, downloads: &Path) {
        // Never in place of what is there.
        self.press(Button::Left, (50.0, 225.0), Held::default());
        self.wait("a file", |news| match news {
            News::Saved(Saved::Done(file)) => *file == downloads.join("data (2).json"),
            News::Saved(Saved::Unnamed { at, name }) => name == "data.json" && at.is_file(),
            _ => false,
        });
        let mine = std::fs::read_to_string(downloads.join("data.json")).unwrap();
        assert_eq!(mine, "mine");
    }

    fn scrolls(&mut self) {
        self.send(Order::Scroll {
            by: (0.0, -100.0),
            at: (300.0, 300.0),
            held: Held::default(),
        });
        self.title("scrolled 100");
        self.send(Order::Scroll {
            by: (0.0, 100.0),
            at: (300.0, 300.0),
            held: Held::default(),
        });
        self.title("scrolled 0");
    }

    fn opens_tabs(&mut self) {
        let came = self.pick_up("another tab", (50.0, 185.0), Held::default());
        self.wait_in(
            came,
            "its title",
            |news| matches!(news, News::Title(title) if title == "more"),
        );
        self.engine.send(came, Order::Close);
        let came = self.pick_up("a tab by Ctrl", (50.0, 145.0), CONTROL);
        self.wait_in(
            came,
            "its title",
            |news| matches!(news, News::Title(title) if title == "more"),
        );
        self.engine.send(came, Order::Close);
    }

    fn goes_and_returns(&mut self) {
        self.press(Button::Left, (50.0, 145.0), Held::default());
        self.arrives("more.html", (true, false));
        self.send(Order::Back);
        self.arrives("index.html", (false, true));
        self.send(Order::Reload);
        self.title("ready 7 false true true");
    }

    /// Waits for a page, and for the ways back and forward from it.
    fn arrives(&mut self, name: &str, ways: (bool, bool)) {
        self.wait(name, |news| match news {
            News::At(Target::Page(site)) => site.file().is_some_and(|it| it.ends_with(name)),
            _ => false,
        });
        self.wait("the ways from there", |news| {
            matches!(news, News::Loading { back, forward, busy: false } if (*back, *forward) == ways)
        });
    }

    fn survives_haste(&mut self, page: &Site) {
        // Some people close tabs before there is anything in them.
        for number in 0..8 {
            let tab = TabId(100 + number);
            let order = Order::Open {
                session: Session::Passing,
                view: view(SIZE, 1.0),
                dark: true,
            };
            self.engine.send(tab, order);
            let order = Order::Visit(Target::Page(page.clone()));
            self.engine.send(tab, order);
            std::thread::sleep(Duration::from_millis(40 * number));
            self.engine.send(tab, Order::Close);
        }
        self.send(Order::Reload);
        self.title("ready 7 false true true");
    }

    fn keeps_files_from(&mut self, address: &str) {
        // Websites get nothing of it, even one that knows the address, and cannot lead there.
        let website = serve(THIEF.replace("ADDRESS", address));
        self.send(Order::Visit(Target::Web(website)));
        self.title("nothing");
        self.press(Button::Left, (50.0, 25.0), Held::default());
        // One engine says so, and the other only stays where it is.
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_millis(700) {
            if let Ok((_, News::At(at))) = self.hearing.try_recv() {
                assert!(matches!(at, Target::Web(_)), "{at:?}");
            }
        }
    }

    fn says_what_fails(&mut self, page: &Site) {
        // The error page of Chromium comes late, and may not take the place of the next one.
        for _ in 0..10 {
            self.send(Order::Visit(Target::Web("http://127.0.0.1:1/".into())));
            self.wait("a failure", |news| matches!(news, News::Failed { .. }));
            self.send(Order::Visit(Target::Page(page.clone())));
            self.title("ready 7 false true true");
        }
    }
}
