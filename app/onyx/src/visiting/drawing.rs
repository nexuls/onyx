//! What is drawn in the talk of somebody else, and what the hand of the guest does there
//! (TLK-09).

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui_kit::Context;
use onyx_guests::talk;
use onyx_preview::Mark;
use onyx_preview_ui::Touch;

use super::VisitView;
use crate::talk_ink::{sent_touch, told_lasers, told_mark};

/// What is shown of each slide, beside what was told. A mark that stays as it was is the same
/// one in memory, and is not painted anew.
#[derive(Default)]
pub(super) struct Drawing {
    slides: BTreeMap<u32, Vec<Shown>>,
    /// The speaker's Onyx has told of drawings, so tools make sense.
    has_begun: bool,
}

type Shown = (Arc<talk::Mark>, Arc<Mark>);

impl Drawing {
    /// Follows what was told of a slide. `None` if that is what is shown already.
    fn follow(&mut self, slide: u32, told: &[Arc<talk::Mark>]) -> Option<Vec<Arc<Mark>>> {
        let shown = self.slides.entry(slide).or_default();
        let is_same = |(old, new): (&Shown, &Arc<talk::Mark>)| Arc::ptr_eq(&old.0, new);
        if shown.len() == told.len() && shown.iter().zip(told).all(is_same) {
            return None;
        }
        let mut before = std::mem::take(shown).into_iter();
        *shown = told
            .iter()
            .map(|mark| {
                let old = before.find(|(old, _)| Arc::ptr_eq(old, mark));
                old.unwrap_or_else(|| (Arc::clone(mark), Arc::new(told_mark(mark))))
            })
            .collect();
        Some(shown.iter().map(|(_, mark)| Arc::clone(mark)).collect())
    }
}

impl VisitView {
    /// Something is drawn, or a laser has moved.
    pub(super) fn show_drawings(&mut self, cx: &mut Context<Self>) {
        let (Some((talk, _)), Some(board)) = (&self.talk, self.visiting.read(cx).board()) else {
            return;
        };
        let mut news = Vec::new();
        for (slide, marks) in board.slides() {
            news.extend(self.drawing.follow(slide, marks).map(|it| (slide, it)));
        }
        // After a pause without a connection, the board has begun again.
        let slides: Vec<_> = self.drawing.slides.keys().copied().collect();
        for slide in slides {
            if board.on(slide).is_empty() {
                news.extend(self.drawing.follow(slide, &[]).map(|it| (slide, it)));
            }
        }
        let lasers = told_lasers(board.dots());
        for (slide, marks) in news {
            if let Ok(slide) = usize::try_from(slide) {
                talk.draw(slide, Arc::new(marks), cx);
            }
        }
        talk.point(lasers, cx);
        if !std::mem::replace(&mut self.drawing.has_begun, true) {
            // The guest may have had control before.
            self.show(false, cx);
        }
    }

    /// The hand of the guest does something, which only the speaker's computer can draw.
    pub(super) fn touch(&mut self, touch: &Touch, cx: &mut Context<Self>) {
        if let Some(touch) = sent_touch(touch) {
            self.visiting.update(cx, |it, cx| it.touch(touch, cx));
        }
    }
}
