//! Tests of the sidebar with simulated keys.

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Entity, Modifiers, MouseButton, TestAppContext,
    VisualTestContext, WindowOptions, point, px,
};
use onyx_core::{Release, StandardFolder, Volume, VolumeKind};
use onyx_ui::main_key;

use super::*;

mod drives;
use drives::Pretended;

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
            let view = cx.new(|cx| {
                PlacesView::new(
                    path("home/Music/live"),
                    pins(&[]),
                    true,
                    Arc::new(Pretended),
                    cx,
                )
            });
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

fn pins(names: &[&str]) -> Pins {
    let mut pins = Pins::default();
    for name in names {
        pins.toggle(&path(name));
    }
    pins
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
                release: Release::Never,
            })
            .collect(),
        dormant: Vec::new(),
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

#[gpui_kit::test]
async fn pinned_folders_are_moved_and_removed_with_keys(cx: &mut TestAppContext) {
    let (window, view, events) = open(cx).await;
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            for name in ["a", "b", "c"] {
                view.toggle_pin(&path(name), cx);
            }
        });
    });
    while events.try_recv().is_ok() {}
    // Home, Music and the trash are above them.
    cx.simulate_keystrokes(window, "home down down enter down down alt-up");
    assert_eq!(events.try_recv().unwrap(), PlaceEvent::TrashWanted);
    let changed = PlaceEvent::PinsChanged(pins(&["b", "a", "c"]));
    assert_eq!(events.try_recv().unwrap(), changed);
    // The cursor went along, and stays there when the folder goes.
    cx.simulate_keystrokes(window, "delete enter");
    let changed = PlaceEvent::PinsChanged(pins(&["a", "c"]));
    assert_eq!(events.try_recv().unwrap(), changed);
    assert_eq!(events.try_recv().unwrap(), PlaceEvent::Chosen(path("a")));
    // Only pins can be removed.
    cx.simulate_keystrokes(window, "home delete alt-down");
    assert!(events.try_recv().is_err());
}

#[gpui_kit::test]
async fn pinned_folders_are_dragged_into_another_order(cx: &mut TestAppContext) {
    let (window, view, events) = open(cx).await;
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            for name in ["a", "b", "c"] {
                view.toggle_pin(&path(name), cx);
            }
        });
    });
    while events.try_recv().is_ok() {}
    let mut screen = VisualTestContext::from_window(window, cx);
    screen.run_until_parked();
    let place = |label: &str, screen: &mut VisualTestContext| {
        screen.update(|window, _| window.find_by_label(label).bounds().center())
    };
    let (from, to) = (place("a", &mut screen), place("c", &mut screen));
    let held = Some(MouseButton::Left);
    screen.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    screen.simulate_mouse_move(from + point(px(0.0), px(6.0)), held, Modifiers::default());
    screen.simulate_mouse_move(to, held, Modifiers::default());
    screen.simulate_mouse_move(to, held, Modifiers::default());
    screen.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    screen.run_until_parked();
    let now = screen.update(|_, cx| view.read(cx).pins().clone());
    assert_eq!(now, pins(&["b", "c", "a"]));
    // Dropping it was no click.
    let mut events = std::iter::from_fn(|| events.try_recv().ok());
    assert!(events.all(|event| matches!(event, PlaceEvent::PinsChanged(_))));
}
