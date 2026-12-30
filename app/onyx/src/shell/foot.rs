//! [`Foot`]: the line at the bottom of the sidebar. It leads to the settings, and says what is
//! going on: a talk, files that are copied, what is playing, or else how much room is left.
//!
//! It is a view of its own, so that a job that moves on draws only this line again. The user
//! decides in the settings what is in it.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, SharedString, Subscription, WeakEntity, Window, div, px};
use onyx_appearance_ui::AppearanceModel;
use onyx_core::AbsPath;
use onyx_git_ui::{FolderModel, OpenInsight, Repositories};
use onyx_places_ui::PlacesView;
use onyx_player_ui::PlayerView;
use onyx_settings::General;
use onyx_transfer_ui::{Activity, TransferModel, TransferView};
use onyx_ui::components::{Available as _, Room, icon_button};
use onyx_ui::tokens::{Appearance, bar, space};
use onyx_ui::{ActiveSettings as _, ActiveStrata as _, ToHsla as _, with_key};

use super::Shell;
use super::status_bar::Bell;
use crate::settings::{Page, ShowShortcuts};

mod middle;

/// What the line tells about, and who changes it.
pub(super) struct Sources {
    pub(super) appearance: Entity<AppearanceModel>,
    pub(super) places: Entity<PlacesView>,
    pub(super) transfers: Entity<TransferModel>,
    pub(super) questions: Entity<TransferView>,
    pub(super) bell: Entity<Bell>,
    pub(super) repositories: Entity<Repositories>,
}

pub(super) struct Foot {
    shell: WeakEntity<Shell>,
    sources: Sources,
    /// The one on screen, whose drive counts.
    folder: Option<AbsPath>,
    /// The repository around it.
    repository: Option<Entity<FolderModel>>,
    has_repository: bool,
    activity: Option<Activity>,
    film: Option<Playing>,
    _changes: [Subscription; 5],
}

/// A film or song that was started.
struct Playing {
    /// Its tab keeps it, and lets it go when it closes.
    view: WeakEntity<PlayerView>,
    /// `None` when it is over. It draws many times in a second, and what is said here
    /// changes only seldom.
    said: Option<Said>,
    _changes: Subscription,
}

#[derive(Clone, PartialEq)]
struct Said {
    title: SharedString,
    goes_on: bool,
    is_song: bool,
}

impl Said {
    fn about(film: &PlayerView) -> Option<Self> {
        let goes_on = film.is_playing();
        (goes_on || film.is_paused()).then(|| Self {
            title: film.title(),
            goes_on,
            is_song: film.is_song(),
        })
    }
}

impl Foot {
    /// The line for this window.
    pub(super) fn below(shell: WeakEntity<Shell>, sources: Sources, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::new(shell, sources, cx))
    }

    fn new(shell: WeakEntity<Shell>, sources: Sources, cx: &mut Context<Self>) -> Self {
        let changes = [
            cx.observe(&sources.transfers, |foot, transfers, cx| {
                let activity = transfers.read(cx).activity();
                if foot.activity != activity {
                    foot.activity = activity;
                    cx.notify();
                }
            }),
            cx.observe(&sources.places, |_, _, cx| cx.notify()),
            cx.observe(&sources.appearance, |_, _, cx| cx.notify()),
            onyx_player_ui::follow_playing(cx, Self::look_for_film),
            onyx_preview_ui::follow_talk(cx, |_, cx| cx.notify()),
        ];
        let mut foot = Self {
            shell,
            sources,
            folder: None,
            repository: None,
            has_repository: false,
            activity: None,
            film: None,
            _changes: changes,
        };
        foot.look_for_film(cx);
        foot
    }

    /// Another folder is on screen.
    pub(super) fn set_folder(&mut self, folder: AbsPath, cx: &mut Context<Self>) {
        if self.folder.as_ref() == Some(&folder) {
            return;
        }
        if let Some(repository) = &self.repository {
            repository.update(cx, |model, cx| model.go_to(folder.clone(), cx));
        } else {
            let all = self.sources.repositories.clone();
            let repository = cx.new(|cx| FolderModel::new(folder.clone(), all, cx));
            // It tells of each change in the repository, which is nothing here.
            cx.observe(&repository, |foot, repository, cx| {
                let is_there = repository.read(cx).root(cx).is_some();
                if std::mem::replace(&mut foot.has_repository, is_there) != is_there {
                    cx.notify();
                }
            })
            .detach();
            self.repository = Some(repository);
        }
        self.folder = Some(folder);
        cx.notify();
    }

    /// Another player may be the one that plays.
    fn look_for_film(&mut self, cx: &mut Context<Self>) {
        let playing = onyx_player_ui::playing(cx);
        let playing_now = playing.as_ref().map(Entity::entity_id);
        if self.film.as_ref().map(|film| film.view.entity_id()) == playing_now {
            return;
        }
        self.film = playing.map(|view| Playing {
            said: Said::about(view.read(cx)),
            _changes: cx.observe(&view, |foot, view, cx| {
                let said = Said::about(view.read(cx));
                if let Some(film) = foot.film.as_mut().filter(|film| film.said != said) {
                    film.said = said;
                    cx.notify();
                }
            }),
            view: view.downgrade(),
        });
        cx.notify();
    }

    /// Goes from light to dark, or back.
    fn brightness_button(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let model = self.sources.appearance.read(cx);
        let (icon, words) = match cx.strata().palette().appearance {
            Appearance::Light => (IconName::Moon, "Switch to dark"),
            Appearance::Dark => (IconName::Sun, "Switch to light"),
        };
        let can = model.settings().theme.has_both();
        icon_button("foot-brightness", icon, Room::Bar)
            .available(can)
            .accessibility_label(words)
            .tooltip(if can {
                words
            } else {
                "This theme is only light or only dark"
            })
            .on_click(cx.listener(|foot, _, _, cx| {
                let model = &foot.sources.appearance;
                model.update(cx, AppearanceModel::switch_brightness);
            }))
    }

    /// Who wrote what is on screen, and when.
    fn insight_button(cx: &Context<Self>) -> impl IntoElement + use<> {
        icon_button("foot-insight", IconName::ChartNoAxesCombined, Room::Bar)
            .accessibility_label("Git insight")
            .tooltip(with_key("Git insight", &OpenInsight, cx))
            .on_click(cx.listener(|foot, _, window, cx| {
                let Some(folder) = foot.folder.clone() else {
                    return;
                };
                // Fails only while the window closes.
                let _ = foot.shell.update(cx, |shell, cx| {
                    shell.open_insight_of(&folder, window, cx);
                });
            }))
    }

    fn keys_button(cx: &Context<Self>) -> impl IntoElement + use<> {
        icon_button("foot-keys", IconName::Keyboard, Room::Bar)
            .accessibility_label("Show keyboard shortcuts")
            .tooltip(with_key("Keyboard shortcuts", &ShowShortcuts, cx))
            .on_click(cx.listener(|foot, _, window, cx| {
                // Fails only while the window closes.
                let _ = foot.shell.update(cx, |shell, cx| {
                    shell.open_settings(Some(Page::Shortcuts), window, cx);
                });
            }))
    }
}

impl Render for Foot {
    /// The line above it goes on in that of the status bars.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let general = cx.settings::<General>();
        let middle = self.middle(&general, cx);
        let settings = Self::settings_button(middle.is_none(), window, cx);
        // The bell has its place in the status bars.
        let bell = (!general.status_bars).then(|| self.sources.bell.clone());
        div()
            .id("foot")
            .test_support()
            .flex_none()
            .h(bar::FOOTER + px(1.0))
            .pl(space::SMALL)
            .flex()
            .items_center()
            .gap(px(2.0))
            .border_t_1()
            .border_color(cx.strata().palette().hairline.hsla())
            .child(settings)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .px(space::TIGHT)
                    .children(middle),
            )
            .children(bell)
            .children(
                (general.foot_insight && self.has_repository).then(|| Self::insight_button(cx)),
            )
            .children((general.foot_brightness).then(|| self.brightness_button(cx)))
            .children((general.foot_keys).then(|| Self::keys_button(cx)))
    }
}
