//! Tests with a simulated hand. The picture is made up, since nobody can read files here.

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AnyWindowHandle, Modifiers, MouseButton, ScrollDelta, ScrollEvent, TestAppContext,
    VisualTestContext, WindowOptions, point, px,
};
use onyx_preview::Picture;

use super::*;

/// A photo of 4000 × 3000 pixels, of which only a few were read.
fn decoded() -> Decoded {
    let size = |width, height| Size { width, height };
    Decoded {
        picture: Picture::new(size(400, 300), vec![9; 400 * 300 * 4]).unwrap(),
        original: size(4000, 3000),
    }
}

async fn open(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<PictureView>) {
    let opening = cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
            let source = Source {
                path: AbsPath::parse(std::env::temp_dir().join("photo")).unwrap(),
                pictures: cx.new(|_| ThumbnailModel::default()),
            };
            PictureView::new(source, decoded(), How::default(), cx).unwrap()
        })
    });
    opening.await.unwrap()
}

fn scale(view: &Entity<PictureView>, cx: &TestAppContext) -> f32 {
    view.read_with(cx, |view, _| view.sight.scale(&view.frame()))
}

#[gpui_kit::test]
async fn the_wheel_the_hand_and_two_clicks_move_a_picture(cx: &mut TestAppContext) {
    let (window, view) = open(cx).await;
    let mut hand = VisualTestContext::from_window(window, cx);
    let middle = hand.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.find_by_label("Picture").bounds().center()
    });
    let whole = scale(&view, &hand);
    assert!(whole > 0.0 && whole < 1.0);

    hand.simulate_event(ScrollEvent {
        position: middle,
        delta: ScrollDelta::Lines(point(0.0, 3.0)),
        ..ScrollEvent::default()
    });
    let closer = scale(&view, &hand);
    assert!(closer > whole * 1.2);

    // The hand pulls it to the side, also outside of the picture.
    let place = |cx: &TestAppContext| view.read_with(cx, |view, _| view.place().origin);
    let before = place(&hand);
    hand.update(|window, cx| window.draw(cx).clear(cx));
    hand.simulate_mouse_down(middle, MouseButton::Left, Modifiers::default());
    hand.update(|window, cx| window.draw(cx).clear(cx));
    let there = middle + point(px(20.0), px(0.0));
    hand.simulate_mouse_move(there, MouseButton::Left, Modifiers::default());
    hand.simulate_mouse_up(there, MouseButton::Left, Modifiers::default());
    assert_eq!(place(&hand) - before, point(px(20.0), px(0.0)));

    for wanted in [whole, 1.0] {
        hand.simulate_event(gpui_kit::MouseDownEvent {
            position: middle,
            button: MouseButton::Left,
            click_count: 2,
            ..gpui_kit::MouseDownEvent::default()
        });
        assert!((scale(&view, &hand) - wanted).abs() < 0.001);
    }
}

#[gpui_kit::test]
async fn sharper_pixels_are_wanted_only_when_they_are_needed(cx: &mut TestAppContext) {
    let (window, view) = open(cx).await;
    cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
        .unwrap();
    let wanted = |cx: &mut TestAppContext, scale: f32| {
        view.update(cx, |view, cx| {
            view.look(cx, |sight, frame| sight.zoom_to(scale, (0.0, 0.0), frame));
            view.wanted().map(Side::get)
        })
    };
    assert_eq!(wanted(cx, 0.75), Some(3750), "with some to spare");
    assert_eq!(wanted(cx, 8.0), Some(4000), "there are no more");
    view.update(cx, |view, _| view.read = 4000);
    assert_eq!(wanted(cx, 8.0), None);
}

#[gpui_kit::test]
async fn a_picture_is_turned_as_often_as_the_user_asks(cx: &mut TestAppContext) {
    let (window, view) = open(cx).await;
    cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
        .unwrap();
    let size = |cx: &TestAppContext| view.read_with(cx, |view, _| view.original);
    view.update(cx, |view, cx| {
        view.show_real_size(cx);
        view.turn(Turn::to_the_right, cx);
    });
    cx.run_until_parked();
    assert_eq!((size(cx).width, size(cx).height), (3000, 4000));
    view.read_with(cx, |view, _| assert!(view.sight.is_whole()));
    // Faster than the pixels follow.
    view.update(cx, |view, cx| {
        for _ in 0..4 {
            view.turn(Turn::to_the_left, cx);
        }
        view.turn(Turn::to_the_left, cx);
    });
    cx.run_until_parked();
    assert_eq!(size(cx).width, 4000);
    view.read_with(cx, |view, _| assert_eq!(view.turned, Turn::None));
}
