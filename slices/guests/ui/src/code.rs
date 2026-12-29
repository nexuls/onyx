//! How others can join: the code to be read out, the link, and the same as a QR code.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::*;
use gpui_kit::{
    Bounds, ClipboardItem, Context, Div, Pixels, Role, SharedString, black, canvas, div, fill,
    point, px, size, white,
};
use onyx_guests::{Door, QrCode, Settings};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveSettings as _, ActiveStrata as _, ToHsla as _, change_settings};

use crate::GuestsPanel;

/// The side of the picture. Phones read it from an arm's length.
const SIDE: Pixels = px(148.0);

impl GuestsPanel {
    pub(crate) fn invitation(&self, cx: &Context<Self>) -> Option<Div> {
        let sharing = self.sharing.read(cx);
        let (code, link, picture) = sharing.invitation()?;
        let host = sharing.host()?;
        let has_guests = host.people().iter().any(onyx_guests::Person::is_in);
        let shows = self.shows_code.unwrap_or(!has_guests);
        let all = div().flex().flex_col().gap(space::SMALL);
        if !shows {
            let show = word_button("show-code", "Show the code", Room::Bar).on_click(cx.listener(
                |panel, _, _, cx| {
                    panel.shows_code = Some(true);
                    cx.notify();
                },
            ));
            return Some(all.child(div().flex().child(show)));
        }
        let is_open = host.door() == Door::Open;
        let words = SharedString::from(code.to_string());
        let link = link.to_owned();
        let copy = word_button("copy-link", "Copy link", Room::Bar)
            .tooltip("The link opens the slides in a browser, also on a phone")
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
            });
        let hide = has_guests.then(|| {
            word_button("hide-code", "Hide the code", Room::Bar).on_click(cx.listener(
                |panel, _, _, cx| {
                    panel.shows_code = Some(false);
                    cx.notify();
                },
            ))
        });
        let muted = cx.strata().palette().muted.hsla();
        let code = div()
            .id("code")
            .role(Role::Label)
            .aria_label(SharedString::from(format!("Code {words}")))
            .test_support()
            // To be read out.
            .text_size(px(22.0))
            .whitespace_nowrap()
            .child(words);
        let about = div()
            .text_size(text::SMALL)
            .text_color(muted)
            .child("Guests open the link or scan the picture. You still let each one in.");
        let buttons = div()
            .flex()
            .flex_wrap()
            .gap(space::SMALL)
            .child(copy)
            .children(hide);
        let beside = div()
            .flex_1()
            .min_w(px(190.0))
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .child(code)
            .child(about)
            .child(buttons);
        let first = div()
            .flex()
            .flex_wrap()
            .gap(space::MEDIUM)
            .children(picture.map(drawn))
            .child(beside);
        Some(all.child(first).child(self.switches(is_open, cx)))
    }

    /// Who may come, and what they get to see.
    fn switches(&self, is_open: bool, cx: &Context<Self>) -> Div {
        let sharing = self.sharing.clone();
        let door = Switch::new("door")
            .checked(is_open)
            .label("Others can ask to join")
            .cursor_pointer()
            .on_change(move |on, _, cx| {
                let door = if *on { Door::Open } else { Door::Closed };
                sharing.update(cx, |it, cx| it.set_door(door, cx));
            });
        let notes = Switch::new("notes")
            .checked(cx.settings::<Settings>().shows_notes)
            .label("Guests see my notes")
            .cursor_pointer()
            .on_change(|on, _, cx| {
                let on = *on;
                change_settings::<Settings>(cx, |it| it.shows_notes = on);
            });
        div()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .child(door)
            .child(notes)
    }
}

/// Always dark on light, since many phones read nothing else.
fn drawn(code: &QrCode) -> impl IntoElement + use<> {
    let code = code.clone();
    let picture = canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, (), window, _| {
            let count = u16::try_from(code.side() + 2 * QrCode::EDGE).unwrap_or(u16::MAX);
            let field = bounds.size.width / f32::from(count);
            let place = |at: usize| {
                let at = u16::try_from(at + QrCode::EDGE).unwrap_or(u16::MAX);
                field * f32::from(at)
            };
            for (column, row) in code.dark() {
                let corner = bounds.origin + point(place(column), place(row));
                // A little larger, or light lines shine through between them.
                let side = field + px(0.35);
                window.paint_quad(fill(Bounds::new(corner, size(side, side)), black()));
            }
        },
    );
    div()
        .id("qr-code")
        .role(Role::Image)
        .aria_label("The link as a QR code")
        .test_support()
        .flex_none()
        .size(SIDE)
        .rounded(radius::CONTROL)
        .bg(white())
        .child(picture.size_full())
}
