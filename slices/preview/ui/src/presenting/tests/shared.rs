//! What somebody in another place gets to know of a talk, and when.

use std::cell::RefCell;
use std::rc::Rc;

use onyx_preview::Shade;

use super::*;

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
    /// Everything until the audience sees something.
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
                return self.news.take();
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
    assert_eq!(listener.news.borrow().as_slice(), [TalkNews::Leaves]);
    assert_eq!(
        listener.until_seen(&hall),
        [TalkNews::Leaves, seen(7, None)]
    );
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
