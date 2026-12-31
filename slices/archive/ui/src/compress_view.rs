//! [`CompressView`]: the card that asks how a new archive shall be.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::FocusTrapElement as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, EventEmitter, FocusHandle, Role, SharedString,
    Subscription, Window, div, px,
};
use onyx_archive::{Password, Recipe, Shape, Strength, suggested_name};
use onyx_core::{AbsPath, NameRules, NewName, NonEmpty};
use onyx_ui::components::{Available as _, Room, Segments, question, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::actions::{COMPRESS, LeaveCompressing};

/// What the user decided.
pub enum CompressEvent {
    /// Nothing is to be made.
    Left,
    /// An archive with this name.
    Wanted {
        /// What goes in.
        items: NonEmpty<AbsPath>,
        /// With its ending.
        name: NewName,
        /// How to make it.
        recipe: Recipe,
    },
}

/// The formats, before it is known whether there is a password.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Zip,
    TarZstd,
    TarGzip,
    SevenZip,
}

impl Format {
    const ALL: [(Self, &'static str); 4] = [
        (Self::Zip, "zip"),
        (Self::TarZstd, "tar.zst"),
        (Self::TarGzip, "tar.gz"),
        (Self::SevenZip, "7z"),
    ];

    const fn takes_password(self) -> bool {
        matches!(self, Self::Zip | Self::SevenZip)
    }

    fn shape(self, password: Option<Password>) -> Shape {
        match self {
            Self::Zip => Shape::Zip { password },
            Self::TarZstd => Shape::TarZstd,
            Self::TarGzip => Shape::TarGzip,
            Self::SevenZip => Shape::SevenZip { password },
        }
    }

    /// What helps to choose.
    const fn about(self, locked: bool) -> &'static str {
        match (self, locked) {
            (Self::Zip, false) => "Opens everywhere without another program.",
            (Self::Zip, true) => {
                "Locks what is in the files, but anybody can still see their names. Windows \
                 needs a program such as 7-Zip to open it."
            }
            (Self::TarZstd, _) => "Small and quick, for Linux. It cannot have a password.",
            (Self::TarGzip, _) => "For every Linux, however old. It cannot have a password.",
            (Self::SevenZip, false) => {
                "The smallest, but it takes longer. Not every system can open it."
            }
            (Self::SevenZip, true) => {
                "Locks the files and also their names. Not every system can open it."
            }
        }
    }
}

/// Asks for name, format, strength and password.
pub struct CompressView {
    items: NonEmpty<AbsPath>,
    title: SharedString,
    name: Entity<InputState>,
    password: Entity<InputState>,
    format: Format,
    strength: Strength,
    focus: FocusHandle,
    _typing: [Subscription; 2],
}

impl EventEmitter<CompressEvent> for CompressView {}

impl CompressView {
    /// The card for these files.
    pub fn new(items: NonEmpty<AbsPath>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let one = items.first().name().filter(|_| items.count() == 1);
        let title = match one {
            Some(name) => format!("Compress “{}”", name.display()),
            None => format!("Compress {} items", items.count()),
        };
        let suggested = suggested_name(&items);
        let name = cx.new(|cx| InputState::new(window, cx).default_value(suggested));
        let password = cx.new(|cx| {
            let input = InputState::new(window, cx).masked(true);
            input.placeholder("No password")
        });
        let typing = [&name, &password].map(|input| {
            cx.subscribe(input, |view, _, event, cx| match event {
                InputEvent::PressEnter { .. } => view.go_on(cx),
                InputEvent::Change => cx.notify(),
                InputEvent::Focus | InputEvent::Blur => {}
            })
        });
        Self {
            items,
            title: title.into(),
            name,
            password,
            format: Format::Zip,
            strength: Strength::default(),
            focus: cx.focus_handle(),
            _typing: typing,
        }
    }

    /// Gives the keys to the name.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.name.update(cx, |input, cx| input.focus(window, cx));
    }

    /// The password, if there is one and the format can have one.
    fn password(&self, cx: &App) -> Option<Password> {
        let text = self.password.read(cx).value();
        let counts = self.format.takes_password() && !text.is_empty();
        counts.then(|| Password::new(text.to_string()))
    }

    fn wanted(&self, cx: &App) -> Result<(NewName, Recipe), SharedString> {
        let recipe = Recipe {
            shape: self.format.shape(self.password(cx)),
            strength: self.strength,
        };
        let stem = self.name.read(cx).value();
        let name = match stem.trim() {
            "" => String::new(),
            stem => format!("{stem}{}", recipe.shape.ending()),
        };
        let name = NewName::parse(&name, NameRules::of_this_system());
        name.map(|name| (name, recipe))
            .map_err(|problem| sentence(&problem.to_string()))
    }

    fn go_on(&self, cx: &mut Context<Self>) {
        if let Ok((name, recipe)) = self.wanted(cx) {
            let items = self.items.clone();
            cx.emit(CompressEvent::Wanted {
                items,
                name,
                recipe,
            });
        }
    }

    fn form(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.strata().palette().muted.hsla();
        let ending = self.format.shape(None).ending();
        let view = cx.entity();
        let formats = Segments::new("Format", self.format, Format::ALL, {
            let view = view.clone();
            move |format, _, cx| {
                view.update(cx, |view, cx| {
                    view.format = format;
                    cx.notify();
                });
            }
        });
        let strengths = [
            (Strength::Fast, "Fast"),
            (Strength::Normal, "Normal"),
            (Strength::Small, "Small"),
        ];
        let strengths = Segments::new("Strength", self.strength, strengths, move |it, _, cx| {
            view.update(cx, |view, cx| {
                view.strength = it;
                cx.notify();
            });
        });
        let name = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(space::SMALL)
            .child(Input::new(&self.name).aria_label("Name"))
            .child(div().flex_none().text_color(muted).child(ending));
        let password = Input::new(&self.password)
            .mask_toggle()
            .disabled(!self.format.takes_password())
            .aria_label("Password");
        let line = |title: &'static str, control: AnyElement| {
            div()
                .flex()
                .items_center()
                .gap(space::MEDIUM)
                .child(div().w(px(80.0)).flex_none().text_color(muted).child(title))
                .child(control)
        };
        div()
            .flex()
            .flex_col()
            .gap(space::MEDIUM)
            .child(line("Name", name.into_any_element()))
            .child(line("Format", formats.into_any_element()))
            .child(line("Strength", strengths.into_any_element()))
            .child(line("Password", password.into_any_element()))
    }
}

impl Render for CompressView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let wanted = self.wanted(cx);
        let locked = self.password(cx).is_some();
        let (words, color, role) = match &wanted {
            Ok(_) => (self.format.about(locked).into(), palette.muted, Role::Label),
            Err(problem) => (problem.clone(), palette.danger, Role::Alert),
        };
        let line = div()
            .id("compress-line")
            .role(role)
            .aria_label(words.clone())
            .test_support()
            // Room for two lines, so that the card does not jump.
            .min_h(px(40.0))
            .text_color(color.hsla())
            .child(words);
        let leave = word_button("leave-compressing", "Cancel", Room::Open)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(CompressEvent::Left)));
        let go_on = word_button("compress", "Compress", Room::Open)
            .primary()
            .available(wanted.is_ok())
            .on_click(cx.listener(|view, _, _, cx| view.go_on(cx)));
        question::card("compress-card", self.title.clone())
            .test_support()
            .key_context(COMPRESS)
            .on_action(cx.listener(|_, _: &LeaveCompressing, _, cx| cx.emit(CompressEvent::Left)))
            .child(self.form(cx))
            .child(line)
            .child(question::answers().child(leave).child(go_on))
            .focus_trap("compress-trap", &self.focus)
    }
}

/// Problems are told as the end of a sentence, but here they stand alone.
fn sentence(words: &str) -> SharedString {
    let mut rest = words.chars();
    let first = rest.next().into_iter().flat_map(char::to_uppercase);
    let whole: String = first.chain(rest.as_str().chars()).collect();
    format!("{whole}.").into()
}
