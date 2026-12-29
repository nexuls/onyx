//! [`VisitDoor`]: asks a guest for the code and a name, and tells what they wait for. It
//! makes room for the slides once they are in.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Icon;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Focusable, FontWeight, Global, Role,
    SharedString, Subscription, Window, div, px,
};
use onyx_guests::talk::{GuestName, NameError};
use onyx_guests::{Invitation, Settings};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveSettings as _, ActiveStrata as _, ToHsla as _};

use super::Visiting;
use super::words::Page;

/// The name of the last visit, until Onyx is closed.
struct LastName(GuestName);

impl Global for LastName {}

/// The page before the slides, and after them.
pub struct VisitDoor {
    visiting: Entity<Visiting>,
    code: Entity<InputState>,
    name: Entity<InputState>,
    /// What is wrong with the two.
    wrong: Option<&'static str>,
    /// Has the keys while there is nothing to type.
    focus: FocusHandle,
    _events: [Subscription; 3],
}

impl VisitDoor {
    /// For this visit.
    pub fn new(visiting: Entity<Visiting>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = usual_name(cx);
        let code = cx.new(|cx| InputState::new(window, cx).placeholder("7K4M-Q2XP-9TRD"));
        let name = cx.new(|cx| InputState::new(window, cx).default_value(name));
        Self {
            _events: [
                cx.observe(&visiting, |_, _, cx| cx.notify()),
                cx.subscribe_in(&code, window, Self::typed),
                cx.subscribe_in(&name, window, Self::typed),
            ],
            visiting,
            code,
            name,
            wrong: None,
            focus: cx.focus_handle(),
        }
    }

    fn typed(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::PressEnter { .. } => self.join(window, cx),
            InputEvent::Change => {
                self.wrong = None;
                cx.notify();
            }
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    /// Asks to be let in, unless something is missing.
    fn join(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let code = Invitation::parse(&self.code.read(cx).value());
        let name = GuestName::parse(&self.name.read(cx).value());
        let (wrong, field) = match (code, name) {
            (Ok(to), Ok(name)) => {
                cx.set_global(LastName(name.clone()));
                window.focus(&self.focus, cx);
                self.wrong = None;
                self.visiting.update(cx, |it, cx| it.join(to, name, cx));
                return cx.notify();
            }
            (Err(_), _) => (
                "The code has twelve letters and digits, such as 7K4M-Q2XP-9TRD.",
                &self.code,
            ),
            (Ok(_), Err(NameError::Empty)) => (
                "Enter your name, so that the speaker knows who asks.",
                &self.name,
            ),
            (Ok(_), Err(NameError::TooLong)) => ("A name can have 40 letters at most.", &self.name),
        };
        self.wrong = Some(wrong);
        field.update(cx, |field, cx| field.focus(window, cx));
        cx.notify();
    }

    fn form(&self, cx: &Context<Self>) -> Div {
        let palette = cx.strata().palette();
        let field = |words: &'static str, field: &Entity<InputState>| {
            div()
                .flex()
                .flex_col()
                .gap(space::TIGHT)
                .child(div().text_sm().child(words))
                .child(Input::new(field).aria_label(words))
        };
        let wrong = self.wrong.map(|words| {
            div()
                .id("join-error")
                .role(Role::Alert)
                .aria_label(SharedString::from(words))
                .test_support()
                .text_size(text::SMALL)
                .text_color(palette.danger.hsla())
                .child(words)
        });
        let join = word_button("join", "Join", Room::Open)
            .primary()
            .on_click(cx.listener(|door, _, window, cx| door.join(window, cx)));
        div()
            .flex()
            .flex_col()
            .gap(space::MEDIUM)
            .child(field("Code or link", &self.code))
            .child(field("Your name", &self.name))
            .children(wrong)
            .child(div().flex().child(join))
    }

    /// The buttons below what the guest waits for.
    fn ways(&self, page: Page, cx: &Context<Self>) -> Div {
        let again = page.again.map(|words| {
            let visiting = self.visiting.clone();
            word_button("again", words, Room::Open)
                .primary()
                .on_click(move |_, _, cx| visiting.update(cx, Visiting::join_again))
        });
        let change = word_button("change", "Change code or name", Room::Open).on_click(
            cx.listener(|door, _, window, cx| {
                door.visiting.update(cx, Visiting::go_outside);
                door.code.update(cx, |code, cx| code.focus(window, cx));
            }),
        );
        div()
            .flex()
            .flex_wrap()
            .gap(space::SMALL)
            .children(again)
            .child(change)
    }
}

/// The name of the last visit, or else the one that guests of this computer see.
fn usual_name(cx: &App) -> SharedString {
    if let Some(LastName(name)) = cx.try_global() {
        return name.to_string().into();
    }
    let settings = cx.settings::<Settings>();
    settings.name.chosen().unwrap_or_default().to_owned().into()
}

impl Focusable for VisitDoor {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.visiting.read(cx).page().is_some() {
            return self.focus.clone();
        }
        // What is missing gets the keys first.
        let has_code = !self.code.read(cx).value().is_empty();
        let has_name = !self.name.read(cx).value().is_empty();
        let field = if has_code && !has_name {
            &self.name
        } else {
            &self.code
        };
        field.focus_handle(cx)
    }
}

impl Render for VisitDoor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let page = self.visiting.read(cx).page();
        let (title, more) = page.map_or(
            (
                "Join a presentation",
                "Type the code that the speaker shows you, or paste the link.",
            ),
            |page| (page.title, page.more),
        );
        let rest = page.map_or_else(|| self.form(cx), |page| self.ways(page, cx));
        let head = div()
            .id("visit-state")
            .role(Role::Status)
            .aria_label(SharedString::from(format!("{title}. {more}")))
            .test_support()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .child(
                Icon::new(IconName::Presentation)
                    .size(px(28.0))
                    .text_color(palette.accent.hsla()),
            )
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(div().text_sm().text_color(palette.muted.hsla()).child(more));
        let content = div()
            .w_full()
            .max_w(px(380.0))
            // In the middle, unless there is not enough room for all of it.
            .m_auto()
            .flex()
            .flex_col()
            .gap(space::LARGE)
            .child(head)
            .child(rest);
        let page: AnyElement = div()
            .id("visit-door")
            .role(Role::Group)
            .aria_label("Visit")
            .track_focus(&self.focus)
            .test_support()
            .size_full()
            .overflow_y_scroll()
            .p(space::LARGE)
            .flex()
            .text_color(palette.text.hsla())
            .child(content)
            .into_any_element();
        page
    }
}
