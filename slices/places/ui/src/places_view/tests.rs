//! Tests of the sidebar with simulated keys.

use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext, WindowOptions};
use onyx_core::{StandardFolder, Volume, VolumeKind};
use onyx_ui::main_key;

use super::*;

/// An absolute path on every system.
fn path(name: &str) -> AbsPath {
    AbsPath::parse(std::env::temp_dir().join(name)).unwrap()
}

/// Home, Music and a drive, with a folder inside Music on screen.
async fn open(
    cx: &mut TestAppContext,
) -> (
    AnyWindowHandle,
    Entity<PlacesView>,
    async_channel::Receiver<PlaceEvent>,
) {
    let opening = cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        crate::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            let view = cx.new(|cx| PlacesView::new(path("home/Music/live"), cx));
            window.focus(&view.focus_handle(cx), cx);
            view
        })
    });
    let (window, view) = opening.await.unwrap();
    let (sender, events) = async_channel::unbounded();
    cx.update(|cx| {
        view.update(cx, |view, cx| view.show(places(&["Backup"]), cx));
        cx.subscribe(&view, move |_, event: &PlaceEvent, _| {
            sender.try_send(event.clone()).unwrap();
        })
        .detach();
    });
    (window, view, events)
}

fn places(drives: &[&str]) -> Places {
    Places {
        folders: vec![
            (StandardFolder::Home, path("home")),
            (StandardFolder::Music, path("home/Music")),
        ],
        volumes: drives
            .iter()
            .map(|name| Volume {
                name: (*name).into(),
                folder: path(name),
                kind: VolumeKind::Internal,
                capacity: None,
            })
            .collect(),
    }
}

#[gpui_kit::test]
async fn keys_start_at_the_current_place_and_stop_at_the_ends(cx: &mut TestAppContext) {
    let (window, view, events) = open(cx).await;
    for (keys, place) in [
        ("space", "home/Music"),
        ("up up up enter", "home"),
        ("end down enter", "Backup"),
    ] {
        cx.simulate_keystrokes(window, keys);
        let chosen = events.try_recv().unwrap();
        assert_eq!(chosen, PlaceEvent::Chosen(path(place)), "{keys}");
    }

    // An unplugged drive leaves the cursor on the current place.
    cx.update(|cx| view.update(cx, |view, cx| view.show(places(&[]), cx)));
    cx.simulate_keystrokes(window, main_key!("enter"));
    let wanted = PlaceEvent::NewTabWanted(path("home/Music"));
    assert_eq!(events.try_recv().unwrap(), wanted);
    cx.simulate_keystrokes(window, "escape");
    assert_eq!(events.try_recv().unwrap(), PlaceEvent::Left);
}
