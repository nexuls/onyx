//! Tests of the dialog with simulated keys, on made-up apps.

use std::time::{Duration, Instant};

use gpui_kit::{AnyWindowHandle, TestAppContext, WindowOptions};
use onyx_apps::{AppError, NoApps, Offer};

use super::*;

struct Pretended;

impl AppService for Pretended {
    fn offer(&self, _: &NonEmpty<AbsPath>) -> Result<Offer, AppError> {
        Ok(Offer {
            kind: None,
            usual: Some(app("Notes")),
            fitting: vec![app("Editor")],
            others: vec![app("Paint"), app("Player")],
        })
    }

    fn open(&self, _: &Installed, _: &NonEmpty<AbsPath>) -> Result<(), AppError> {
        unreachable!("the dialog opens nothing by itself")
    }

    fn choices(&self) -> Result<AbsPath, AppError> {
        Err(AppError::NotOffered)
    }
}

fn app(title: &str) -> Installed {
    Installed {
        id: title.into(),
        title: title.into(),
        icon: None,
    }
}

type Events = async_channel::Receiver<AppsEvent>;

async fn open(
    service: Arc<dyn AppService>,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<AppsView>, Events) {
    // The apps are listed by a thread.
    cx.executor().allow_parking();
    let opening = cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        crate::init("FileList", cx);
        gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            let view = cx.new(|cx| AppsView::new(service, files(), Purpose::Open, window, cx));
            view.update(cx, |view, cx| view.focus(window, cx));
            view
        })
    });
    let (window, view) = opening.await.unwrap();
    let (sender, events) = async_channel::unbounded();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &AppsEvent, _| {
            sender.try_send(event.clone()).unwrap();
        })
        .detach();
    });
    let start = Instant::now();
    while !cx.update(|cx| view.read(cx).is_ready()) {
        cx.run_until_parked();
        assert!(start.elapsed() < Duration::from_secs(10), "no answer");
        std::thread::sleep(Duration::from_millis(2));
    }
    (window, view, events)
}

fn files() -> NonEmpty<AbsPath> {
    let file = if cfg!(windows) { r"C:\a.txt" } else { "/a.txt" };
    NonEmpty::one(AbsPath::parse(file).unwrap())
}

fn chosen(title: &str) -> AppsEvent {
    AppsEvent::Chosen {
        purpose: Purpose::Open,
        app: app(title),
        files: files(),
    }
}

#[gpui_kit::test]
async fn keys_find_and_choose_an_app(cx: &mut TestAppContext) {
    let (window, view, events) = open(Arc::new(Pretended), cx).await;
    assert_eq!(cx.update(|cx| view.read(cx).title()), "Open “a.txt” with");
    cx.simulate_keystrokes(window, "down enter");
    assert_eq!(events.try_recv(), Ok(chosen("Editor")));
    cx.simulate_input(window, "p");
    cx.simulate_keystrokes(window, "down enter");
    assert_eq!(events.try_recv(), Ok(chosen("Player")));
    // There is nothing to open with, and nothing happens.
    cx.simulate_input(window, "xyz");
    cx.simulate_keystrokes(window, "enter");
    assert!(events.try_recv().is_err());
    cx.simulate_keystrokes(window, "escape");
    assert_eq!(events.try_recv(), Ok(AppsEvent::Closed));
}

#[gpui_kit::test]
async fn it_says_when_apps_cannot_be_listed(cx: &mut TestAppContext) {
    let (window, view, events) = open(Arc::new(NoApps), cx).await;
    let reason = cx.update(|cx| match &view.read(cx).apps {
        Apps::Unknown(reason) => reason.clone(),
        Apps::Asked | Apps::There(_) => SharedString::default(),
    });
    assert_eq!(reason, "Onyx cannot list the apps of this system yet.");
    cx.simulate_keystrokes(window, "enter escape");
    assert_eq!(events.try_recv(), Ok(AppsEvent::Closed));
}
