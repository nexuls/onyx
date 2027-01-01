//! The text fields of the settings. Unlike all else on the pages they keep
//! something between two frames, so they live as long as the dialog.
//!
//! What is typed counts at once as far as it makes sense. A field changes by itself only if
//! the settings no longer say what is in it, for example after a reset.

use std::rc::Rc;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, IntoElement, Subscription, Window, div, px};
use onyx_appearance::Settings as Looks;
use onyx_appearance_ui::AppearanceModel;
use onyx_core::CommandLine;
use onyx_core::links::MEETING_POINT;
use onyx_geode::{HiddenNames, Settings as Geode};
use onyx_guests::{Address, HostName, Settings as Guests};
use onyx_player::Habits;
use onyx_terminal::Settings as Shells;
use onyx_theme::Color;
use onyx_ui::follow_settings_in;

use super::choices::{Shared, Source};
use super::{SettingsView, signals};

type Sync = Rc<dyn Fn(&mut Window, &mut App)>;

pub(super) struct Inputs {
    pub(super) shell: Entity<InputState>,
    pub(super) terminal: Entity<InputState>,
    pub(super) language: Entity<InputState>,
    pub(super) accent: Entity<InputState>,
    /// What the tree of Geode leaves out.
    pub(super) hidden: Entity<InputState>,
    /// What a new browser tab shows.
    pub(super) start_page: Entity<InputState>,
    /// Where the guests of a presentation find it.
    pub(super) meeting: Entity<InputState>,
    /// What those guests see as the name of the speaker.
    pub(super) host: Entity<InputState>,
    /// What those guests can tell with one press.
    pub(super) signals: Vec<Entity<InputState>>,
    _events: Vec<Subscription>,
}

/// How a text in a field stands for a value.
struct Spelling<S> {
    get: fn(&S) -> String,
    /// Leaves everything as it is if the text makes no sense.
    set: fn(&mut S, &str),
}

/// A field with one line.
pub(super) fn field(state: &Entity<InputState>, label: &'static str) -> impl IntoElement + use<> {
    div()
        .w(px(260.0))
        .child(Input::new(state).small().aria_label(label))
}

/// An empty text stands for nothing.
fn command(text: &str, line: &mut Option<CommandLine>) {
    let parsed = CommandLine::parse(text);
    if parsed.is_some() || text.trim().is_empty() {
        *line = parsed;
    }
}

impl Inputs {
    pub(super) fn new(
        appearance: &Entity<AppearanceModel>,
        window: &mut Window,
        cx: &mut Context<SettingsView>,
    ) -> Self {
        let mut events = Vec::new();
        let shell = Spelling::<Shells> {
            get: |shells| {
                shells
                    .shell
                    .as_ref()
                    .map_or(String::new(), ToString::to_string)
            },
            set: |shells, text| command(text, &mut shells.shell),
        };
        let (shell, shell_sync) = text(Shared, shell, "Usual shell", &mut events, window, cx);
        let terminal = Spelling::<Shells> {
            get: |shells| {
                let line = shells.other_terminal.as_ref();
                line.map_or(String::new(), ToString::to_string)
            },
            set: |shells, text| command(text, &mut shells.other_terminal),
        };
        let (terminal, terminal_sync) = text(
            Shared,
            terminal,
            "Terminal of the system",
            &mut events,
            window,
            cx,
        );
        events.push(follow_settings_in::<Shells, _>(
            window,
            cx,
            move |_, window, cx| {
                shell_sync(window, cx);
                terminal_sync(window, cx);
            },
        ));
        let language = Spelling::<Habits> {
            get: |habits| habits.language.clone().unwrap_or_default(),
            set: |habits, text| {
                let text = text.trim();
                habits.language = (!text.is_empty()).then(|| text.to_owned());
            },
        };
        let (language, sync) = text(Shared, language, "The first one", &mut events, window, cx);
        events.push(follow_settings_in::<Habits, _>(
            window,
            cx,
            move |_, window, cx| {
                sync(window, cx);
            },
        ));
        let accent = Spelling::<Looks> {
            get: |looks| looks.accent.map_or(String::new(), Color::to_css),
            set: |looks, text| {
                let color = Color::parse_hex(text.trim());
                if color.is_some() || text.trim().is_empty() {
                    looks.accent = color;
                }
            },
        };
        let (accent, sync) = text(
            appearance.clone(),
            accent,
            "#5fc9a2",
            &mut events,
            window,
            cx,
        );
        events.push(cx.observe_in(appearance, window, move |_, _, window, cx| {
            sync(window, cx);
        }));
        let start_page = Spelling::<onyx_web::Settings> {
            get: |web| web.start_page.clone(),
            set: |web, text| text.trim().clone_into(&mut web.start_page),
        };
        let (start_page, sync) = text(Shared, start_page, "Nothing", &mut events, window, cx);
        events.push(follow_settings_in::<onyx_web::Settings, _>(
            window,
            cx,
            move |_, window, cx| {
                sync(window, cx);
            },
        ));
        let (meeting, host) = remote_control(&mut events, window, cx);
        Self {
            shell,
            terminal,
            language,
            accent,
            hidden: hidden_names(&mut events, window, cx),
            start_page,
            meeting,
            host,
            signals: signals::fields(&mut events, window, cx),
            _events: events,
        }
    }
}

/// The names that the tree of Geode leaves out.
fn hidden_names(
    events: &mut Vec<Subscription>,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> Entity<InputState> {
    let hidden = Spelling::<Geode> {
        get: |geode| geode.hidden.to_string(),
        set: |geode, text| geode.hidden = HiddenNames::parse(text),
    };
    let (hidden, sync) = text(Shared, hidden, "Nothing", events, window, cx);
    events.push(follow_settings_in::<Geode, _>(
        window,
        cx,
        move |_, window, cx| sync(window, cx),
    ));
    hidden
}

/// The place where guests are met, and what the speaker is called there.
fn remote_control(
    events: &mut Vec<Subscription>,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> (Entity<InputState>, Entity<InputState>) {
    let meeting = Spelling::<Guests> {
        get: |guests| {
            let meeting = guests.meeting.as_ref();
            meeting.map_or(String::new(), ToString::to_string)
        },
        set: |guests, text| {
            let meeting = Address::parse(text).ok();
            if meeting.is_some() || text.trim().is_empty() {
                guests.meeting = meeting;
            }
        },
    };
    let (meeting, sync) = text(Shared, meeting, MEETING_POINT, events, window, cx);
    let host = Spelling::<Guests> {
        get: |guests| guests.name.chosen().unwrap_or_default().to_owned(),
        set: |guests, text| guests.name = HostName::typed(text),
    };
    let (host, host_sync) = text(Shared, host, "Host", events, window, cx);
    events.push(follow_settings_in::<Guests, _>(
        window,
        cx,
        move |_, window, cx| {
            sync(window, cx);
            host_sync(window, cx);
        },
    ));
    (meeting, host)
}

/// A field for a value, and what brings it in line with the settings again.
fn text<S: Clone + PartialEq + 'static, P: Source<S>>(
    source: P,
    Spelling { get, set }: Spelling<S>,
    hint: &'static str,
    events: &mut Vec<Subscription>,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> (Entity<InputState>, Sync) {
    let first = get(&source.now(cx));
    let state = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(hint)
            .default_value(first)
    });
    let typed = source.clone();
    events.push(
        cx.subscribe(&state, move |_, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let text = state.read(cx).value();
                typed.change(cx, |all| set(all, &text));
            }
        }),
    );
    let field = state.downgrade();
    let sync = move |window: &mut Window, cx: &mut App| {
        let Some(field) = field.upgrade() else {
            return;
        };
        let now = source.now(cx);
        let mut meant = now.clone();
        set(&mut meant, &field.read(cx).value());
        if meant != now {
            field.update(cx, |field, cx| field.set_value(get(&now), window, cx));
        }
    };
    (state, Rc::new(sync))
}
