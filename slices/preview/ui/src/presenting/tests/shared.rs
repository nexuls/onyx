//! What somebody in another place gets to know of a talk, and when.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::Subscription;
use onyx_preview::Shade;

use super::*;

mod drawing;

struct Listener {
    news: Rc<RefCell<Vec<TalkNews>>>,
    _both: (Entity<()>, Subscription),
}

fn listen(hall: &mut Hall) -> (TalkHandle, Listener) {
    let handle = TalkHandle::new(hall.talk.clone());
    let news = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&news);
    let both = hall.look.hand.update(|_, cx| {
        let mut subscription = None;
        let entity = cx.new(|cx| {
            let on = handle.on_news(cx, move |(), it, _| heard.borrow_mut().push(it));
            subscription = Some(on);
        });
        (entity, subscription.unwrap())
    });
    (handle, Listener { news, _both: both })
}

fn seen(slide: usize, empty: Option<Shade>) -> TalkNews {
    let (stand, is_drawn) = (Stand { slide, empty }, true);
    TalkNews::Seen { stand, is_drawn }
}

impl Listener {
    /// What was told of slides. That the lasers are gone with a slide is told as well.
    fn steps(&self) -> Vec<TalkNews> {
        let mut news = self.news.take();
        news.retain(|it| *it != TalkNews::Drawn);
        news
    }

    /// Every step until the audience sees something.
    #[track_caller]
    fn until_seen(&self, hall: &Hall) -> Vec<TalkNews> {
        for _ in 0..1000 {
            // Less than the talk waits for a window that draws nothing.
            hall.look
                .hand
                .executor()
                .advance_clock(Duration::from_millis(1));
            hall.draw(Part::Audience);
            hall.hand(Part::Audience)
                .update(gpui_kit::Window::simulate_next_frame);
            let is_seen = |it: &TalkNews| matches!(it, TalkNews::Seen { .. });
            if self.news.borrow().iter().any(is_seen) {
                return self.steps();
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("nothing was seen");
    }
}

#[gpui_kit::test]
async fn others_hear_of_a_slide_when_the_audience_sees_it(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    let (handle, listener) = listen(&mut hall);
    if !hall.read(Presentation::is_seen) {
        listener.until_seen(&hall);
    }
    listener.news.take();
    let go = |hall: &mut Hall, slide, empty| {
        hall.look
            .hand
            .update(|_, cx| handle.go(Stand { slide, empty }, cx));
    };

    go(&mut hall, 7, None);
    assert_eq!(listener.steps(), [TalkNews::Leaves]);
    assert_eq!(listener.until_seen(&hall), [seen(7, None)]);
    assert_eq!(hall.slide(), 7);

    // An empty screen in front of another slide is one step, and that slide is never told.
    let black = Some(Shade::Black);
    go(&mut hall, 2, black);
    assert_eq!(
        listener.until_seen(&hall),
        [TalkNews::Leaves, seen(2, black)]
    );

    // Whoever asks for what is there already gets an answer as well.
    go(&mut hall, 2, black);
    assert_eq!(listener.until_seen(&hall), [seen(2, black)]);

    // It is the same when the speaker does it.
    hall.keys(Part::Speaker, "b");
    assert_eq!(
        listener.until_seen(&hall),
        [TalkNews::Leaves, seen(2, None)]
    );
    // How they look for a slide is not told.
    hall.keys(Part::Speaker, "g");
    hall.draw(Part::Audience);
    hall.hand(Part::Audience)
        .update(gpui_kit::Window::simulate_next_frame);
    assert_eq!(listener.news.take(), []);
}

/// The windows of tests get no second frame by themselves, like one on another workspace.
#[gpui_kit::test]
async fn nobody_waits_for_a_window_that_is_out_of_sight(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    let (handle, listener) = listen(&mut hall);
    let hand = hall.look.hand.clone();
    let pass = |milliseconds| {
        hand.executor()
            .advance_clock(Duration::from_millis(milliseconds));
        hand.run_until_parked();
    };
    let mut go = |slide, empty| {
        pass(3000);
        listener.news.take();
        let stand = Stand { slide, empty };
        hall.look.hand.update(|_, cx| handle.go(stand, cx));
    };
    let black = Some(Shade::Black);
    go(2, black);
    pass(90);
    assert_eq!(listener.steps(), [TalkNews::Leaves]);
    // The picture of a slide beside it may come just now. The window is drawn once more
    // then, and gets its time again.
    let waited = (0..500).find(|_| {
        std::thread::sleep(Duration::from_millis(1));
        pass(1);
        listener.news.borrow().contains(&seen(2, black))
    });
    assert!(waited.is_some(), "it waits for a window that nobody sees");

    // A picture has to be made first, and nobody waits longer than for that.
    go(7, None);
    let is_seen = || listener.news.borrow().contains(&seen(7, None));
    let waited = (0..1000).find(|_| {
        // Slower than the clock of the talk, so that a busy computer gets it done.
        std::thread::sleep(Duration::from_millis(5));
        pass(1);
        is_seen()
    });
    assert!(waited.is_some_and(|it| it >= 90), "{waited:?}");
}
