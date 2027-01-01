//! [`Visit`]: one tab of an engine, used as a person would.

use std::time::{Duration, Instant};

use onyx_platform::browsing::{
    Button, Engine, Hearing, Held, Key, News, Order, Picture, TabId, Viewport,
};

use crate::TAB;

/// A browser may take long to start on a busy computer. In CI more than 12 seconds went by.
const PATIENCE: Duration = Duration::from_secs(60);

/// Lets engines say what troubles them, since a failure elsewhere leaves only the log.
pub(crate) fn listen_to_complaints() {
    env_logger::Builder::new()
        .filter_level(log::LevelFilter::Debug)
        .init();
}

/// A running engine, and how its page looks.
pub(crate) struct Visit {
    pub(crate) engine: Engine,
    pub(crate) hearing: Hearing,
    pub(crate) picture: Option<Picture>,
}

impl Visit {
    pub(crate) fn send(&self, order: Order) {
        self.engine.send(TAB, order);
    }

    pub(crate) fn key(&self, key: &Key, held: Held) {
        for down in [true, false] {
            let key = key.clone();
            self.send(Order::Key { key, down, held });
        }
    }

    pub(crate) fn press(&self, button: Button, at: (f64, f64), held: Held) {
        for down in [true, false] {
            self.send(Order::Press {
                button,
                down,
                at,
                held,
            });
        }
    }

    /// Presses a link that opens another tab.
    pub(crate) fn pick_up(&mut self, what: &str, at: (f64, f64), held: Held) -> TabId {
        self.press(Button::Left, at, held);
        let News::TabCame(came) = self.wait(what, |news| matches!(news, News::TabCame(_))) else {
            unreachable!("it was looked for")
        };
        came
    }

    pub(crate) fn title(&mut self, wanted: &str) {
        self.wait(
            wanted,
            |news| matches!(news, News::Title(title) if title == wanted),
        );
    }

    /// Waits for a picture of this size that shows the page.
    pub(crate) fn green(&mut self, size: (u32, u32)) {
        let is_it = |picture: &Picture| {
            let corner = picture.pixels.len() - 4;
            let close =
                |index: usize, wanted: u8| picture.pixels[corner + index].abs_diff(wanted) < 6;
            (picture.width, picture.height) == size
                && close(0, 30)
                && close(1, 200)
                && close(2, 10)
                && picture.pixels[corner + 3] == 255
        };
        if self.picture.as_ref().is_none_or(|picture| !is_it(picture)) {
            self.wait(
                "a picture",
                |news| matches!(news, News::Drawn(picture) if is_it(picture)),
            );
        }
    }

    pub(crate) fn wait(&mut self, what: &str, is_it: impl Fn(&News) -> bool) -> News {
        self.wait_in(TAB, what, is_it)
    }

    pub(crate) fn wait_in(&mut self, of: TabId, what: &str, is_it: impl Fn(&News) -> bool) -> News {
        let (begun, mut heard) = (Instant::now(), Vec::new());
        while begun.elapsed() < PATIENCE {
            let Ok((tab, news)) = self.hearing.try_recv() else {
                assert!(
                    !self.hearing.is_closed(),
                    "it ended before {what}: {heard:?}"
                );
                std::thread::sleep(Duration::from_millis(2));
                continue;
            };
            let found = tab == of && is_it(&news);
            if let News::Drawn(picture) = &news {
                self.picture = Some(picture.clone());
            }
            if found {
                return news;
            }
            heard.push((tab, news));
        }
        panic!("no {what}, but {heard:?}");
    }
}

pub(crate) fn view((width, height): (u32, u32), scale: f64) -> Viewport {
    Viewport {
        width,
        height,
        scale,
        rate: 60.0,
    }
}
