//! Puts the tab together, and says what is wrong if there is no page.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::SelectAll;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, Focusable as _, FontWeight, Role, SharedString, Window, div, px,
};
use onyx_ui::components::{Loader, Room, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveSettings as _, ActiveStrata as _, ToHsla as _, change_settings};
use onyx_web::{Choice, Download, Order, Settings};

use super::{WebEvent, WebView};
use crate::actions::{self, BROWSER};
use crate::model::{Fetching, Running};

impl Render for WebView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.show_address(window, cx);
        self.settle(window, cx);
        self.open_asked(window, cx);
        let view = div()
            .id("browser")
            .key_context(BROWSER)
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.strata().palette().sheet.hsla());
        let words = self.words_instead(cx);
        with_commands(view, cx)
            .child(self.bar(cx))
            .children(self.notice(cx))
            .children(self.find_row(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .flex()
                    .flex_col()
                    .child(self.page(window, cx))
                    // Over the page, whose size has to be known before there is one.
                    .children(words.map(|words| {
                        let sheet = cx.strata().palette().sheet.hsla();
                        div()
                            .absolute()
                            .size_full()
                            .occlude()
                            .bg(sheet)
                            .child(words)
                    }))
                    .children(self.question(cx)),
            )
            .children(self.menu())
    }
}

impl WebView {
    /// What is shown while there is no page.
    fn words_instead(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if cx.settings::<Settings>().engine == Choice::UsersBrowser {
            return Some(self.in_users_browser(cx).into_any_element());
        }
        match &self.model.read(cx).running {
            Running::Missing => return Some(self.missing(cx).into_any_element()),
            Running::Failed(words) => {
                let again = word_button("start-again", "Start again", Room::Bar).on_click(
                    cx.listener(|view, _, _, cx| {
                        view.model.update(cx, crate::WebModel::try_again);
                    }),
                );
                let about = "You can also choose another engine in the settings.";
                let words = message(words.clone(), about, cx);
                return Some(
                    words
                        .child(row(vec![again, Self::to_settings(cx)]))
                        .into_any_element(),
                );
            }
            Running::No | Running::Starting | Running::On(_) => {}
        }
        if let Some(trouble) = &self.trouble {
            let again = word_button("load-again", "Load again", Room::Bar)
                .on_click(cx.listener(|view, _, _, cx| view.load_again(cx)));
            let words = message(trouble.title.clone(), trouble.words.clone(), cx);
            return Some(words.child(row(Some(again))).into_any_element());
        }
        if self.is_empty() {
            let words = "Write an address above, or words to search for.";
            return Some(message("New browser tab", words, cx).into_any_element());
        }
        self.picture
            .is_none()
            .then(|| Loader::new("page-loader").into_any_element())
    }

    fn in_users_browser(&self, cx: &Context<Self>) -> Div {
        let open = self.address().map(|address| {
            word_button("outside", "Open it there", Room::Bar)
                .primary()
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(WebEvent::OutsideWanted(address.clone()));
                }))
        });
        let about = "So the settings say. Choose an engine there to see pages here.";
        message("Pages open in your default browser", about, cx)
            .child(row(open.into_iter().chain(Some(Self::to_settings(cx)))))
    }

    /// The engine that was chosen is not there. Nothing else is taken without asking, but
    /// what would work at once is offered.
    fn missing(&self, cx: &Context<Self>) -> Div {
        let choice = cx.settings::<Settings>().engine;
        let model = self.model.read(cx);
        let other = model.available().and_then(|here| here.instead_of(choice));
        let use_other = other.map(|other| {
            let label = format!("Use {}", other.name());
            word_button("use-other", label, Room::Bar)
                .primary()
                .on_click(cx.listener(move |_, _, _, cx| {
                    change_settings::<Settings>(cx, |it| it.engine = other);
                }))
        });
        let can_download = other.is_none() && model.available().is_some_and(|it| it.can_download);
        let (words, is_loading): (Option<SharedString>, _) = match model.fetching() {
            Fetching::Loading(size) => (Some(format!("{size} loaded").into()), true),
            Fetching::Failed(words) => (Some(words.clone()), false),
            Fetching::Nothing | Fetching::Newest => (None, false),
        };
        let download = (can_download && !is_loading).then(|| {
            let label = format!("Download Chromium (about {})", Download::ABOUT);
            word_button("download-engine", label, Room::Bar)
                .primary()
                .on_click(cx.listener(|view, _, _, cx| {
                    view.model.update(cx, crate::WebModel::download);
                }))
        });
        let again = word_button("look-again", "Try again", Room::Bar).on_click(
            cx.listener(|view, _, _, cx| view.model.update(cx, crate::WebModel::try_again)),
        );
        let about = if choice == Choice::WebKit {
            "Onyx draws pages with the WebKit of your system. Install the package wpewebkit to \
             use it. On Arch Linux: sudo pacman -S wpewebkit"
        } else {
            "It may have been removed. Choose another engine, or install it again."
        };
        let buttons = use_other.into_iter().chain(download);
        message(format!("{} is not installed", choice.name()), about, cx)
            .children(words)
            .child(row(buttons.chain(vec![again, Self::to_settings(cx)])))
    }

    fn to_settings(cx: &Context<Self>) -> Button {
        word_button("engine-settings", "Browser settings", Room::Bar)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(WebEvent::SettingsWanted)))
    }

    fn open_outside(&self, cx: &mut Context<Self>) {
        if let Some(address) = self.address() {
            cx.emit(WebEvent::OutsideWanted(address));
        }
    }
}

fn row(buttons: impl IntoIterator<Item = Button>) -> Div {
    div()
        .pt(space::SMALL)
        .flex()
        .flex_wrap()
        .justify_center()
        .gap(space::SMALL)
        .children(buttons)
}

fn message(
    title: impl Into<SharedString>,
    words: impl Into<SharedString>,
    cx: &Context<WebView>,
) -> Div {
    let palette = cx.strata().palette();
    let (title, words) = (title.into(), words.into());
    div()
        .size_full()
        .p(space::LARGE)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(space::SMALL)
        .text_center()
        .text_sm()
        .text_color(palette.muted.hsla())
        .child(Icon::new(IconName::Globe).with_size(px(28.0)))
        .child(
            div()
                .id("page-message")
                .role(Role::Status)
                .aria_label(title.clone())
                .test_support()
                .max_w(px(520.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.text.hsla())
                .child(title),
        )
        .child(div().max_w(px(520.0)).child(words))
}

fn with_commands<E: InteractiveElement>(element: E, cx: &Context<WebView>) -> E {
    element
        .on_action(cx.listener(|view, _: &actions::GoBack, _, cx| view.send(Order::Back, cx)))
        .on_action(cx.listener(|view, _: &actions::GoForward, _, cx| {
            view.send(Order::Forward, cx);
        }))
        .on_action(cx.listener(|view, _: &actions::LoadAgain, _, cx| view.load_again(cx)))
        .on_action(cx.listener(|view, _: &actions::EditAddress, window, cx| {
            window.focus(&view.address.focus_handle(cx), cx);
            window.dispatch_action(Box::new(SelectAll), cx);
        }))
        .on_action(cx.listener(|view, _: &actions::FindOnPage, window, cx| {
            view.open_find(window, cx);
        }))
        .on_action(cx.listener(|view, _: &actions::LeaveField, window, cx| {
            view.leave_field(window, cx);
        }))
        .on_action(cx.listener(|view, _: &actions::Enlarge, _, cx| view.resize(true, cx)))
        .on_action(cx.listener(|view, _: &actions::Reduce, _, cx| view.resize(false, cx)))
        .on_action(cx.listener(|view, _: &actions::UsualSize, _, cx| {
            view.zoom = 1.0;
            cx.notify();
        }))
        .on_action(cx.listener(|view, _: &actions::OpenOutside, _, cx| view.open_outside(cx)))
        .on_action(cx.listener(|view, _: &actions::EditSource, _, cx| {
            if let Some(file) = view.file() {
                cx.emit(WebEvent::SourceWanted(file));
            }
        }))
}
