//! The words on the card about a commit.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, ClipboardItem, Div, HighlightStyle, Pixels, Role, SharedString,
    Stateful, StyledText, Window, div, px, transparent_black,
};
use jiff::ZonedDateTime;
use onyx_git::{Reference, Site};
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _, moment_in_full, time_ago};

use super::badges::look;
use super::message::Message;
use super::peeking::Card;

/// A longer message scrolls.
const LONGEST_MESSAGE: Pixels = px(220.0);
const BESIDE: Pixels = px(10.0);
const ICON: Pixels = px(13.0);

pub(super) fn words_of(card: &Card, cx: &App) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let commit = &card.commit;
    let part = || div().px(BESIDE).py(px(6.0));
    let below = || part().border_t_1().border_color(palette.hairline.hsla());
    let subject: SharedString = if commit.subject.is_empty() {
        "No message".into()
    } else {
        commit.subject.clone().into()
    };
    let head = part()
        .flex()
        .flex_col()
        .gap(space::TIGHT)
        .child(author(card, cx))
        .child(div().child(subject))
        .children(card.message.as_ref().map(|words| message(words, cx)))
        .children(names(&commit.references, cx));
    let numbers = card
        .numbers
        .map(|numbers| numbers.sentence(palette.float, cx));
    div()
        .flex()
        .flex_col()
        .child(head)
        .children(numbers.map(|numbers| below().child(numbers)))
        .child(below().child(foot(card, cx)))
}

/// The name with the address, and below it the time:
/// `19 minutes ago (December 26, 2026 at 11:59 AM)`.
fn author(card: &Card, cx: &App) -> impl IntoElement + use<> {
    let commit = &card.commit;
    let palette = cx.strata().palette();
    let (accent, muted) = (palette.accent.hsla(), palette.muted.hsla());
    let initial = commit.author.chars().next();
    let initial = initial.map(|letter| letter.to_uppercase().to_string());
    // A picture would have to be asked for on the internet.
    let picture = div()
        .flex_none()
        .size(px(18.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(palette.selection.hsla())
        .text_size(px(10.0))
        .children(initial);
    let now = ZonedDateTime::now();
    let (ago, moment) = (
        time_ago(commit.time, &now),
        moment_in_full(commit.time, &now),
    );
    let time = div()
        .flex()
        .items_center()
        .gap(space::TIGHT)
        .text_color(muted)
        .child(Icon::new(IconName::RotateCcwClock).with_size(ICON))
        .child(format!("{ago} ({moment})"));
    let name = SharedString::from(commit.author.clone());
    let name = div().flex_none().max_w_full().truncate().child(name);
    // A long address is cut off before the name is.
    let email = card.email.clone().map(|email| {
        let email = div().min_w_0().truncate().child(email);
        email.text_color(muted)
    });
    let who = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(picture)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .gap(px(6.0))
                .child(name.text_color(accent))
                .children(email),
        );
    div()
        .flex()
        .flex_col()
        .gap(space::TIGHT / 2.0)
        .child(who)
        .child(time)
}

fn message(message: &Message, cx: &App) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let ground = HighlightStyle {
        background_color: Some(palette.raised.hsla()),
        ..HighlightStyle::default()
    };
    let mono = cx.theme().mono_font_family.clone();
    let code = || message.code.iter().cloned();
    let words = StyledText::new(message.text.clone())
        .with_highlights(code().map(|range| (range, ground)))
        .with_font_family_overrides(code().map(|range| (range, mono.clone())));
    div()
        .id("card-message")
        .mt(space::SMALL)
        .max_h(LONGEST_MESSAGE)
        .overflow_y_scrollbar()
        .child(words)
}

/// All names that point at it. The list has room for a few only.
fn names(references: &[Reference], cx: &App) -> Option<AnyElement> {
    let palette = cx.strata().palette();
    let name = |reference: &Reference| {
        let (icon, name, [ink, ground, edge]) = look(reference, &palette);
        div()
            .max_w_full()
            .h(px(18.0))
            .px(px(6.0))
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .rounded_full()
            .border_1()
            .border_color(edge)
            .bg(ground)
            .text_color(ink)
            .child(Icon::new(icon).with_size(px(11.0)))
            .child(div().min_w_0().truncate().child(name))
    };
    let names = div().py(space::TIGHT / 2.0).flex().flex_wrap();
    let names = names.gap(space::TIGHT);
    let names = names.children(references.iter().map(name));
    (!references.is_empty()).then(|| names.into_any_element())
}

/// Its number, and the way to its page.
fn foot(card: &Card, cx: &App) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let (short, whole) = (card.commit.id.short(), card.commit.id.as_str().to_owned());
    let number = link("copy-number", format!("Copy the number {short}"), cx)
        .child(Icon::new(IconName::GitCommitHorizontal).with_size(ICON))
        .child(
            div()
                .font_family(cx.theme().mono_font_family.clone())
                .child(short.to_owned()),
        )
        .child(Icon::new(IconName::Copy).with_size(px(11.0)))
        .tooltip(|window, cx| Tooltip::new("Copy the whole number").build(window, cx))
        .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            cx.write_to_clipboard(ClipboardItem::new_string(whole.clone()));
        })
        .test_support();
    let page = card.page.clone().map(|page| {
        let words = format!("Open on {}", page.site.name());
        let icon = match page.site {
            Site::GitHub => IconName::Github,
            Site::GitLab => IconName::Globe,
        };
        link("open-page", words.clone(), cx)
            .child(Icon::new(icon).with_size(ICON))
            .child(words)
            .on_click(move |_, _, cx| cx.open_url(&page.address))
            .test_support()
    });
    let line = || div().w(px(1.0)).h(px(12.0)).bg(palette.hairline.hsla());
    let foot = div().flex().items_center().gap(space::TIGHT).child(number);
    foot.children(page.map(|page| {
        div()
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .child(line())
            .child(page)
    }))
}

fn link(id: &'static str, name: String, cx: &App) -> Stateful<Div> {
    let palette = cx.strata().palette();
    let (accent, hover) = (palette.accent.hsla(), palette.hover.hsla());
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(name)
        .h(px(20.0))
        .px(space::TIGHT)
        // In line with the words above.
        .when(id == "copy-number", |link| link.ml(-space::TIGHT - px(1.0)))
        .flex()
        .items_center()
        .gap(space::TIGHT)
        .rounded(radius::CONTROL - px(4.0))
        .border_1()
        .border_color(transparent_black())
        .text_color(accent)
        .hover(|link| link.bg(hover))
        .cursor_pointer()
}
