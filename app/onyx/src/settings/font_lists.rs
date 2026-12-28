//! The lists of fonts. They live as long as the dialog, like the fields in
//! [`inputs`](super::inputs).

use gpui_kit::component::searchable_list::SearchableVec;
use gpui_kit::component::select::{SelectEvent, SelectState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, SharedString, Subscription, Window};
use onyx_appearance_ui::AppearanceModel;

use super::SettingsView;

type Fonts = SelectState<SearchableVec<SharedString>>;

/// The list entry for the font of the system.
const USUAL: &str = "Usual font";

pub(super) struct FontLists {
    pub(super) interface: Entity<Fonts>,
    pub(super) code: Entity<Fonts>,
    _events: Vec<Subscription>,
}

impl FontLists {
    pub(super) fn new(
        appearance: &Entity<AppearanceModel>,
        window: &mut Window,
        cx: &mut Context<SettingsView>,
    ) -> Self {
        let mut events = Vec::new();
        let interface = list(appearance, Family::Interface, &mut events, window, cx);
        let code = list(appearance, Family::Code, &mut events, window, cx);
        let lists = [interface.clone(), code.clone()];
        let model = appearance.clone();
        // There can be thousands of fonts, and asking for them takes a moment.
        let fonts = cx.text_system().clone();
        let names = cx.background_spawn(async move { fonts.all_font_names() });
        cx.spawn_in(window, async move |_, cx| {
            let names = names.await;
            let _ = cx.update(|window, cx| {
                for (list, family) in lists.iter().zip([Family::Interface, Family::Code]) {
                    let names = names.iter().map(|name| SharedString::from(name.clone()));
                    let chosen = family.chosen(&model, cx);
                    // One that is no longer installed is still the chosen one.
                    let missing = (!names.clone().any(|name| name == chosen)).then_some(chosen);
                    let usual = SharedString::from(USUAL);
                    let missing = missing.filter(|name| *name != usual);
                    let all: Vec<_> = [usual].into_iter().chain(missing).chain(names).collect();
                    list.update(cx, |list, cx| {
                        list.set_items(SearchableVec::new(all), window, cx);
                    });
                    family.show(list, &model, window, cx);
                }
            });
        })
        .detach();
        Self {
            interface,
            code,
            _events: events,
        }
    }
}

#[derive(Clone, Copy)]
enum Family {
    Interface,
    Code,
}

impl Family {
    fn chosen(self, model: &Entity<AppearanceModel>, cx: &App) -> SharedString {
        let fonts = &model.read(cx).settings().fonts;
        let family = match self {
            Self::Interface => &fonts.interface,
            Self::Code => &fonts.code,
        };
        family.clone().map_or(USUAL.into(), Into::into)
    }

    fn choose(self, name: &SharedString, model: &Entity<AppearanceModel>, cx: &mut App) {
        let name = (name != USUAL).then(|| name.to_string());
        model.update(cx, |model, cx| {
            model.change(cx, |looks| match self {
                Self::Interface => looks.fonts.interface = name,
                Self::Code => looks.fonts.code = name,
            });
        });
    }

    /// Shows what is chosen in the list.
    fn show(
        self,
        list: &Entity<Fonts>,
        model: &Entity<AppearanceModel>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let chosen = self.chosen(model, cx);
        if list.read(cx).selected_value() != Some(&chosen) {
            list.update(cx, |list, cx| {
                list.set_selected_value(&chosen, window, cx);
            });
        }
    }
}

fn list(
    appearance: &Entity<AppearanceModel>,
    family: Family,
    events: &mut Vec<Subscription>,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> Entity<Fonts> {
    let mut names = vec![SharedString::from(USUAL)];
    let chosen = family.chosen(appearance, cx);
    if chosen != USUAL {
        names.push(chosen);
    }
    let end = gpui_kit::component::IndexPath::new(names.len() - 1);
    let list = cx.new(|cx| {
        SelectState::new(SearchableVec::new(names), Some(end), window, cx).searchable(true)
    });
    let model = appearance.clone();
    events.push(cx.subscribe(&list, move |_, _, event, cx| {
        let SelectEvent::Confirm(name) = event;
        if let Some(name) = name {
            family.choose(name, &model, cx);
        }
    }));
    let shown = list.clone();
    events.push(
        cx.observe_in(appearance, window, move |_, model, window, cx| {
            family.show(&shown, &model, window, cx);
        }),
    );
    list
}
