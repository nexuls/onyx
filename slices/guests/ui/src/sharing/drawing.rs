//! What [`Sharing`] is told of drawings, which guests see as well (TLK-09).

use gpui_kit::Context;
use onyx_guests::Dots;
use onyx_guests::talk::Mark;

use super::Sharing;

impl Sharing {
    /// Everything on a slide is this now, as the audience sees it.
    pub fn draw(&mut self, slide: u32, marks: Vec<Mark>, cx: &mut Context<Self>) {
        self.run(cx, |host, _| host.draw(slide, marks));
    }

    /// The lasers point there now.
    pub fn point(&mut self, dots: Dots, cx: &mut Context<Self>) {
        self.run(cx, |host, _| host.point(dots));
    }
}
