//! The buttons that guests of a presentation can press (TLK-08): their words, icons and
//! colours. A new one can be typed over at once.

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, IntoElement, SharedString, Subscription, Window, div, px};
use onyx_guests::talk::{Hue, Signal, SignalWords, Signals, Symbol};
use onyx_guests::{OwnSignals, Settings};
use onyx_guests_ui::{signal_icon, signal_vein};
use onyx_ui::components::{Available as _, Room, icon_button};
use onyx_ui::tokens::space;
use onyx_ui::{
    ActiveSettings as _, ActiveStrata as _, MenuCommands as _, ToHsla as _, change_settings,
    follow_settings_in, menu_row,
};

use super::SettingsView;
use super::accent::swatch;
use super::asking::button;
use super::choices::{Choices, Shared, at};
use super::setting::{Section, Setting};

/// A field for each button that there can be, also for those that are not there yet.
pub(super) fn fields(
    events: &mut Vec<Subscription>,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> Vec<Entity<InputState>> {
    let make = |_| cx.new(|cx| InputState::new(window, cx).placeholder("Words"));
    let fields: Vec<_> = (0..Signals::MOST).map(make).collect();
    write_all(&fields, window, cx);
    for (place, field) in fields.iter().enumerate() {
        let all = fields.clone();
        events.push(cx.subscribe_in(
            field,
            window,
            move |_, field, event, window, cx| match event {
                InputEvent::Change => {
                    if let Some(words) = typed(field, cx) {
                        change(place, cx, |it| it.words = words.clone());
                    }
                }
                // What made no sense goes, since it does not count.
                InputEvent::Blur => write_all(&all, window, cx),
                InputEvent::Focus | InputEvent::PressEnter { .. } => {}
            },
        ));
    }
    let all = fields.clone();
    events.push(follow_settings_in::<Settings, _>(
        window,
        cx,
        move |_, window, cx| {
            // Nobody takes the words away from whoever is typing them.
            let own = cx.settings::<Settings>().signals;
            let meant = all.iter().map(|field| typed(field, cx));
            let is_other = |(meant, signal): (Option<SignalWords>, &Signal)| {
                meant.is_some_and(|words| words != signal.words)
            };
            if meant.zip(own.all()).any(is_other) {
                write_all(&all, window, cx);
            }
        },
    ));
    fields
}

/// What a field stands for. Too much ends earlier.
fn typed(field: &Entity<InputState>, cx: &App) -> Option<SignalWords> {
    let text = field.read(cx).value();
    let begin: String = text.trim().chars().take(SignalWords::LONGEST).collect();
    SignalWords::parse(&begin)
}

/// Brings all fields in line with the settings.
fn write_all(fields: &[Entity<InputState>], window: &mut Window, cx: &mut App) {
    let own = cx.settings::<Settings>().signals;
    let words = own.all().iter().map(|it| it.words.to_string());
    for (field, words) in fields.iter().zip(words) {
        if field.read(cx).value() != words {
            field.update(cx, |field, cx| field.set_value(words, window, cx));
        }
    }
}

fn change(place: usize, cx: &mut App, change: impl Fn(&mut Signal)) {
    change_settings::<Settings>(cx, |all| all.signals.change(place, &change));
}

pub(super) fn section(view: &SettingsView, cx: &App) -> Section {
    let guests = Choices::<Settings, _>::of(Shared, cx);
    let fields = &view.inputs.signals;
    let own = cx.settings::<Settings>().signals;
    let first = guests
        .custom("Signals", at!(signals), |own: OwnSignals, _| {
            button("Add a signal", |_, cx| {
                change_settings::<Settings>(cx, |all| all.signals.add());
            })
            .available(own.has_room())
        })
        .about("With one press, a guest shows you a few words over the slide.")
        .words("share guests remote buttons messages time louder question");
    let mut rows = vec![first];
    for (place, signal) in own.all().iter().enumerate() {
        rows.push(row(place, signal, fields));
    }
    Section::new("Signals from guests", rows)
        .about("You and all guests see them for a moment. The audience never does.")
}

fn row(place: usize, signal: &Signal, fields: &[Entity<InputState>]) -> Setting {
    let title = SharedString::from(format!("Signal {}", place + 1));
    let (name, all) = (title.clone(), fields.to_vec());
    let Signal { symbol, hue, .. } = *signal;
    let control = move || {
        let field = all.get(place).map(|field| {
            let label = SharedString::from(format!("Words of {name}"));
            let input = Input::new(field).small().aria_label(label);
            div().w(px(200.0)).child(input)
        });
        let tip = SharedString::from(format!("Remove {name}"));
        let remove = icon_button(("remove-signal", place), IconName::Trash, Room::Row)
            .accessibility_label(tip.clone())
            .tooltip(tip)
            .on_click(move |_, window, cx| {
                change_settings::<Settings>(cx, |own| own.signals.remove(place));
                write_all(&all, window, cx);
            });
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space::SMALL)
            .child(symbols(place, &name, symbol, hue))
            .children(field)
            .child(hues(place, &name, hue))
            .child(remove)
    };
    Setting::new(title, control).words("share guests button icon colour words")
}

/// The icon, which opens all others.
fn symbols(place: usize, title: &str, now: Symbol, hue: Hue) -> impl IntoElement + use<> {
    let name = SharedString::from(format!("Icon of {title}: {}", symbol_name(now)));
    div().child(Symbols {
        place,
        name,
        now,
        hue,
    })
}

#[derive(IntoElement)]
struct Symbols {
    place: usize,
    name: SharedString,
    now: Symbol,
    hue: Hue,
}

impl RenderOnce for Symbols {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            place, name, now, ..
        } = self;
        let color = cx.strata().palette().ink(signal_vein(self.hue));
        let icon = Icon::new(signal_icon(now)).text_color(color.hsla());
        icon_button(("signal-icon", place), icon, Room::Bar)
            .outline()
            .accessibility_label(name)
            .tooltip("Choose an icon")
            .dropdown_menu(move |menu, _, _| {
                Symbol::ALL.into_iter().fold(menu, |menu, symbol| {
                    let row = menu_row(symbol_name(symbol), signal_icon(symbol));
                    let row = row.checked(symbol == now);
                    menu.row(row.on_click(move |_, _, cx| {
                        change(place, cx, |it| it.symbol = symbol);
                    }))
                })
            })
    }
}

fn hues(place: usize, title: &str, now: Hue) -> impl IntoElement + use<> {
    Hues {
        place,
        title: title.to_owned(),
        now,
    }
}

#[derive(IntoElement)]
struct Hues {
    place: usize,
    title: String,
    now: Hue,
}

impl RenderOnce for Hues {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { place, title, now } = self;
        let palette = cx.strata().palette();
        let all = Hue::ALL.map(|hue| {
            let name = SharedString::from(format!("{} for {title}", hue_name(hue)));
            swatch(name, palette.vein(signal_vein(hue)), hue == now, cx)
                .on_click(move |_, _, cx| change(place, cx, |it| it.hue = hue))
        });
        div().flex().gap(space::TIGHT).children(all)
    }
}

const fn symbol_name(symbol: Symbol) -> &'static str {
    match symbol {
        Symbol::Clock => "Clock",
        Symbol::Loud => "Loudspeaker",
        Symbol::Question => "Question mark",
        Symbol::Hand => "Hand",
        Symbol::Pause => "Pause",
        Symbol::Slow => "Turtle",
        Symbol::Good => "Thumbs up",
        Symbol::Bell => "Bell",
    }
}

const fn hue_name(hue: Hue) -> &'static str {
    match hue {
        Hue::Yellow => "Yellow",
        Hue::Red => "Red",
        Hue::Green => "Green",
        Hue::Blue => "Blue",
        Hue::Violet => "Violet",
    }
}
